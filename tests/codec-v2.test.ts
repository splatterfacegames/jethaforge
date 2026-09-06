import {expect,it} from 'vitest';
import {readFileSync,readdirSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {resolve,relative} from 'node:path';
import {createCodec} from '../packages/contracts/src/projection';
import {metadata} from '../packages/contracts/src/generated/metadata';

it('preserves the complete frozen codec-v2 resource inventory and byte hashes',()=>{
 const manifest=JSON.parse(readFileSync('schemas/releases/codec-v2/manifest.json','utf8'));
 const files=manifest.roots.flatMap((root:string)=>root.endsWith('/')?readdirSync(root,{recursive:true,withFileTypes:true}).filter(entry=>entry.isFile()).map(entry=>relative('.',resolve(entry.parentPath,entry.name)).replaceAll('\\','/')):[root]);
 expect(files.sort()).toEqual(Object.keys(manifest.files).sort());
 for(const [path,digest] of Object.entries(manifest.files))expect(createHash('sha256').update(readFileSync(path)).digest('hex'),path).toBe(digest);
});

it('uses the captured runtime for valid defaults, absent values and invalid physical scalars',async()=>{
 const {createCodecV2:createFrozenCodec}=await import('../packages/contracts/src');
 const frozen=createFrozenCodec(metadata),current=createCodec(metadata);
 for(const value of [{schema:'frame/v1',source_revision:'r',mesh_revision:'m',producer:'frozen-test',sequence:'18446744073709551615',positions:[]},{schema:'frame/v1',source_revision:'r',mesh_revision:'m',producer:'frozen-test',sequence:'0',positions:[0,1,2]}]){
  const bytes=frozen.encodeJson('Frame',value);expect(bytes).toEqual(current.encodeJson('Frame',value));
  expect(frozen.decodeJson('Frame',bytes)).toEqual(current.decodeJson('Frame',bytes));
 }
 const bytes=frozen.encodeJson('Frame',{schema:'frame/v1',source_revision:'r',mesh_revision:'m',producer:'frozen-test',positions:[0]});
 const view=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength),table=view.getUint32(0,true),vtable=table-view.getInt32(table,true);
 const field=metadata.objects.Frame.fields.find(f=>f.name==='positions')!;
 const slot=table+view.getUint16(vtable+4+field.id*2,true),vector=slot+view.getUint32(slot,true);
 view.setFloat32(vector+4,NaN,true);expect(()=>frozen.decodeJson('Frame',bytes)).toThrow();
 expect(()=>createFrozenCodec(metadata,{maxDepth:65})).toThrow();
});

it('rejects invalid caller depth and accounting before traversal through both public runtimes',async()=>{
 const {createCodecV2}=await import('../packages/contracts/src');
 for(const factory of [createCodec,createCodecV2]){
  const codec=factory(metadata,{maxDepth:1});
  const bytes=codec.encodeJson('Frame',{schema:'frame/v1',source_revision:'r',mesh_revision:'m',producer:'frozen-test',positions:[]});
  for(const depth of [-1,NaN,Infinity,.5,1,Number.MAX_SAFE_INTEGER+1])expect(()=>codec.decodeJson('Frame',bytes,true,{tables:0,apparentBytes:0},depth)).toThrow();
  for(const [field,maximum] of [['tables',100000],['apparentBytes',67108864]] as const){
   for(const count of [-1,NaN,Infinity,.5,maximum+1,Number.MAX_SAFE_INTEGER+1]){
    const budget={tables:0,apparentBytes:0,[field]:count};
    expect(()=>codec.decodeJson('Frame',bytes,true,budget)).toThrow();
    expect(budget[field]).toBe(count);
   }
  }
  const valid={tables:0,apparentBytes:0};expect(codec.decodeJson('Frame',bytes,true,valid).positions).toEqual([]);expect(valid.tables).toBe(1);expect(valid.apparentBytes).toBeGreaterThan(0);
 }
});
