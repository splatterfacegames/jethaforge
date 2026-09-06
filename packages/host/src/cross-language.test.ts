// @vitest-environment node
import {it,expect} from 'vitest';
import {execFileSync} from 'node:child_process';
import {mkdtempSync,writeFileSync,readFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {hostCodec} from './codec';

it('round trips a generated host message TS -> Rust -> TS through the shared codec',()=>{
 const directory=mkdtempSync(join(tmpdir(),'host-codec-'));
 try {
  const value={operation:'ready',app_id:'atelier',project_id:'project-1',session_id:'session-1',window_id:'host-child',generation:42,transfer_id:'transfer-1',source_id:'main',destination_id:'host-child',panel_ids:['editor','viewport'],layout:'{"title":"作業"}',status:'pending',owned_panel_ids:[],ownership_revision:'4294967297'};
  const input=join(directory,'input.tfwh');const output=join(directory,'output.tfwh');
  writeFileSync(input,hostCodec.encodeJson('HostMessage',value));
  const rust=JSON.parse(execFileSync('cargo',['run','--quiet','-p','tools-frontend-host-tauri','--example','host_codec_roundtrip','--',input,output],{encoding:'utf8'}));
  expect(rust).toEqual(value);
  expect(hostCodec.decodeJson('HostMessage',new Uint8Array(readFileSync(output)))).toEqual(value);
 }finally{rmSync(directory,{recursive:true,force:true})}
},120000);
