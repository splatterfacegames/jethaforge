import { describe, expect, it, vi } from 'vitest';
import { createWindowHostSession } from './session';
import { hostCodec } from './codec';

const identity = {operation:'state', app_id:'atelier',project_id:'p1',session_id:'s1',window_id:'main',generation:1,panel_ids:['editor'],owned_panel_ids:['editor']};
function broker() {
 let state = {...identity};
 let status = 'pending';
 const exchange = async(bytes:Uint8Array) => {
  const request = hostCodec.decodeJson('HostMessage',bytes);
  if(request.operation==='detach') return hostCodec.encodeJson('HostMessage',{...state,transfer_id:'t1',destination_id:'host-child',status:'pending'});
  if(request.operation==='cancel') status='cancelled';
  return hostCodec.encodeJson('HostMessage',{...state,status});
 };
 return {exchange, commit(){status='committed';state={...state,owned_panel_ids:[]}}, returned(){state={...state,owned_panel_ids:['editor']}},cancel(){status='cancelled'}};
}
describe('acknowledged window host session',()=>{
 it('publishes terminal empty ownership and ignores a state response that resolves after release',async()=>{
  let resolveState:((bytes:Uint8Array)=>void)|undefined;
  const exchange=async(bytes:Uint8Array)=>{
   const q=hostCodec.decodeJson('HostMessage',bytes);
   if(q.operation==='bootstrap')return hostCodec.encodeJson('HostMessage',identity);
   if(q.operation==='state')return new Promise<Uint8Array>(resolve=>{resolveState=resolve});
   if(q.operation==='end_session')return hostCodec.encodeJson('HostMessage',{...identity,status:'ended'});
   throw new Error(`Unexpected operation ${q.operation}`);
  };
  const host=await createWindowHostSession({exchange,appId:'atelier',projectId:'p1',panelIds:['editor'],pollIntervalMs:5});
  const snapshots:string[][]=[];
  host.subscribeOwnedPanels(panelIds=>snapshots.push([...panelIds]));
  await vi.waitFor(()=>expect(resolveState).toBeDefined());
  await host.endSession();
  expect(snapshots).toEqual([['editor'],[]]);
  expect(host.ownedPanelIds).toEqual([]);
  resolveState!(hostCodec.encodeJson('HostMessage',{...identity,owned_panel_ids:['editor'],ownership_revision:'999'}));
  await new Promise(resolve=>setTimeout(resolve,0));
  expect(snapshots).toEqual([['editor'],[]]);
  expect(host.ownedPanelIds).toEqual([]);
 });
 it('commits release when terminal ownership callbacks and diagnostics throw',async()=>{
  const terminalError=new Error('terminal callback failed');
  const first=vi.fn((panelIds:readonly string[])=>{if(panelIds.length===0)throw terminalError});
  const second=vi.fn();
  const returned=vi.fn();
  const diagnostics:unknown[]=[];
  let stateCalls=0;
  const exchange=async(bytes:Uint8Array)=>{
   const q=hostCodec.decodeJson('HostMessage',bytes);
   if(q.operation==='bootstrap')return hostCodec.encodeJson('HostMessage',identity);
   if(q.operation==='state'){stateCalls++;return hostCodec.encodeJson('HostMessage',identity)}
   if(q.operation==='end_session')return hostCodec.encodeJson('HostMessage',{...identity,status:'ended'});
   throw new Error(`Unexpected operation ${q.operation}`);
  };
  const host=await createWindowHostSession({exchange,appId:'atelier',projectId:'p1',panelIds:['editor'],pollIntervalMs:5,onError:error=>{diagnostics.push(error);throw new Error('diagnostic callback failed')}});
  host.subscribeOwnedPanels(first);
  host.subscribeOwnedPanels(second);
  host.subscribeReturnedPanels(returned);
  await expect(host.endSession()).resolves.toBeUndefined();
  expect(first).toHaveBeenCalledTimes(2);
  expect(first).toHaveBeenNthCalledWith(1,['editor']);
  expect(first).toHaveBeenNthCalledWith(2,[]);
  expect(second).toHaveBeenCalledTimes(2);
  expect(second).toHaveBeenNthCalledWith(1,['editor']);
  expect(second).toHaveBeenNthCalledWith(2,[]);
  expect(diagnostics).toEqual([terminalError]);
  expect(returned).not.toHaveBeenCalled();
  expect(host.ownedPanelIds).toEqual([]);
  await new Promise(resolve=>setTimeout(resolve,20));
  expect(stateCalls).toBe(0);
 });
 it('sends authenticated end with layout, stops polling only after success, and rejects reuse',async()=>{
  let fail=true;const calls:Record<string,any>[]=[];
  const exchange=async(bytes:Uint8Array)=>{const q=hostCodec.decodeJson('HostMessage',bytes);calls.push(q);if(q.operation==='end_session'&&fail)throw new Error('save failed');return hostCodec.encodeJson('HostMessage',{...identity,status:q.operation==='end_session'?'ended':undefined})};
  const host=await createWindowHostSession({exchange,appId:'atelier',projectId:'p1',panelIds:['editor'],captureLayout:()=> 'layout',pollIntervalMs:5});
  try{
   await expect(host.endSession()).rejects.toThrow('save failed');
   await vi.waitFor(()=>expect(calls.some(q=>q.operation==='state')).toBe(true));
   fail=false;await host.endSession();
   const end=calls.find(q=>q.operation==='end_session')!;expect(end).toMatchObject({app_id:'atelier',project_id:'p1',session_id:'s1',window_id:'main',generation:1,layout:'layout'});
   const count=calls.length;await new Promise(r=>setTimeout(r,20));expect(calls.length).toBe(count);
   await expect(host.endSession()).rejects.toThrow(/disposed/i);await expect(host.detachPanel('editor')).rejects.toThrow(/disposed/i);
  }finally{host.dispose()}
 });
 it('does not restore a panel when two detach status responses arrive out of order',async()=>{
  let completeFirst:((bytes:Uint8Array)=>void)|undefined;
  const exchange=async(bytes:Uint8Array)=>{
   const q=hostCodec.decodeJson('HostMessage',bytes);
   if(q.operation==='detach')return hostCodec.encodeJson('HostMessage',{...identity,transfer_id:q.panel_ids[0],status:'pending',ownership_revision:'1'});
   if(q.operation==='status'&&q.transfer_id==='a')return new Promise<Uint8Array>(resolve=>{completeFirst=resolve});
   if(q.operation==='status')return hostCodec.encodeJson('HostMessage',{...identity,owned_panel_ids:[],status:'committed',ownership_revision:'3'});
   return hostCodec.encodeJson('HostMessage',{...identity,panel_ids:['a','b'],owned_panel_ids:['a','b'],ownership_revision:'1'});
  };
  const host=await createWindowHostSession({exchange,appId:'atelier',projectId:'p1',panelIds:['a','b'],pollIntervalMs:10000});
  try{
   const first=host.detachPanel('a');await vi.waitFor(()=>expect(completeFirst).toBeDefined());
   await host.detachPanel('b');expect(host.ownedPanelIds).toEqual([]);
   const restored=vi.fn();host.subscribeReturnedPanels(restored);
   completeFirst!(hostCodec.encodeJson('HostMessage',{...identity,owned_panel_ids:['b'],status:'committed',ownership_revision:'2'}));
   await first;expect(host.ownedPanelIds).toEqual([]);expect(restored).not.toHaveBeenCalled();
  }finally{host.dispose()}
 });
 it('ignores stale in-flight ownership snapshots after a detach commits',async()=>{
  let completeState:((bytes:Uint8Array)=>void)|undefined;
  let pauseState=true;
  const exchange=async(bytes:Uint8Array)=>{
   const q=hostCodec.decodeJson('HostMessage',bytes);
   if(q.operation==='state'&&pauseState)return new Promise<Uint8Array>(resolve=>{completeState=resolve});
   if(q.operation==='detach')return hostCodec.encodeJson('HostMessage',{...identity,transfer_id:'t1',status:'pending',ownership_revision:'1'});
   if(q.operation==='status'||q.operation==='state')return hostCodec.encodeJson('HostMessage',{...identity,owned_panel_ids:[],status:'committed',ownership_revision:'2'});
   return hostCodec.encodeJson('HostMessage',{...identity,ownership_revision:'1'});
  };
  const host=await createWindowHostSession({exchange,appId:'atelier',projectId:'p1',panelIds:['editor'],pollIntervalMs:5});
  try{
   await vi.waitFor(()=>expect(completeState).toBeDefined());
   await host.detachPanel('editor');expect(host.ownedPanelIds).toEqual([]);
   const restored=vi.fn();host.subscribeReturnedPanels(restored);pauseState=false;
   completeState!(hostCodec.encodeJson('HostMessage',{...identity,ownership_revision:'1'}));
   await new Promise(r=>setTimeout(r,20));expect(host.ownedPanelIds).toEqual([]);expect(restored).not.toHaveBeenCalled();
  }finally{host.dispose()}
 });
 it('bootstraps the ownership snapshot separately from registered panel definitions on source reload',async()=>{
  const b=broker();b.commit();
  const host=await createWindowHostSession({exchange:b.exchange,appId:'atelier',projectId:'p1',panelIds:['editor']});
  try {
   expect(host.ownedPanelIds).toEqual([]);
   expect(host.ownedPanelIds).toBe(host.ownedPanelIds);
   expect(host.persistenceScope).toEqual({workspaceId:'atelier:p1',windowId:'main'});
  }finally{host.dispose()}
 });
 it('publishes complete snapshots for both removed and returned ownership',async()=>{
  const b=broker();const host=await createWindowHostSession({exchange:b.exchange,appId:'atelier',projectId:'p1',panelIds:['editor'],pollIntervalMs:5});
  const changed=vi.fn();const unsubscribe=host.subscribeOwnedPanels(changed);
  try {
   expect(host.ownedPanelIds).toEqual(['editor']);
   const pending=host.detachPanel('editor');b.commit();await pending;
   expect(changed).toHaveBeenCalledWith([]);expect(host.ownedPanelIds).toEqual([]);
   b.returned();await vi.waitFor(()=>expect(host.ownedPanelIds).toEqual(['editor']));
   expect(host.ownedPanelIds).toEqual(['editor']);
   const calls=changed.mock.calls.length;await new Promise(r=>setTimeout(r,20));expect(changed).toHaveBeenCalledTimes(calls);
   unsubscribe();b.commit();await new Promise(r=>setTimeout(r,20));expect(changed).toHaveBeenCalledTimes(calls);
  }finally{host.dispose()}
 });
 it('publishes initial destination ownership as soon as readiness commits',async()=>{
  const b=broker();const exchange=async(bytes:Uint8Array)=>{
   const q=hostCodec.decodeJson('HostMessage',bytes);
   if(q.operation==='bootstrap')return hostCodec.encodeJson('HostMessage',{...identity,window_id:'host-child',source_id:'main',transfer_id:'t1',owned_panel_ids:[]});
   if(q.operation==='ready')return hostCodec.encodeJson('HostMessage',{...identity,window_id:'host-child',source_id:'main',transfer_id:'t1',status:'committed'});
   return b.exchange(bytes);
  };
  const host=await createWindowHostSession({exchange,appId:'atelier',projectId:'p1',panelIds:['editor'],pollIntervalMs:10000});
  try{const changed=vi.fn();host.subscribeOwnedPanels(changed);expect(host.ownedPanelIds).toEqual([]);await host.acceptPanels();expect(changed).toHaveBeenCalledWith(['editor']);expect(host.ownedPanelIds).toEqual(['editor']);}finally{host.dispose()}
 });
 it('reports native creation failure without acknowledging a detach',async()=>{
  const b=broker();const host=await createWindowHostSession({exchange:async bytes=>{
   if(hostCodec.decodeJson('HostMessage',bytes).operation==='detach')throw new Error('Native creation failed');
   return b.exchange(bytes);
  },appId:'atelier',projectId:'p1',panelIds:['editor']});
  await expect(host.detachPanel('editor')).rejects.toThrow('Native creation failed');expect(host.identity.panelIds).toEqual(['editor']);host.dispose();
 });
 it('does not resolve detach until the destination accepts the panel',async()=>{
  const b=broker();const host=await createWindowHostSession({exchange:b.exchange,appId:'atelier',projectId:'p1',panelIds:['editor'],pollIntervalMs:5});
  let resolved=false;const pending=host.detachPanel('editor').then(()=>resolved=true);
  await new Promise(r=>setTimeout(r,15));expect(resolved).toBe(false);
  b.commit();await pending;expect(resolved).toBe(true);host.dispose();
 });
 it('rejects cancelled transfers and leaves ownership at source',async()=>{
  const b=broker();const host=await createWindowHostSession({exchange:b.exchange,appId:'atelier',projectId:'p1',panelIds:['editor'],pollIntervalMs:5});
  const pending=host.detachPanel('editor');b.cancel();await expect(pending).rejects.toThrow(/cancel/i);expect(host.identity.panelIds).toEqual(['editor']);host.dispose();
 });
 it('times out and cancels an unacknowledged destination',async()=>{
  const b=broker();const host=await createWindowHostSession({exchange:b.exchange,appId:'atelier',projectId:'p1',panelIds:['editor'],pollIntervalMs:5,timeoutMs:15});
  await expect(host.detachPanel('editor')).rejects.toThrow(/timed out/i);host.dispose();
 });
 it('notifies restored ownership after secondary window close',async()=>{
  const b=broker();const host=await createWindowHostSession({exchange:b.exchange,appId:'atelier',projectId:'p1',panelIds:['editor'],pollIntervalMs:5});
  const returned=vi.fn();host.subscribeReturnedPanels(returned);
  const pending=host.detachPanel('editor');b.commit();await pending;b.returned();
  await new Promise(r=>setTimeout(r,20));expect(returned).toHaveBeenCalledWith(['editor']);host.dispose();
 });
});
