import {inspectCommonV1} from './releases/common_v1';
export interface RegisteredCodec {metadata:any;codec:{encodeJson:(root:string,value:any)=>Uint8Array;decodeJson:(root:string,bytes:Uint8Array)=>any}}
/** Retained bindings win over changed aggregate descriptors; duplicate retained keys fail. */
export function createCatalogDispatch(current:RegisteredCodec,retained:RegisteredCodec[]=[]){
 const bindings=new Map<string,{handle:RegisteredCodec;registration:any}>();
 for(const [index,handle] of [...retained,current].entries())for(const [key,root] of Object.entries(handle.metadata.catalog)){
  const parts=key.split('|');if(parts.length!==2||parts.some(p=>!p))throw Error('Invalid binding');
  if(bindings.has(key)){if(index<retained.length)throw Error('Duplicate retained binding');continue}
  const namespace=handle.metadata.objects[root as string]?.namespace;const digest=handle.metadata.descriptor_sha256;
  if(!namespace||!digest)throw Error('Missing payload descriptor');
  bindings.set(key,{handle,registration:{catalog_revision:parts[0],kind:parts[1],input_type:`${namespace}.${root}`,descriptor_sha256:digest,input_json_schema:{$ref:`json-schema.json#/$defs/${root}`}}});
 }
 const selected=(revision:string,kind:string)=>{if(typeof revision!=='string'||typeof kind!=='string'||revision.includes('|')||kind.includes('|'))throw Error('SCHEMA_INCOMPATIBLE');const found=bindings.get(`${revision}|${kind}`);if(!found)throw Error('SCHEMA_INCOMPATIBLE: unknown catalog/kind registration');return found};
 const handle=(value:any)=>selected(value.catalog_revision??'',value.kind??'').handle;
 return {catalog:[...bindings].sort(([a],[b])=>a.localeCompare(b)).map(([,v])=>structuredClone(v.registration)),descriptorDigest:current.metadata.descriptor_sha256,
  operationRegistration:(revision:string,kind:string)=>structuredClone(selected(revision,kind).registration),
  encodeJson:(root:string,value:any)=>(['OperationRequest','OperationReceipt'].includes(root)?handle(value):current).codec.encodeJson(root,value),
  decodeJson:(root:string,bytes:Uint8Array)=>(['OperationRequest','OperationReceipt'].includes(root)?handle(inspectCommonV1(root,bytes)):current).codec.decodeJson(root,bytes)};
}
