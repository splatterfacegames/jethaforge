import {it,expect} from 'vitest';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {createHash} from 'node:crypto';
import {createCatalogDispatch} from './catalog';
import {createCodec} from './projection';
import {createCodec as createCodecV1} from './releases/v1';
import {metadata as currentCommon} from './generated/metadata';
it('keeps published normalizers byte-for-byte immutable',()=>{
 for(const release of ['codec-v1','common-v1']){const manifest=JSON.parse(readFileSync(resolve(`schemas/releases/${release}/manifest.json`),'utf8'));
 for(const [path,digest] of Object.entries(manifest.files))expect(createHash('sha256').update(readFileSync(resolve(path))).digest('hex')).toBe(digest);}
});
it('freezes registrations and prevents callers from mutating lookup through discovery',()=>{
 const metadata={catalog:{'original/v1|edit/v1':'Payload'},objects:{Payload:{namespace:'Fixture'}},descriptor_sha256:'a'.repeat(64)};
 const codec={encodeJson:()=>new Uint8Array(),decodeJson:()=>({})};
 const original={metadata,codec};const changed={metadata:{...metadata,descriptor_sha256:'b'.repeat(64)},codec};
 const dispatch=createCatalogDispatch(changed,[original]);dispatch.catalog[0].descriptor_sha256='caller mutation';
 expect(dispatch.operationRegistration('original/v1','edit/v1').descriptor_sha256).toBe(metadata.descriptor_sha256);
 expect(()=>createCatalogDispatch(changed,[original,original])).toThrow('Duplicate retained binding');
 expect(()=>dispatch.operationRegistration('missing','edit/v1')).toThrow('SCHEMA_INCOMPATIBLE');
});

it('selector ignores future mutations to the current shared common descriptor',()=>{
 const retainedMetadata:any=structuredClone(currentCommon);retainedMetadata.catalog={'original/v1|edit/v1':'ResourceRef'};const retained={metadata:retainedMetadata,codec:createCodecV1(retainedMetadata)};
 const fields=(currentCommon as any).objects.OperationReceipt.fields;const saved=[...fields];
 try{
  fields.push({...fields[0],name:'future_field',id:11,offset:26,required:false,optional:false,default_integer:0,type:{base_type:'UInt',index:-1}});
  const nextMetadata:any=structuredClone(currentCommon);nextMetadata.catalog=retainedMetadata.catalog;const next={metadata:nextMetadata,codec:createCodec(nextMetadata)};
  const value={operation_id:'old',kind:'edit/v1',catalog_revision:'original/v1',target:{type:'document',id:'one'},future_field:1};
  const bytes=next.codec.encodeJson('OperationReceipt',value);const view=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);const table=view.getUint32(0,true);const vt=table-view.getInt32(table,true);view.setUint16(vt+26,bytes.length+16,true);
  const dispatch=createCatalogDispatch(next,[retained]);expect(dispatch.decodeJson('OperationReceipt',bytes)).toEqual(retained.codec.decodeJson('OperationReceipt',bytes));
  expect(()=>next.codec.decodeJson('OperationReceipt',bytes)).toThrow();
 }finally{fields.splice(0,fields.length,...saved)}
});
