import {describe,it,expect} from 'vitest';
import {BrowserWindowBroker} from './browser';
import {hostCodec} from './codec';
const request=(operation:string,more:Record<string,unknown>={})=>({operation,app_id:'app',...more});
describe('browser development host',()=>{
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
