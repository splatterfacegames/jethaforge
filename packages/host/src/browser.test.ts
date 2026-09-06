import {describe,it,expect,vi} from 'vitest';
import {BrowserWindowBroker} from './browser';
import {createWindowHostSession} from './session';
import {hostCodec} from './codec';
const request=(operation:string,more:Record<string,unknown>={})=>({operation,app_id:'app',...more});
const call=async(broker:BrowserWindowBroker,label:string,q:Record<string,unknown>)=>
 hostCodec.decodeJson('HostMessage',await broker.exchange(label,hostCodec.encodeJson('HostMessage',q)));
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
 it('reaps an already-closed pending destination before release eligibility',async()=>{
  let closeCalls=0;
  const childWindow={closed:false,close(){closeCalls++;this.closed=true}};
  const broker=new BrowserWindowBroker(()=>childWindow as Window,new URL('https://localhost/app'));
  const first=await call(broker,'main',request('bootstrap',{project_id:'p1',panel_ids:['editor']}));
  await call(broker,'main',{...first,operation:'detach',panel_ids:['editor']});
  childWindow.closed=true;
  expect((await call(broker,'main',{...first,operation:'end_session'})).status).toBe('ended');
  expect(closeCalls).toBe(0);
 });
 it('ends a main session durably, permits another project, and reconciles only its exact latest release',async()=>{
  const saved=new Map<string,string>();
  let writes=0;
  const storage={getItem:(k:string)=>saved.get(k)??null,setItem:(k:string,v:string)=>{writes++;saved.set(k,v)}};
  const broker=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'),storage);
  const mainCall=async(q:Record<string,unknown>)=>hostCodec.decodeJson('HostMessage',await broker.exchange('main',hostCodec.encodeJson('HostMessage',q)));
  const first=await mainCall(request('bootstrap',{project_id:'p1',panel_ids:['editor']}));
  expect((await mainCall({...first,operation:'end_session',layout:'layout-one'})).status).toBe('ended');
  const restarted=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'),{getItem:k=>saved.get(k)??null,setItem:(k,v)=>{saved.set(k,v)}});
  const fromDisk=hostCodec.decodeJson('HostMessage',await restarted.exchange('main',hostCodec.encodeJson('HostMessage',request('bootstrap',{project_id:'p1',panel_ids:[]}))));
  expect(fromDisk.panel_ids).toEqual(['editor']);expect(fromDisk.layout).toBe('layout-one');
  const second=await mainCall(request('bootstrap',{project_id:'p2',panel_ids:['viewport']}));
  expect(second.session_id).not.toBe(first.session_id);
  const alteredFields:[string,unknown][]=[['app_id','other'],['project_id','other'],['session_id','other'],['window_id','other'],['generation',2]];
  for(const [field,value] of alteredFields){
   await expect(mainCall({...first,operation:'end_session',[field]:value})).rejects.toThrow(/identity/i);
   expect((await mainCall({...second,operation:'state'})).owned_panel_ids).toEqual(['viewport']);
  }
  await expect(call(broker,'other',{...first,operation:'end_session'})).rejects.toThrow(/identity|unknown/i);
  expect((await mainCall({...second,operation:'state'})).owned_panel_ids).toEqual(['viewport']);
  await expect(mainCall({...first,operation:'state'})).rejects.toThrow(/identity/i);
  expect((await mainCall({...second,operation:'state'})).owned_panel_ids).toEqual(['viewport']);
  const writesBeforeReplay=writes;
  expect((await mainCall({...first,operation:'end_session'})).status).toBe('ended');
  expect(writes).toBe(writesBeforeReplay);
  expect((await mainCall({...second,operation:'state'})).project_id).toBe('p2');
  expect((await mainCall({...second,operation:'state'})).owned_panel_ids).toEqual(['viewport']);
  await mainCall({...second,operation:'end_session'});
  const writesAfterReplacement=writes;
  await expect(mainCall({...first,operation:'end_session'})).rejects.toThrow(/identity|unknown/i);
  expect(writes).toBe(writesAfterReplacement);
  expect((await mainCall({...second,operation:'end_session'})).status).toBe('ended');
  expect(writes).toBe(writesAfterReplacement);
  const restored=await mainCall(request('bootstrap',{project_id:'p1',panel_ids:[]}));
  expect(restored.panel_ids).toEqual(['editor']);expect(restored.layout).toBe('layout-one');
 });
 it('lets the same frontend session reconcile a settled acknowledgement loss',async()=>{
  const broker=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'));
  let loseReleaseReply=true;
  const exchange=async(bytes:Uint8Array)=>{
   const q=hostCodec.decodeJson('HostMessage',bytes);
   const response=await broker.exchange('main',bytes);
   if(q.operation==='end_session'&&loseReleaseReply){loseReleaseReply=false;throw new Error('release acknowledgement lost');}
   return response;
  };
  const host=await createWindowHostSession({exchange,appId:'app',projectId:'p1',panelIds:['editor'],pollIntervalMs:10000});
  const snapshots:string[][]=[];
  host.subscribeOwnedPanels(panelIds=>snapshots.push([...panelIds]));
  await expect(host.endSession()).rejects.toThrow('release acknowledgement lost');
  expect(host.ownedPanelIds).toEqual(['editor']);
  await host.endSession();
  expect(host.ownedPanelIds).toEqual([]);
  expect(snapshots).toEqual([['editor'],[]]);
 });
 it('keeps released layout when a recovered detach is popup-blocked before restart',async()=>{
  const saved=new Map<string,string>();
  const storage={getItem:(key:string)=>saved.get(key)??null,setItem:(key:string,value:string)=>{saved.set(key,value)}};
  const firstBroker=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'),storage);
  const first=await call(firstBroker,'main',request('bootstrap',{project_id:'p1',panel_ids:['editor']}));
  await call(firstBroker,'main',{...first,operation:'end_session',layout:'saved-layout'});
  const reopenedBroker=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'),storage);
  const reopened=await call(reopenedBroker,'main',request('bootstrap',{project_id:'p1',panel_ids:[]}));
  expect(reopened.layout).toBe('saved-layout');
  await expect(call(reopenedBroker,'main',{...reopened,operation:'detach',panel_ids:['editor'],layout:''})).rejects.toThrow(/popup blocked/i);
  expect(JSON.parse(saved.get('tools-frontend-host:app:p1')!)).toEqual({panels:['editor'],layout:'saved-layout'});
  const restartedBroker=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'),storage);
  const restarted=await call(restartedBroker,'main',request('bootstrap',{project_id:'p1',panel_ids:[]}));
  expect(restarted.layout).toBe('saved-layout');
  expect(restarted.panel_ids).toEqual(['editor']);
 });
 it('preserves a saved recovery layout for absent or empty end captures and replaces a nonempty capture',async()=>{
  const saved=new Map<string,string>();
  const storage={getItem:(key:string)=>saved.get(key)??null,setItem:(key:string,value:string)=>{saved.set(key,value)}};
  const open=()=>new BrowserWindowBroker(()=>null,new URL('https://localhost/app'),storage);
  let broker=open();
  let state=await call(broker,'main',request('bootstrap',{project_id:'p1',panel_ids:['editor']}));
  await call(broker,'main',{...state,operation:'end_session',layout:'saved-layout'});
  broker=open();
  state=await call(broker,'main',request('bootstrap',{project_id:'p1',panel_ids:[]}));
  await call(broker,'main',{...state,operation:'end_session',layout:''});
  expect(JSON.parse(saved.get('tools-frontend-host:app:p1')!)).toEqual({panels:['editor'],layout:'saved-layout'});
  broker=open();
  state=await call(broker,'main',request('bootstrap',{project_id:'p1',panel_ids:[]}));
  const releaseWithoutLayout={...state,operation:'end_session'};
  delete releaseWithoutLayout.layout;
  await call(broker,'main',releaseWithoutLayout);
  expect(JSON.parse(saved.get('tools-frontend-host:app:p1')!)).toEqual({panels:['editor'],layout:'saved-layout'});
  broker=open();
  state=await call(broker,'main',request('bootstrap',{project_id:'p1',panel_ids:[]}));
  await call(broker,'main',{...state,operation:'end_session',layout:'replacement-layout'});
  expect(JSON.parse(saved.get('tools-frontend-host:app:p1')!)).toEqual({panels:['editor'],layout:'replacement-layout'});
 });
 it('persists a nonempty detach capture as the next recovery layout',async()=>{
  const saved=new Map<string,string>();
  const storage={getItem:(key:string)=>saved.get(key)??null,setItem:(key:string,value:string)=>{saved.set(key,value)}};
  const broker=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'),storage);
  const main=await call(broker,'main',request('bootstrap',{project_id:'p1',panel_ids:['editor']}));
  await expect(call(broker,'main',{...main,operation:'detach',panel_ids:['editor'],layout:'fresh-layout'})).rejects.toThrow(/popup blocked/i);
  expect(JSON.parse(saved.get('tools-frontend-host:app:p1')!)).toEqual({panels:['editor'],layout:'fresh-layout'});
 });
 it('keeps the existing session usable when recovery persistence fails',async()=>{
  const broker=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'),{getItem:()=>null,setItem:()=>{throw new Error('disk full')}});
  const call=async(q:Record<string,unknown>)=>hostCodec.decodeJson('HostMessage',await broker.exchange('main',hostCodec.encodeJson('HostMessage',q)));
  const first=await call(request('bootstrap',{project_id:'p1',panel_ids:['editor']}));
  await expect(call({...first,operation:'end_session'})).rejects.toThrow('disk full');
  expect((await call({...first,operation:'state'})).owned_panel_ids).toEqual(['editor']);
 });
 it('does not persist or release when end-session response encoding fails',async()=>{
  const saved=new Map<string,string>();let writes=0;
  const storage={getItem:(k:string)=>saved.get(k)??null,setItem:(k:string,v:string)=>{writes++;saved.set(k,v)}};
  const broker=new BrowserWindowBroker(()=>null,new URL('https://localhost/app'),storage);
  const bootstrapBytes=hostCodec.encodeJson('HostMessage',request('bootstrap',{project_id:'p1',panel_ids:['editor']}));
  const first=hostCodec.decodeJson('HostMessage',await broker.exchange('main',bootstrapBytes));
  const end={...first,operation:'end_session',layout:'encode-failure-layout'};
  const endBytes=hostCodec.encodeJson('HostMessage',end);
  const stateBytes=hostCodec.encodeJson('HostMessage',{...first,operation:'state'});
  const originalEncodeJson=hostCodec.encodeJson;
  const encode=vi.spyOn(hostCodec,'encodeJson');
  try{
   encode.mockImplementation((root,input)=>{
    if(input&&typeof input==='object'&&(input as Record<string,unknown>).status==='ended')throw new Error('response encode failed');
    return originalEncodeJson(root,input);
   });
   await expect(broker.exchange('main',endBytes)).rejects.toThrow('response encode failed');
   expect(writes).toBe(0);expect(saved.has('tools-frontend-host:app:p1')).toBe(false);
   expect(hostCodec.decodeJson('HostMessage',await broker.exchange('main',stateBytes)).owned_panel_ids).toEqual(['editor']);
  }finally{encode.mockRestore()}
  expect(hostCodec.decodeJson('HostMessage',await broker.exchange('main',endBytes)).status).toBe('ended');
  expect(writes).toBe(1);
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
