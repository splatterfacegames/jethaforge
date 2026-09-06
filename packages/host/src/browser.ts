import {hostCodec} from './codec';
import {createWindowHostSession,type WindowHostOptions} from './session';

type RecordState={app:string;project:string;session:string;panels:Set<string>;source?:string;transfer?:string;window?:Window;layout?:string};
type RecoveryRecord={panels:string[];layout?:string};
type Transfer={source:string;destination:string;panels:string[];status:string;deadline:number};
type ReleaseReceipt={app:string;project:string;session:string;window:string;generation:number};
const valid=(id:unknown):id is string=>typeof id==='string'&&id.length>0&&id.length<=128&&/^[a-zA-Z0-9_.:-]+$/.test(id);
const matchesRelease=(receipt:ReleaseReceipt|undefined,label:string,q:Record<string,any>)=>
 receipt!==undefined&&q.operation==='end_session'&&receipt.app===q.app_id&&receipt.project===q.project_id&&receipt.session===q.session_id&&receipt.window===label&&q.window_id===label&&receipt.generation===q.generation;
const endedResponse=(q:Record<string,any>)=>({...q,status:'ended'});
/** Browser-only broker. The opener is the development session authority. */
export class BrowserWindowBroker {
 private records=new Map<string,RecordState>();
 private transfers=new Map<string,Transfer>();
 private revision=0n;
 private recovery=new Map<string,RecoveryRecord>();
 private lastRelease?:ReleaseReceipt;
 constructor(private open:(url:string,name:string,features:string)=>Window|null,private entry:URL,private storage?:Pick<Storage,'getItem'|'setItem'>,private rootWindow?:Window){}
 private persistRecovery(w:RecordState,panels:string[],layout?:string):RecoveryRecord{
  const recovery:RecoveryRecord=layout===undefined?{panels:[...panels]}:{panels:[...panels],layout};
  this.storage?.setItem(`tools-frontend-host:${w.app}:${w.project}`,JSON.stringify(recovery));
  this.recovery.set(`${w.app}:${w.project}`,recovery);
  return recovery;
 }
 private state(label:string){
  const w=this.records.get(label);if(!w)throw new Error('Unknown window');
  const pending=w.transfer?this.transfers.get(w.transfer):undefined;
  return {operation:'state',app_id:w.app,project_id:w.project,session_id:w.session,window_id:label,generation:1,source_id:w.source,transfer_id:w.transfer,panel_ids:pending?.status==='pending'?pending.panels:[...w.panels],owned_panel_ids:[...w.panels],ownership_revision:this.revision.toString(),layout:w.layout};
 }
 private close(label:string){
  const w=this.records.get(label);if(!w)return;
  const eligible=(candidate:RecordState|undefined)=>candidate&&candidate!==w&&candidate.session===w.session&&!candidate.window?.closed&&(!candidate.transfer||this.transfers.get(candidate.transfer)?.status==='committed');
  const source=this.records.get(w.source??'main');
  const target=eligible(source)?source:[...this.records.values()].find(eligible);
  for(const id of w.panels)target?.panels.add(id);
  this.records.delete(label);
  this.revision++;
  for(const t of this.transfers.values()){
   if(t.destination===label)t.status=t.status==='committed'?'returned':'cancelled';
   if(t.source===label&&t.status==='pending')t.status='cancelled';
  }
 }
 async exchange(label:string,bytes:Uint8Array):Promise<Uint8Array>{
  if(bytes.length>128*1024)throw new Error('Host message limit exceeded');
  const q=hostCodec.decodeJson('HostMessage',bytes);
  if(!valid(label)||!valid(q.app_id))throw new Error('Invalid host identifier');
  if(q.operation!=='end_session'){
   for(const [id,w] of this.records)if(w.window?.closed)this.close(id);
   for(const t of this.transfers.values())if(t.status==='pending'&&Date.now()>=t.deadline){t.status='cancelled';this.records.get(t.destination)?.window?.close();}
  }
  if(q.operation==='bootstrap'){
   if(!this.records.has(label)){
    if(label!=='main')throw new Error('Unregistered destination');
    if(!valid(q.project_id)||!Array.isArray(q.panel_ids)||q.panel_ids.length>256||!q.panel_ids.every(valid))throw new Error('Invalid project/panel identifiers');
    let recovered:string[]=[];let layout:string|undefined;
    const saved=this.storage?.getItem(`tools-frontend-host:${q.app_id}:${q.project_id}`);
    if(saved){
     try{
      const parsed:unknown=JSON.parse(saved);
      if(Array.isArray(parsed)&&parsed.length<=256&&parsed.every(valid))recovered=parsed;
      else if(parsed&&typeof parsed==='object'&&'panels' in parsed&&Array.isArray(parsed.panels)&&parsed.panels.length<=256&&parsed.panels.every(valid)){
       recovered=parsed.panels;
       if('layout' in parsed&&typeof parsed.layout==='string'&&parsed.layout.length<=65536)layout=parsed.layout;
      }
     }catch{/* Registered IDs remain the fallback. */}
    }else{
     const memory=this.recovery.get(`${q.app_id}:${q.project_id}`);
     if(memory){recovered=memory.panels;layout=memory.layout;}
    }
    this.records.set(label,{app:q.app_id,project:q.project_id,session:crypto.randomUUID(),panels:new Set([...q.panel_ids,...recovered]),window:this.rootWindow,layout});this.revision++;
   }
   if(this.records.get(label)!.app!==q.app_id)throw new Error('Foreign application');
   if(label==='main'&&q.project_id!==this.records.get(label)!.project)throw new Error('Project switching requires a new window host session');
   return hostCodec.encodeJson('HostMessage',this.state(label));
  }
  if(matchesRelease(this.lastRelease,label,q))return hostCodec.encodeJson('HostMessage',endedResponse(q));
  const w=this.records.get(label);if(!w||q.window_id!==label||q.app_id!==w.app||q.project_id!==w.project||q.session_id!==w.session||q.generation!==1)throw new Error('Stale or foreign window identity');
  let reply:Record<string,unknown>=this.state(label);
  if(q.operation==='end_session'){
   if(label!=='main')throw new Error('Only main can end the session');
   if(this.records.size!==1||[...this.transfers.values()].some(t=>t.status==='pending'))throw new Error('Secondary windows or pending transfers remain');
   const captured=typeof q.layout==='string'&&q.layout.length>0?q.layout:undefined;
   const layout=captured??w.layout;
   if((captured??'').length>65536)throw new Error('Layout limit exceeded');
   const encoded=hostCodec.encodeJson('HostMessage',{...reply,status:'ended'});
   this.persistRecovery(w,[...w.panels],layout);
   this.lastRelease={app:w.app,project:w.project,session:w.session,window:label,generation:1};
   this.records.delete(label);this.transfers.clear();this.revision++;
   return encoded;
  }else if(q.operation==='detach'){
   if(!Array.isArray(q.panel_ids)||!q.panel_ids.length||!q.panel_ids.every((p:unknown)=>valid(p)&&w.panels.has(p)))throw new Error('Panel is not owned by this window');
   if(this.records.size>=32)throw new Error('Window limit exceeded');
   const captured=typeof q.layout==='string'&&q.layout.length>0?q.layout:undefined;
   const layout=captured??w.layout;
   if((captured??'').length>65536)throw new Error('Layout limit exceeded');
   if([...this.transfers.values()].some(t=>t.status==='pending'&&t.source===label&&t.panels.some(p=>q.panel_ids.includes(p))))throw new Error('Panel transfer already pending');
   const id=crypto.randomUUID();const destination=`host-${crypto.randomUUID()}`;
   const recoveryPanels=[...new Set([...this.records.values()].filter(r=>r.session===w.session).flatMap(r=>[...r.panels]))];
   const recovery=this.persistRecovery(w,recoveryPanels,layout);
   w.layout=recovery.layout;
   const route=new URL(this.entry);route.searchParams.set('hostWindow',destination);route.searchParams.set('hostSession',w.session);
   const child=this.open(route.href,destination,'popup,width=1100,height=760');
   if(!child)throw new Error('Popup blocked: allow popups to move panels to a development window');
   this.records.set(destination,{...w,panels:new Set(),source:label,transfer:id,window:child});
   this.revision++;
   this.transfers.set(id,{source:label,destination,panels:[...q.panel_ids],status:'pending',deadline:Date.now()+15000});
   reply={...this.state(label),transfer_id:id,destination_id:destination,status:'pending'};
  }else if(['ready','status','cancel'].includes(q.operation)){
   const t=this.transfers.get(q.transfer_id);if(!t)throw new Error('Unknown transfer');
   if(q.operation==='ready'?t.destination!==label:t.source!==label)throw new Error('Foreign transfer participant');
   if(q.operation==='cancel'&&t.status==='pending'){t.status='cancelled';this.records.get(t.destination)?.window?.close();}
   if(q.operation==='ready'&&t.status==='pending'){
    const source=this.records.get(t.source);if(!source)throw new Error('Source closed');
    for(const id of t.panels){source.panels.delete(id);w.panels.add(id);}t.status='committed';this.revision++;
   }
   reply={...this.state(label),transfer_id:q.transfer_id,destination_id:t.destination,status:t.status};
  }else if(q.operation==='return'){
   if(label==='main')throw new Error('Main window cannot return to itself');this.close(label);w.window?.close();
  }else if(q.operation!=='state')throw new Error('Unsupported host operation');
  return hostCodec.encodeJson('HostMessage',reply);
 }
}
type BrokerWindow=Window & {__toolsFrontendWindowBroker?:BrowserWindowBroker};
export async function createBrowserWindowHost(options:WindowHostOptions){
 const current=window as BrokerWindow;
 const url=new URL(current.location.href);const label=url.searchParams.get('hostWindow')??'main';
 let broker:BrowserWindowBroker|undefined;
 if(label==='main'){
  broker=current.__toolsFrontendWindowBroker??=new BrowserWindowBroker((...args)=>current.open(...args),url,current.localStorage,current);
 }else{
  const opener=current.opener as BrokerWindow|null;
  if(!opener||opener.closed)throw new Error('Development window opener unavailable; reopen the project in the main window');
  if(opener.location.origin!==current.location.origin)throw new Error('Foreign window origin');
  broker=opener.__toolsFrontendWindowBroker;
  // Forward the original broker through nested popouts.
  if(broker)current.__toolsFrontendWindowBroker=broker;
 }
 if(!broker)throw new Error('Development window session unavailable');
 const session=await createWindowHostSession({...options,exchange:bytes=>broker!.exchange(label,bytes)});
 if(label!=='main'&&session.identity.sessionId!==url.searchParams.get('hostSession')){session.dispose();throw new Error('Stale development window session');}
 return session;
}
