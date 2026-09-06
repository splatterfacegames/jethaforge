import {describe,it,expect} from 'vitest';
import {BrowserWindowBroker} from './browser';
import {hostCodec} from './codec';
const request=(operation:string,more:Record<string,unknown>={})=>({operation,app_id:'app',...more});
describe('browser development host',()=>{
 it('refuses secondary and pending releases without closing windows',async()=>{
  const childWindow={closed:false,close(){this.closed=true}};
  const broker=new BrowserWindowBroker(()=>childWindow as Window,new URL('https://localhost/app'));
  const call=async(label:string,q:Record<string,unknown>)=>hostCodec.decodeJson('HostMessage',await broker.exchange(label,hostCodec.encodeJson('HostMessage',q)));
  const first=await call('main',request('bootstrap',{project_id:'p1',panel_ids:['editor']}));
  const transfer=await call('main',{...first,operation:'detach',panel_ids:['editor']});
  await expect(call('main',{...first,operation:'end_session'})).rejects.toThrow(/Secondary/);
  const child=await call(transfer.destination_id,request('bootstrap'));
  await expect(call(transfer.destination_id,{...child,operation:'end_session'})).rejects.toThrow(/Only main/);
  expect(childWindow.closed).toBe(false);
  await call(transfer.destination_id,{...child,operation:'ready'});
  await expect(call('main',{...first,operation:'end_session'})).rejects.toThrow(/Secondary/);
  expect(childWindow.closed).toBe(false);
  await call(transfer.destination_id,{...child,operation:'return'});
  expect((await call('main',{...first,operation:'end_session'})).status).toBe('ended');
 });
 it('ends a main session durably, permits another project, and rejects old identities',async()=>{
  const saved=new Map<string,string>();
  const broker=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'),{getItem:k=>saved.get(k)??null,setItem:(k,v)=>{saved.set(k,v)}});
  const call=async(q:Record<string,unknown>)=>hostCodec.decodeJson('HostMessage',await broker.exchange('main',hostCodec.encodeJson('HostMessage',q)));
  const first=await call(request('bootstrap',{project_id:'p1',panel_ids:['editor']}));
  expect((await call({...first,operation:'end_session',layout:'layout-one'})).status).toBe('ended');
  const restarted=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'),{getItem:k=>saved.get(k)??null,setItem:(k,v)=>{saved.set(k,v)}});
  const fromDisk=hostCodec.decodeJson('HostMessage',await restarted.exchange('main',hostCodec.encodeJson('HostMessage',request('bootstrap',{project_id:'p1',panel_ids:[]}))));
  expect(fromDisk.panel_ids).toEqual(['editor']);expect(fromDisk.layout).toBe('layout-one');
  const second=await call(request('bootstrap',{project_id:'p2',panel_ids:[]}));
  expect(second.session_id).not.toBe(first.session_id);
  await expect(call({...first,operation:'end_session'})).rejects.toThrow(/identity/i);
  await call({...second,operation:'end_session'});
  const restored=await call(request('bootstrap',{project_id:'p1',panel_ids:[]}));
  expect(restored.panel_ids).toEqual(['editor']);expect(restored.layout).toBe('layout-one');
 });
 it('keeps the existing session usable when recovery persistence fails',async()=>{
  const broker=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'),{getItem:()=>null,setItem:()=>{throw new Error('disk full')}});
  const call=async(q:Record<string,unknown>)=>hostCodec.decodeJson('HostMessage',await broker.exchange('main',hostCodec.encodeJson('HostMessage',q)));
  const first=await call(request('bootstrap',{project_id:'p1',panel_ids:['editor']}));
  await expect(call({...first,operation:'end_session'})).rejects.toThrow('disk full');
  expect((await call({...first,operation:'state'})).owned_panel_ids).toEqual(['editor']);
 });
 it('preserves current ownership across reload, nested detach and source close',async()=>{
  const windows=new Map<string,{closed:boolean;close():void}>();
  const mainWindow={closed:false,close(){this.closed=true}};
  const broker=new BrowserWindowBroker((_url,label)=>{const w={closed:false,close(){this.closed=true}};windows.set(label,w);return w as Window},new URL('https://localhost/app'),undefined,mainWindow as Window);
  const call=async(label:string,q:Record<string,unknown>)=>hostCodec.decodeJson('HostMessage',await broker.exchange(label,hostCodec.encodeJson('HostMessage',q)));
  const main=await call('main',request('bootstrap',{project_id:'project',panel_ids:['editor','viewport']}));
  const t1=await call('main',{...main,operation:'detach',panel_ids:['editor']});
  const child=await call(t1.destination_id,request('bootstrap'));await call(t1.destination_id,{...child,operation:'ready'});
  const reloaded=await call('main',request('bootstrap',{project_id:'project',panel_ids:['editor','viewport']}));expect(reloaded.owned_panel_ids).toEqual(['viewport']);
  const t2=await call(t1.destination_id,{...child,operation:'detach',panel_ids:['editor']});
  const grandchild=await call(t2.destination_id,request('bootstrap'));await call(t2.destination_id,{...grandchild,operation:'ready'});
  expect((await call(t1.destination_id,request('bootstrap'))).owned_panel_ids).toEqual([]);
  mainWindow.close();expect((await call(t1.destination_id,{...child,operation:'state'})).owned_panel_ids).toEqual(['viewport']);
  windows.get(t2.destination_id)!.close();expect((await call(t1.destination_id,{...child,operation:'state'})).owned_panel_ids.sort()).toEqual(['editor','viewport']);
 });
 it('returns main-window ownership to an accepted survivor rather than a pending destination',async()=>{
  const mainWindow={closed:false,close(){this.closed=true}};
  const broker=new BrowserWindowBroker(()=>({closed:false,close(){}} as Window),new URL('https://localhost/app'),undefined,mainWindow as Window);
  const call=async(label:string,q:Record<string,unknown>)=>hostCodec.decodeJson('HostMessage',await broker.exchange(label,hostCodec.encodeJson('HostMessage',q)));
  const main=await call('main',request('bootstrap',{project_id:'project',panel_ids:['editor','viewport']}));
  await call('main',{...main,operation:'detach',panel_ids:['editor']});
  const transfer=await call('main',{...main,operation:'detach',panel_ids:['viewport']});const child=await call(transfer.destination_id,request('bootstrap'));await call(transfer.destination_id,{...child,operation:'ready'});
  mainWindow.close();expect((await call(transfer.destination_id,{...child,operation:'state'})).owned_panel_ids.sort()).toEqual(['editor','viewport']);
 });
 it('reports popup blocking without removing panel ownership',async()=>{
  const broker=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'));
  const call=async(label:string,q:Record<string,unknown>)=>hostCodec.decodeJson('HostMessage',await broker.exchange(label,hostCodec.encodeJson('HostMessage',q)));
  const main=await call('main',request('bootstrap',{project_id:'project',panel_ids:['editor']}));
  await expect(call('main',{...main,operation:'detach',panel_ids:['editor']})).rejects.toThrow(/popup blocked/i);
  expect((await call('main',{...main,operation:'state'})).owned_panel_ids).toEqual(['editor']);
 });
 it('binds acceptance to registered destination and returns panels on close',async()=>{
  const child={closed:false,close(){this.closed=true}};
  const broker=new BrowserWindowBroker(()=>child as Window,new URL('https://localhost/app'));
  const call=async(label:string,q:Record<string,unknown>)=>hostCodec.decodeJson('HostMessage',await broker.exchange(label,hostCodec.encodeJson('HostMessage',q)));
  const main=await call('main',request('bootstrap',{project_id:'project',panel_ids:['editor']}));
  const transfer=await call('main',{...main,operation:'detach',panel_ids:['editor']});
  const other=await call(transfer.destination_id,request('bootstrap'));
  await expect(call('main',{...other,operation:'ready'})).rejects.toThrow(/identity/i);
  await call(transfer.destination_id,{...other,operation:'ready'});
  expect((await call('main',{...main,operation:'state'})).owned_panel_ids).toEqual([]);
  child.close();expect((await call('main',{...main,operation:'state'})).owned_panel_ids).toEqual(['editor']);
 });
});
