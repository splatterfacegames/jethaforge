// Generated from BFBS; do not edit.
use super::*;
use serde_json::Value;
#[allow(non_snake_case)]
fn parse_RetainedRuntimePayload(v: &Value) -> RetainedRuntimePayloadT { let mut result = RetainedRuntimePayloadT::default();
if let Some(value) = v.get("value").filter(|v| !v.is_null()) { result.value = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("note").filter(|v| !v.is_null()) { result.note = Some(value.as_str().unwrap().to_owned()); }
result }
pub(crate) fn encode_raw(name:&str,v:&Value)->Result<Vec<u8>,String>{ let mut b=flatbuffers::FlatBufferBuilder::new(); match name {
"RetainedRuntimePayload"=>{let value=parse_RetainedRuntimePayload(v); let root=value.pack(&mut b); b.finish(root, Some("RTF1"));},
 _=>return Err("Unknown root".into()) } Ok(b.finished_data().to_vec()) }
pub(crate) fn decode_raw(name:&str,b:&[u8])->Result<Value,String>{let options=flatbuffers::VerifierOptions {max_depth:64,max_tables:100000,max_apparent_size:64*1024*1024,..Default::default()}; match name {
"RetainedRuntimePayload"=>serde_json::to_value(flatbuffers::root_with_opts::<RetainedRuntimePayload>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
 _=>Err("Unknown root".into()) }}
