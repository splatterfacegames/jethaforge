import { hostCodec } from './codec';

export interface WindowIdentity {
 appId:string; projectId:string; sessionId:string; windowId:string; generation:number;
 panelIds:readonly string[]; secondary:boolean;
 /** Captured layout intent, if the application supplied one. */
 layout?:string;
}
export interface WindowHostOptions {
 appId:string; projectId:string; panelIds:readonly string[];
 captureLayout?:()=>string; timeoutMs?:number; pollIntervalMs?:number;
 onError?:(error:unknown)=>void;
}
export interface WindowHostSession {
 readonly identity:WindowIdentity;
 /** Stable authoritative snapshot, distinct from the destination's pending panel intent. */
 readonly ownedPanelIds:readonly string[];
 readonly persistenceScope:Readonly<{workspaceId:string;windowId:string}>;
 subscribeOwnedPanels(listener:(panelIds:readonly string[])=>void):()=>void;
 detachPanel(panelId:string):Promise<void>;
 subscribeReturnedPanels(listener:(panelIds:readonly string[])=>void):()=>void;
 acceptPanels():Promise<void>;
 returnToMain():Promise<void>;
 /** Main only: persist recovery intent and release authority; rejects while children remain. */
 endSession():Promise<void>;
 dispose():void;
}
export type HostExchange=(bytes:Uint8Array)=>Promise<Uint8Array>;
export async function createWindowHostSession(options:WindowHostOptions & {exchange:HostExchange}):Promise<WindowHostSession> {
 const send=async(operation:string,fields:Record<string,unknown>={})=>hostCodec.decodeJson('HostMessage',await options.exchange(hostCodec.encodeJson('HostMessage',{operation,app_id:options.appId,...fields})));
 const initial=await send('bootstrap',{project_id:options.projectId,panel_ids:[...options.panelIds]});
 const identity:WindowIdentity={appId:initial.app_id,projectId:initial.project_id,sessionId:initial.session_id,windowId:initial.window_id,generation:initial.generation,panelIds:initial.panel_ids??[],secondary:!!initial.source_id,layout:initial.layout};
 const binding={project_id:identity.projectId,session_id:identity.sessionId,window_id:identity.windowId,generation:identity.generation};
 let disposed=false;let ending=false;let polling=false;let owned=new Set<string>(initial.owned_panel_ids??[]);
 let snapshot:readonly string[]=Object.freeze([...owned]);
 let revision=BigInt(initial.ownership_revision??'0');
 const ownershipListeners=new Set<(panelIds:readonly string[])=>void>();
 const listeners=new Set<(panelIds:readonly string[])=>void>();
 const interval=options.pollIntervalMs??100;
 const applyOwnership=(state:Record<string,any>)=>{
  const incomingRevision=BigInt(state.ownership_revision??'0');
  if(disposed||incomingRevision<revision)return;
  revision=incomingRevision;
  const next:readonly string[]=state.owned_panel_ids??[];
  if(next.length===owned.size&&next.every(id=>owned.has(id)))return;
  const added=next.filter(id=>!owned.has(id));owned=new Set(next);snapshot=Object.freeze([...owned]);
  for(const listener of ownershipListeners)listener(snapshot);
  if(added.length) for(const listener of listeners)listener(added);
 };
 const timer=setInterval(async()=>{
  if(disposed||ending||polling)return;polling=true;
  try { const state=await send('state',binding);applyOwnership(state); }
  catch(error){if(!disposed&&!ending)options.onError?.(error)}finally{polling=false}
 },interval);
 const finalizeReleasedSession=()=>{
  disposed=true;
  clearInterval(timer);
  owned=new Set();
  snapshot=Object.freeze([]);
  const callbackErrors:unknown[]=[];
  for(const listener of [...ownershipListeners]){
   try{listener(snapshot)}catch(error){callbackErrors.push(error)}
  }
  listeners.clear();
  ownershipListeners.clear();
  for(const error of callbackErrors){
   try{options.onError?.(error)}catch{/* Diagnostic callbacks cannot undo a committed release. */}
  }
 };
 return {
  identity,
  get ownedPanelIds(){return snapshot},
  persistenceScope:Object.freeze({workspaceId:`${identity.appId}:${identity.projectId}`,windowId:identity.windowId}),
  subscribeOwnedPanels(listener){ownershipListeners.add(listener);listener(snapshot);return()=>ownershipListeners.delete(listener)},
  async detachPanel(panelId){
   if(disposed)throw new Error('Window host is disposed');
   if(ending)throw new Error('Window host session is ending');
   const prepared=await send('detach',{...binding,panel_ids:[panelId],layout:options.captureLayout?.()??''});
   const transfer={...binding,transfer_id:prepared.transfer_id};
   const deadline=Date.now()+(options.timeoutMs??10000);
   try {
    while(!disposed){
     const result=await send('status',transfer);
     if(result.status==='committed'){applyOwnership(result);return}
     if(result.status!=='pending')throw new Error(`Panel transfer ${result.status}`);
     if(Date.now()>=deadline)throw new Error('Panel transfer timed out');
     await new Promise(resolve=>setTimeout(resolve,interval));
    }
    throw new Error('Window host disposed during transfer');
   }catch(error){
    const cancelled=await send('cancel',transfer);
    // A readiness acknowledgement may have won the race with the timeout.
    if(cancelled.status==='committed'){applyOwnership(cancelled);return}
    throw error;
   }
  },
  subscribeReturnedPanels(listener){listeners.add(listener);return()=>listeners.delete(listener)},
  async acceptPanels(){
   if(disposed||ending)throw new Error('Window host is disposed or ending');
   if(initial.transfer_id){
    const result=await send('ready',{...binding,transfer_id:initial.transfer_id});
    if(result.status!=='committed')throw new Error(`Panel destination ${result.status}`);
    applyOwnership(result);
   }
  },
  async returnToMain(){if(disposed||ending)throw new Error('Window host is disposed or ending');await send('return',binding)},
  async endSession(){
   if(disposed)throw new Error('Window host is disposed');
   if(ending)throw new Error('Window host session is ending');
   if(identity.secondary)throw new Error('Only main can end the session');
   ending=true;
   try{
    const result=await send('end_session',{...binding,layout:options.captureLayout?.()});
    if(result.status!=='ended')throw new Error('Window host session was not ended');
    finalizeReleasedSession();
   }finally{ending=false}
  },
  dispose(){disposed=true;clearInterval(timer);listeners.clear();ownershipListeners.clear()},
 };
}
