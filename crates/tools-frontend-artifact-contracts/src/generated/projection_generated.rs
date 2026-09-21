// Generated from BFBS; do not edit.
use crate::*;
use serde_json::Value;
use tools_frontend_runtime_contracts::*;
#[allow(non_snake_case)]
fn parse_ArtifactPayloadReference(v: &Value) -> ArtifactPayloadReferenceT { let mut result = ArtifactPayloadReferenceT::default();
if let Some(value) = v.get("artifact").filter(|v| !v.is_null()) { result.artifact = Box::new(parse_ArtifactDescriptor(value)); }
if let Some(value) = v.get("catalog_revision").filter(|v| !v.is_null()) { result.catalog_revision = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("kind").filter(|v| !v.is_null()) { result.kind = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("descriptor_sha256").filter(|v| !v.is_null()) { result.descriptor_sha256 = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("root").filter(|v| !v.is_null()) { result.root = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_ArtifactDescriptor(v: &Value) -> ArtifactDescriptorT { let mut result = ArtifactDescriptorT::default();
if let Some(value) = v.get("key").filter(|v| !v.is_null()) { result.key = Box::new(parse_ArtifactKey(value)); }
if let Some(value) = v.get("blob").filter(|v| !v.is_null()) { result.blob = Box::new(parse_BlobRef(value)); }
if let Some(value) = v.get("original_name").filter(|v| !v.is_null()) { result.original_name = Some(value.as_str().unwrap().to_owned()); }
if let Some(value) = v.get("declared_media_type").filter(|v| !v.is_null()) { result.declared_media_type = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("verified_media_type").filter(|v| !v.is_null()) { result.verified_media_type = Some(value.as_str().unwrap().to_owned()); }
if let Some(value) = v.get("producer_attempt").filter(|v| !v.is_null()) { result.producer_attempt = Some(value.as_str().unwrap().to_owned()); }
if let Some(value) = v.get("sources").filter(|v| !v.is_null()) { result.sources = Some(value.as_array().unwrap().iter().map(|v| parse_RevisionPin(v)).collect()); }
if let Some(value) = v.get("kind").filter(|v| !v.is_null()) { result.kind = Some(value.as_str().unwrap().to_owned()); }
if let Some(value) = v.get("descriptor").filter(|v| !v.is_null()) { result.descriptor = Some(value.as_str().unwrap().to_owned()); }
if let Some(value) = v.get("partial").filter(|v| !v.is_null()) { result.partial = value.as_bool().unwrap() as bool; }
result }
#[allow(non_snake_case)]
fn parse_ArtifactInput(v: &Value) -> ArtifactInputT { let mut result = ArtifactInputT::default();
if let Some(value) = v.get("key").filter(|v| !v.is_null()) { result.key = Box::new(parse_ArtifactKey(value)); }
if let Some(value) = v.get("blob").filter(|v| !v.is_null()) { result.blob = Box::new(parse_BlobRef(value)); }
result }
#[allow(non_snake_case)]
fn parse_ArtifactKey(v: &Value) -> ArtifactKeyT { let mut result = ArtifactKeyT::default();
if let Some(value) = v.get("namespace").filter(|v| !v.is_null()) { result.namespace = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("artifact_id").filter(|v| !v.is_null()) { result.artifact_id = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_ArtifactRead(v: &Value) -> ArtifactReadT { let mut result = ArtifactReadT::default();
if let Some(value) = v.get("key").filter(|v| !v.is_null()) { result.key = Box::new(parse_ArtifactKey(value)); }
if let Some(value) = v.get("offset").filter(|v| !v.is_null()) { result.offset = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("count").filter(|v| !v.is_null()) { result.count = value.as_u64().unwrap() as u32; }
result }
#[allow(non_snake_case)]
fn parse_BeginUpload(v: &Value) -> BeginUploadT { let mut result = BeginUploadT::default();
if let Some(value) = v.get("namespace").filter(|v| !v.is_null()) { result.namespace = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("upload_id").filter(|v| !v.is_null()) { result.upload_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("declared_bytes").filter(|v| !v.is_null()) { result.declared_bytes = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("maximum_bytes").filter(|v| !v.is_null()) { result.maximum_bytes = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("expected_sha256").filter(|v| !v.is_null()) { result.expected_sha256 = Some(value.as_str().unwrap().to_owned()); }
if let Some(value) = v.get("original_name").filter(|v| !v.is_null()) { result.original_name = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("declared_media_type").filter(|v| !v.is_null()) { result.declared_media_type = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_BlobRef(v: &Value) -> BlobRefT { let mut result = BlobRefT::default();
if let Some(value) = v.get("sha256").filter(|v| !v.is_null()) { result.sha256 = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("byte_count").filter(|v| !v.is_null()) { result.byte_count = value.as_u64().unwrap() as u64; }
result }
#[allow(non_snake_case)]
fn parse_BoundPayload(v: &Value) -> BoundPayloadT { let mut result = BoundPayloadT::default();
if let Some(value) = v.get("catalog_revision").filter(|v| !v.is_null()) { result.catalog_revision = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("kind").filter(|v| !v.is_null()) { result.kind = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("descriptor_sha256").filter(|v| !v.is_null()) { result.descriptor_sha256 = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("root").filter(|v| !v.is_null()) { result.root = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("bytes").filter(|v| !v.is_null()) { result.bytes = value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u8).collect(); }
result }
#[allow(non_snake_case)]
fn parse_RevisionPin(v: &Value) -> RevisionPinT { let mut result = RevisionPinT::default();
if let Some(value) = v.get("namespace").filter(|v| !v.is_null()) { result.namespace = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("resource").filter(|v| !v.is_null()) { result.resource = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("revision").filter(|v| !v.is_null()) { result.revision = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("snapshot_sha256").filter(|v| !v.is_null()) { result.snapshot_sha256 = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_SealUpload(v: &Value) -> SealUploadT { let mut result = SealUploadT::default();
if let Some(value) = v.get("namespace").filter(|v| !v.is_null()) { result.namespace = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("upload_id").filter(|v| !v.is_null()) { result.upload_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("artifact_id").filter(|v| !v.is_null()) { result.artifact_id = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_UploadView(v: &Value) -> UploadViewT { let mut result = UploadViewT::default();
if let Some(value) = v.get("upload_id").filter(|v| !v.is_null()) { result.upload_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("offset").filter(|v| !v.is_null()) { result.offset = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("sealed_artifact_id").filter(|v| !v.is_null()) { result.sealed_artifact_id = Some(value.as_str().unwrap().to_owned()); }
result }
pub(crate) fn encode_raw(name:&str,v:&Value)->Result<Vec<u8>,String>{ let mut b=flatbuffers::FlatBufferBuilder::new(); match name {
"ArtifactPayloadReference"=>{let value=parse_ArtifactPayloadReference(v); let root=value.pack(&mut b); b.finish(root, Some("TFP1"));},
"ArtifactDescriptor"=>{let value=parse_ArtifactDescriptor(v); let root=value.pack(&mut b); b.finish(root, Some("TFA1"));},
"ArtifactInput"=>{let value=parse_ArtifactInput(v); let root=value.pack(&mut b); b.finish(root, None);},
"ArtifactKey"=>{let value=parse_ArtifactKey(v); let root=value.pack(&mut b); b.finish(root, None);},
"ArtifactRead"=>{let value=parse_ArtifactRead(v); let root=value.pack(&mut b); b.finish(root, None);},
"BeginUpload"=>{let value=parse_BeginUpload(v); let root=value.pack(&mut b); b.finish(root, None);},
"BlobRef"=>{let value=parse_BlobRef(v); let root=value.pack(&mut b); b.finish(root, None);},
"BoundPayload"=>{let value=parse_BoundPayload(v); let root=value.pack(&mut b); b.finish(root, None);},
"RevisionPin"=>{let value=parse_RevisionPin(v); let root=value.pack(&mut b); b.finish(root, None);},
"SealUpload"=>{let value=parse_SealUpload(v); let root=value.pack(&mut b); b.finish(root, None);},
"UploadView"=>{let value=parse_UploadView(v); let root=value.pack(&mut b); b.finish(root, None);},
 _=>return Err("Unknown root".into()) } Ok(b.finished_data().to_vec()) }
pub(crate) fn decode_raw(name:&str,b:&[u8])->Result<Value,String>{let options=flatbuffers::VerifierOptions {max_depth:64,max_tables:100000,max_apparent_size:64*1024*1024,..Default::default()}; match name {
"ArtifactPayloadReference"=>serde_json::to_value(flatbuffers::root_with_opts::<ArtifactPayloadReference>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"ArtifactDescriptor"=>serde_json::to_value(flatbuffers::root_with_opts::<ArtifactDescriptor>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"ArtifactInput"=>serde_json::to_value(flatbuffers::root_with_opts::<ArtifactInput>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"ArtifactKey"=>serde_json::to_value(flatbuffers::root_with_opts::<ArtifactKey>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"ArtifactRead"=>serde_json::to_value(flatbuffers::root_with_opts::<ArtifactRead>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"BeginUpload"=>serde_json::to_value(flatbuffers::root_with_opts::<BeginUpload>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"BlobRef"=>serde_json::to_value(flatbuffers::root_with_opts::<BlobRef>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"BoundPayload"=>serde_json::to_value(flatbuffers::root_with_opts::<BoundPayload>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"RevisionPin"=>serde_json::to_value(flatbuffers::root_with_opts::<RevisionPin>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"SealUpload"=>serde_json::to_value(flatbuffers::root_with_opts::<SealUpload>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"UploadView"=>serde_json::to_value(flatbuffers::root_with_opts::<UploadView>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
 _=>Err("Unknown root".into()) }}
