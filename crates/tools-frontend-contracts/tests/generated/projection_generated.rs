// Generated from BFBS; do not edit.
use crate::*;
use serde_json::Value;
#[allow(non_snake_case)]
fn parse_FixtureChild(v: &Value) -> FixtureChildT { let mut result = FixtureChildT::default();
if let Some(value) = v.get("value").filter(|v| !v.is_null()) { result.value = value.as_f64().unwrap() as f64; }
if let Some(value) = v.get("flag").filter(|v| !v.is_null()) { result.flag = value.as_bool().unwrap() as bool; }
result }
#[allow(non_snake_case)]
fn parse_RawFixture(v: &Value) -> RawFixtureT { let mut result = RawFixtureT::default();
if let Some(value) = v.get("reading").filter(|v| !v.is_null()) { result.reading = value.as_f64().unwrap() as f64; }
if let Some(value) = v.get("samples").filter(|v| !v.is_null()) { result.samples = Some(value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f64).collect()); }
if let Some(value) = v.get("id").filter(|v| !v.is_null()) { result.id = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("ids").filter(|v| !v.is_null()) { result.ids = Some(value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u64).collect()); }
if let Some(value) = v.get("flag").filter(|v| !v.is_null()) { result.flag = value.as_bool().unwrap() as bool; }
if let Some(value) = v.get("state").filter(|v| !v.is_null()) { result.state = FixtureCheck(value.as_u64().unwrap() as u8); }
if let Some(value) = v.get("states").filter(|v| !v.is_null()) { result.states = Some(value.as_array().unwrap().iter().map(|v| FixtureCheck(v.as_u64().unwrap() as u8)).collect()); }
if let Some(value) = v.get("child").filter(|v| !v.is_null()) { result.child = Some(Box::new(parse_FixtureChild(value))); }
if let Some(value) = v.get("children").filter(|v| !v.is_null()) { result.children = Some(value.as_array().unwrap().iter().map(|v| parse_FixtureChild(v)).collect()); }
if let Some(value) = v.get("name").filter(|v| !v.is_null()) { result.name = Some(value.as_str().unwrap().to_owned()); }
if let Some(value) = v.get("required_samples").filter(|v| !v.is_null()) { result.required_samples = value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f64).collect(); }
if let Some(value) = v.get("required_name").filter(|v| !v.is_null()) { result.required_name = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_RawFixtureSibling(v: &Value) -> RawFixtureSiblingT { let mut result = RawFixtureSiblingT::default();
if let Some(value) = v.get("reading").filter(|v| !v.is_null()) { result.reading = value.as_f64().unwrap() as f64; }
if let Some(value) = v.get("required_samples").filter(|v| !v.is_null()) { result.required_samples = value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f64).collect(); }
result }
pub(crate) fn encode_raw(name:&str,v:&Value)->Result<Vec<u8>,String>{ let mut b=flatbuffers::FlatBufferBuilder::new(); match name {
"FixtureChild"=>{let value=parse_FixtureChild(v); let root=value.pack(&mut b); b.finish(root, None);},
"RawFixture"=>{let value=parse_RawFixture(v); let root=value.pack(&mut b); b.finish(root, Some("TFX1"));},
"RawFixtureSibling"=>{let value=parse_RawFixtureSibling(v); let root=value.pack(&mut b); b.finish(root, None);},
 _=>return Err("Unknown root".into()) } Ok(b.finished_data().to_vec()) }
pub(crate) fn decode_raw(name:&str,b:&[u8])->Result<Value,String>{let options=flatbuffers::VerifierOptions {max_depth:64,max_tables:100000,max_apparent_size:64*1024*1024,..Default::default()}; match name {
"FixtureChild"=>serde_json::to_value(flatbuffers::root_with_opts::<FixtureChild>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"RawFixture"=>serde_json::to_value(flatbuffers::root_with_opts::<RawFixture>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"RawFixtureSibling"=>serde_json::to_value(flatbuffers::root_with_opts::<RawFixtureSibling>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
 _=>Err("Unknown root".into()) }}
