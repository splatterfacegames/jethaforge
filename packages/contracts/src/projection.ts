import * as flatbuffers from 'flatbuffers';
import { verifyBuffer } from './raw';
// Generic runtime policy. Table shapes, field presence, units and bindings come from BFBS.
export interface DecodeBudget { tables: number; apparentBytes: number }
export interface DecodeLimits { maxBytes?: number; maxDepth?: number; maxStringBytes?: number; maxTables?: number; maxApparentBytes?: number; stringLimits?: Readonly<Record<string, number>> }
export function createCodec(metadata: any, limits: DecodeLimits = {}) {
 const maxBytes=limits.maxBytes??16777216,maxDepth=limits.maxDepth??64;
 const maxStringBytes=limits.maxStringBytes??16777216,stringLimits={...limits.stringLimits};
 if(!Number.isInteger(maxBytes)||maxBytes<8||maxBytes>16777216||!Number.isInteger(maxDepth)||maxDepth<1||maxDepth>64)throw new Error('Invalid codec limits');
 if(!Number.isInteger(maxStringBytes)||maxStringBytes<1||maxStringBytes>16777216||Object.values(stringLimits).some(n=>!Number.isInteger(n)||n<1||n>16777216))throw new Error('Invalid string limits');
 if((limits.maxTables!==undefined&&(!Number.isInteger(limits.maxTables)||limits.maxTables<1||limits.maxTables>100000))||(limits.maxApparentBytes!==undefined&&(!Number.isInteger(limits.maxApparentBytes)||limits.maxApparentBytes<1||limits.maxApparentBytes>67108864)))throw new Error('Invalid resource limits');
 metadata=JSON.parse(JSON.stringify(metadata));
 const freeze=(value:any):any=>{if(value&&typeof value==='object'){Object.values(value).forEach(freeze);Object.freeze(value)}return value};freeze(metadata);
 const fail=(message:string):never=>{throw new Error(message)};
 const binding=(value:any):string=>metadata.catalog[`${value.catalog_revision}|${value.kind}`]??fail('SCHEMA_INCOMPATIBLE');
 const envelope=(value:any)=>{if(value.schema!=='app.operation-request/v1'||value.protocol_version!=='1')fail('PROTOCOL_INCOMPATIBLE')};
 const scalar=(type:any,value:any):any=>{
  const base=type.base_type;
  if(base==='String')return typeof value==='string'?value:fail('Expected string');
  if(base==='Bool')return typeof value==='boolean'?value:fail('Expected bool');
  if(base==='Double'||base==='Float')return typeof value==='number'&&Number.isFinite(value)&&(base!=='Float'||Number.isFinite(Math.fround(value)))?(value===0?0:value):fail('Expected finite quantity');
  if(base==='ULong'||base==='Long'){
   if(typeof value!=='string'||! /^-?(0|[1-9][0-9]*)$/.test(value))fail('int64 must be canonical decimal string');
   const n=BigInt(value); const signed=base==='Long';
   if(n<(signed?-(1n<<63n):0n)||n>(signed?(1n<<63n)-1n:(1n<<64n)-1n)||n.toString()!==value)fail('int64 outside range');
   return n;
  }
  if(type.index>=0){const values=metadata.enums[type.index]?.values;if(values){if(typeof value==='string')value=values[value];if(!Object.values(values).includes(value))fail('Unknown enum value')}}
  const ranges:Record<string,[number,number]>={UByte:[0,255],Byte:[-128,127],UShort:[0,65535],Short:[-32768,32767],UInt:[0,4294967295],Int:[-2147483648,2147483647]};
  const range=ranges[base];if(!range||!Number.isInteger(value)||value<range[0]||value>range[1])fail('Integer outside range');return value;
 };
 const encodeJson=(root:string,input:any):Uint8Array=>{
  let value=input;
  if(root==='OperationRequest'){envelope(input);value={...input,parameters:Array.from(encodeJson(binding(input),input.parameters))}}
  const builder=new flatbuffers.Builder();
  // Generated TS object APIs collapse absent vectors to []; build from descriptor
  // presence so unknown/absent and an explicitly supplied empty collection survive.
  const methods:Record<string,string>={Bool:'Int8',Byte:'Int8',UByte:'Int8',Short:'Int16',UShort:'Int16',Int:'Int32',UInt:'Int32',Long:'Int64',ULong:'Int64',Float:'Float32',Double:'Float64'};
  const width=(base:string)=>['Double','Long','ULong'].includes(base)?8:['Bool','Byte','UByte'].includes(base)?1:['Short','UShort'].includes(base)?2:4;
  const pack=(name:string,input:any,depth:number):number=>{
   if(depth>=maxDepth)fail('Maximum depth exceeded');const def=metadata.objects[name]??fail('Unknown root');
   if(def.attributes.json_wrapper)input={[def.attributes.json_wrapper]:input};
   if(!input||typeof input!=='object'||Array.isArray(input))fail('Expected object');
   for(const key of Object.keys(input))if(!def.fields.some((f:any)=>!f.deprecated&&f.name===key))fail(`Unknown field ${key}`);
   const prepared:any[]=[];
   for(const f of def.fields){if(f.deprecated)continue;const t=f.type;const base=t.base_type;let v=input[f.name];
    if(v===undefined||v===null){if(f.required)fail(`Required ${f.name}`);continue}
    if(base==='Obj')v=pack(t.object,v,depth+1);
    else if(base==='String'){v=scalar(t,v);if(new TextEncoder().encode(v).length>(stringLimits[f.name]??maxStringBytes))fail('String limit exceeded');v=builder.createString(v)}
    else if(base==='Vector'){
     if(!Array.isArray(v)||v.length>1000000)fail('Invalid vector');
     const e=t.element;const values=v.map((x:any)=>{if(e==='Obj')return pack(t.object,x,depth+1);if(e==='String'){x=scalar({...t,base_type:e},x);if(new TextEncoder().encode(x).length>(stringLimits[f.name]??maxStringBytes))fail('String limit exceeded');return builder.createString(x)}return scalar({...t,base_type:e},x)});
     builder.startVector(width(e),values.length,width(e));
     for(let i=values.length-1;i>=0;i--){if(e==='Obj'||e==='String')builder.addOffset(values[i]);else (builder as any)['add'+methods[e]](e==='Bool'?Number(values[i]):values[i])}
     v=builder.endVector();
    }else v=scalar(t,v);
    prepared.push([f,v]);
   }
   builder.startObject(def.fields.length);
   for(const [f,v] of prepared){const base=f.type.base_type;if(['Obj','String','Vector'].includes(base))builder.addFieldOffset(f.id,v,0);else {let d=['Double','Float'].includes(base)?f.default_real:f.default_integer;if(['ULong','Long'].includes(base))d=BigInt(d);(builder as any)['addField'+methods[base]](f.id,base==='Bool'?Number(v):v,f.optional?null:d)}}
   return builder.endObject();
  };
  builder.finish(pack(root,value,0),metadata.identifiers?.[root]);
  const bytes=builder.asUint8Array();if(bytes.length>maxBytes)fail('LIMIT_EXCEEDED');return bytes;
 };
 const decodeJson=(root:string,bytes:Uint8Array,expand=true,budget:DecodeBudget={tables:0,apparentBytes:0},initialDepth=0):any=>{
  if(!Number.isSafeInteger(initialDepth)||initialDepth<0||initialDepth>=maxDepth)fail('Invalid decode depth');
  if(!budget||!Number.isSafeInteger(budget.tables)||budget.tables<0||budget.tables>100000||!Number.isSafeInteger(budget.apparentBytes)||budget.apparentBytes<0||budget.apparentBytes>67108864)fail('Invalid decode budget');
  if(bytes.length<4||bytes.length>maxBytes)fail('Invalid buffer size');
  const view=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
  const charge=(count:number)=>{budget.apparentBytes+=count;if(budget.apparentBytes>64*1024*1024)fail('Apparent size limit exceeded')};
  const bounds=(offset:number,length:number)=>{if(!Number.isSafeInteger(offset)||offset<0||length<0||offset+length>bytes.length)fail('Buffer bounds violation')};
  const aligned=(p:number,width:number)=>{if(p%width!==0)fail('Misaligned field')};
  const u16=(p:number)=>{bounds(p,2);aligned(p,2);return view.getUint16(p,true)};
  const u32=(p:number)=>{bounds(p,4);aligned(p,4);return view.getUint32(p,true)};
  const indirect=(p:number)=>{const offset=u32(p);if(offset<4)fail('Invalid offset');return p+offset};
  const readScalar=(t:any,p:number):any=>{
   const methods:Record<string,[number,string]>={Bool:[1,'getUint8'],UByte:[1,'getUint8'],Byte:[1,'getInt8'],UShort:[2,'getUint16'],Short:[2,'getInt16'],UInt:[4,'getUint32'],Int:[4,'getInt32'],ULong:[8,'getBigUint64'],Long:[8,'getBigInt64'],Float:[4,'getFloat32'],Double:[8,'getFloat64']};
   const spec=methods[t.base_type]??fail('Unknown scalar');bounds(p,spec[0]);aligned(p,spec[0]);let v=(view as any)[spec[1]](p,true);
   if(t.base_type==='Bool'){if(v>1)fail('Invalid boolean');v=!!v}
   if(typeof v==='bigint')v=v.toString();scalar(t,v);return v;
  };
  const string=(p:number,name:string)=>{const start=indirect(p);const n=u32(start);bounds(start+4,n+1);if(n>(stringLimits[name]??maxStringBytes))fail('String limit exceeded');charge(n+5);if(bytes[start+4+n]!==0)fail('Missing string terminator');return new TextDecoder('utf-8',{fatal:true}).decode(bytes.subarray(start+4,start+4+n))};
  const table=(name:string,p:number,depth:number):any=>{
   if(depth>=maxDepth||++budget.tables>100000)fail('Verifier resource limit');bounds(p,4);aligned(p,4);
   const vt=p-view.getInt32(p,true);const size=u16(vt);const objectSize=u16(vt+2);if(size<4||size%2!==0||objectSize<4)fail('Invalid vtable');bounds(vt,size);bounds(p,objectSize);charge(size+objectSize);
   const def=metadata.objects[name]??fail('Unknown root');const result:any={};
   for(const f of def.fields){if(f.deprecated)continue;const slot=4+f.id*2;const offset=slot<size?u16(vt+slot):0;const t=f.type;const base=t.base_type;
    if(offset===0){if(f.required)fail(`Required ${f.name}`);if(!f.optional&&!['String','Obj','Vector'].includes(base)){let v=['Float','Double'].includes(base)?f.default_real:f.default_integer;result[f.name]=['Long','ULong'].includes(base)?String(v):base==='Bool'?!!v:v}continue}
    const width=base==='Double'||base==='ULong'||base==='Long'?8:base==='UByte'||base==='Byte'||base==='Bool'?1:base==='UShort'||base==='Short'?2:4;
    if(offset<4||offset+width>objectSize)fail('Field outside table');const field=p+offset;
    if(base==='Obj')result[f.name]=table(t.object,indirect(field),depth+1);
    else if(base==='String')result[f.name]=string(field,f.name);
    else if(base==='Vector'){
     const start=indirect(field);const length=u32(start);if(length>1000000)fail('Vector limit');
     const element={...t,base_type:t.element};const widths:any={Bool:1,UByte:1,Byte:1,UShort:2,Short:2,ULong:8,Long:8,Double:8};const width=widths[t.element]??4;bounds(start+4,length*width);aligned(start+4,width);charge(4+length*width);
     result[f.name]=Array.from({length},(_,i)=>{const pos=start+4+i*width;return t.element==='Obj'?table(t.object,indirect(pos),depth+1):t.element==='String'?string(pos,f.name):readScalar(element,pos)});
    }else result[f.name]=readScalar(t,field);
   }
   return def.attributes.json_wrapper?result[def.attributes.json_wrapper]:result;
  };
  const identifier=metadata.identifiers?.[root];
  if(identifier&&(bytes.length<8||String.fromCharCode(...bytes.subarray(4,8))!==identifier))fail('Invalid root identifier');
  const value=table(root,indirect(0),initialDepth);
  if(root==='OperationRequest'){envelope(value);if(!expand)return value;value.parameters=decodeJson(binding(value),Uint8Array.from(value.parameters),true,budget,initialDepth+1)}
  return value;
 };
 // Strict raw verification shares the descriptor but never projects a table graph.
 const verifyRoot=(root:string,bytes:Uint8Array):void=>{verifyBuffer(metadata,root,bytes,undefined,undefined,0)};
 const verifyRootWithBudget=(root:string,bytes:Uint8Array,rawLimits:DecodeLimits,budget:DecodeBudget,initialDepth:number):void=>{verifyBuffer(metadata,root,bytes,rawLimits,budget,initialDepth)};
 return {metadata,encodeJson,decodeJson,verifyRoot,verifyRootWithBudget,inspectOperation:(bytes:Uint8Array)=>decodeJson('OperationRequest',bytes,false),catalog:metadata.catalog,descriptorDigest:metadata.descriptor_sha256};
}
