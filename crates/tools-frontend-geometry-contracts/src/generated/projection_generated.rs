// Generated from BFBS; do not edit.
use crate::*;
use serde_json::Value;
#[allow(non_snake_case)]
fn parse_Matrix4d(v: &Value) -> Matrix4dT { let mut result = Matrix4dT::default();
if let Some(value) = v.get("values").filter(|v| !v.is_null()) { result.values = value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f64).collect(); }
result }
#[allow(non_snake_case)]
fn parse_MeshArtifact(v: &Value) -> MeshArtifactT { let mut result = MeshArtifactT::default();
if let Some(value) = v.get("data").filter(|v| !v.is_null()) { result.data = Box::new(parse_MeshData(value)); }
result }
#[allow(non_snake_case)]
fn parse_MeshData(v: &Value) -> MeshDataT { let mut result = MeshDataT::default();
if let Some(value) = v.get("positions").filter(|v| !v.is_null()) { result.positions = value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f64).collect(); }
if let Some(value) = v.get("triangles").filter(|v| !v.is_null()) { result.triangles = value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u32).collect(); }
if let Some(value) = v.get("vertex_ids").filter(|v| !v.is_null()) { result.vertex_ids = value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u64).collect(); }
if let Some(value) = v.get("face_ids").filter(|v| !v.is_null()) { result.face_ids = value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u64).collect(); }
result }
#[allow(non_snake_case)]
fn parse_MeshDiagnostic(v: &Value) -> MeshDiagnosticT { let mut result = MeshDiagnosticT::default();
if let Some(value) = v.get("code").filter(|v| !v.is_null()) { result.code = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("target").filter(|v| !v.is_null()) { result.target = Some(Box::new(parse_OptionalU64(value))); }
if let Some(value) = v.get("detail").filter(|v| !v.is_null()) { result.detail = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_MeshProfileRecord(v: &Value) -> MeshProfileRecordT { let mut result = MeshProfileRecordT::default();
if let Some(value) = v.get("position_tolerance").filter(|v| !v.is_null()) { result.position_tolerance = value.as_f64().unwrap() as f64; }
if let Some(value) = v.get("relative_tolerance").filter(|v| !v.is_null()) { result.relative_tolerance = value.as_f64().unwrap() as f64; }
if let Some(value) = v.get("max_vertices").filter(|v| !v.is_null()) { result.max_vertices = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("max_triangles").filter(|v| !v.is_null()) { result.max_triangles = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("max_work").filter(|v| !v.is_null()) { result.max_work = value.as_u64().unwrap() as u64; }
result }
#[allow(non_snake_case)]
fn parse_MeshTopology(v: &Value) -> MeshTopologyT { let mut result = MeshTopologyT::default();
if let Some(value) = v.get("vertex_ids").filter(|v| !v.is_null()) { result.vertex_ids = value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u64).collect(); }
if let Some(value) = v.get("triangles").filter(|v| !v.is_null()) { result.triangles = value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u32).collect(); }
if let Some(value) = v.get("face_ids").filter(|v| !v.is_null()) { result.face_ids = value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u64).collect(); }
result }
#[allow(non_snake_case)]
fn parse_MeshValidationRecord(v: &Value) -> MeshValidationRecordT { let mut result = MeshValidationRecordT::default();
if let Some(value) = v.get("finite").filter(|v| !v.is_null()) { result.finite = Check(value.as_u64().unwrap() as u8); }
if let Some(value) = v.get("nondegenerate").filter(|v| !v.is_null()) { result.nondegenerate = Check(value.as_u64().unwrap() as u8); }
if let Some(value) = v.get("edge_manifold").filter(|v| !v.is_null()) { result.edge_manifold = Check(value.as_u64().unwrap() as u8); }
if let Some(value) = v.get("vertex_manifold").filter(|v| !v.is_null()) { result.vertex_manifold = Check(value.as_u64().unwrap() as u8); }
if let Some(value) = v.get("oriented").filter(|v| !v.is_null()) { result.oriented = Check(value.as_u64().unwrap() as u8); }
if let Some(value) = v.get("self_intersection_free").filter(|v| !v.is_null()) { result.self_intersection_free = Check(value.as_u64().unwrap() as u8); }
if let Some(value) = v.get("components").filter(|v| !v.is_null()) { result.components = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("boundary_edges").filter(|v| !v.is_null()) { result.boundary_edges = value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u64).collect(); }
if let Some(value) = v.get("diagnostics").filter(|v| !v.is_null()) { result.diagnostics = value.as_array().unwrap().iter().map(|v| parse_MeshDiagnostic(v)).collect(); }
result }
#[allow(non_snake_case)]
fn parse_OptionalJointIndex(v: &Value) -> OptionalJointIndexT { let mut result = OptionalJointIndexT::default();
if let Some(value) = v.get("value").filter(|v| !v.is_null()) { result.value = value.as_u64().unwrap() as u32; }
result }
#[allow(non_snake_case)]
fn parse_OptionalU64(v: &Value) -> OptionalU64T { let mut result = OptionalU64T::default();
if let Some(value) = v.get("value").filter(|v| !v.is_null()) { result.value = value.as_u64().unwrap() as u64; }
result }
#[allow(non_snake_case)]
fn parse_Point3d(v: &Value) -> Point3dT { let mut result = Point3dT::default();
if let Some(value) = v.get("values").filter(|v| !v.is_null()) { result.values = value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f64).collect(); }
result }
#[allow(non_snake_case)]
fn parse_PoseArtifact(v: &Value) -> PoseArtifactT { let mut result = PoseArtifactT::default();
if let Some(value) = v.get("data").filter(|v| !v.is_null()) { result.data = Box::new(parse_PoseData(value)); }
result }
#[allow(non_snake_case)]
fn parse_PoseData(v: &Value) -> PoseDataT { let mut result = PoseDataT::default();
if let Some(value) = v.get("local").filter(|v| !v.is_null()) { result.local = value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f64).collect(); }
if let Some(value) = v.get("morph_weights").filter(|v| !v.is_null()) { result.morph_weights = value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f64).collect(); }
result }
#[allow(non_snake_case)]
fn parse_RigArtifact(v: &Value) -> RigArtifactT { let mut result = RigArtifactT::default();
if let Some(value) = v.get("data").filter(|v| !v.is_null()) { result.data = Box::new(parse_RigData(value)); }
result }
#[allow(non_snake_case)]
fn parse_RigData(v: &Value) -> RigDataT { let mut result = RigDataT::default();
if let Some(value) = v.get("joints").filter(|v| !v.is_null()) { result.joints = value.as_array().unwrap().iter().map(|v| parse_RigJoint(v)).collect(); }
if let Some(value) = v.get("inverse_bind").filter(|v| !v.is_null()) { result.inverse_bind = value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f64).collect(); }
result }
#[allow(non_snake_case)]
fn parse_RigJoint(v: &Value) -> RigJointT { let mut result = RigJointT::default();
if let Some(value) = v.get("id").filter(|v| !v.is_null()) { result.id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("parent").filter(|v| !v.is_null()) { result.parent = Some(Box::new(parse_OptionalJointIndex(value))); }
if let Some(value) = v.get("rest_local").filter(|v| !v.is_null()) { result.rest_local = Box::new(parse_Matrix4d(value)); }
result }
#[allow(non_snake_case)]
fn parse_SkinArtifact(v: &Value) -> SkinArtifactT { let mut result = SkinArtifactT::default();
if let Some(value) = v.get("data").filter(|v| !v.is_null()) { result.data = Box::new(parse_SkinData(value)); }
result }
#[allow(non_snake_case)]
fn parse_SkinData(v: &Value) -> SkinDataT { let mut result = SkinDataT::default();
if let Some(value) = v.get("vertex_offsets").filter(|v| !v.is_null()) { result.vertex_offsets = value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u32).collect(); }
if let Some(value) = v.get("joint_indices").filter(|v| !v.is_null()) { result.joint_indices = value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u32).collect(); }
if let Some(value) = v.get("weights").filter(|v| !v.is_null()) { result.weights = value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f64).collect(); }
result }
#[allow(non_snake_case)]
fn parse_SkinSpaceData(v: &Value) -> SkinSpaceDataT { let mut result = SkinSpaceDataT::default();
if let Some(value) = v.get("rig_to_world").filter(|v| !v.is_null()) { result.rig_to_world = Box::new(parse_Matrix4d(value)); }
if let Some(value) = v.get("mesh_to_world").filter(|v| !v.is_null()) { result.mesh_to_world = Box::new(parse_Matrix4d(value)); }
result }
#[allow(non_snake_case)]
fn parse_TopologyArtifact(v: &Value) -> TopologyArtifactT { let mut result = TopologyArtifactT::default();
if let Some(value) = v.get("data").filter(|v| !v.is_null()) { result.data = Box::new(parse_MeshTopology(value)); }
result }
pub(crate) fn encode_raw(name:&str,v:&Value)->Result<Vec<u8>,String>{ let mut b=flatbuffers::FlatBufferBuilder::new(); match name {
"Matrix4d"=>{let value=parse_Matrix4d(v); let root=value.pack(&mut b); b.finish(root, None);},
"MeshArtifact"=>{let value=parse_MeshArtifact(v); let root=value.pack(&mut b); b.finish(root, Some("TGM1"));},
"MeshData"=>{let value=parse_MeshData(v); let root=value.pack(&mut b); b.finish(root, None);},
"MeshDiagnostic"=>{let value=parse_MeshDiagnostic(v); let root=value.pack(&mut b); b.finish(root, None);},
"MeshProfileRecord"=>{let value=parse_MeshProfileRecord(v); let root=value.pack(&mut b); b.finish(root, None);},
"MeshTopology"=>{let value=parse_MeshTopology(v); let root=value.pack(&mut b); b.finish(root, None);},
"MeshValidationRecord"=>{let value=parse_MeshValidationRecord(v); let root=value.pack(&mut b); b.finish(root, None);},
"OptionalJointIndex"=>{let value=parse_OptionalJointIndex(v); let root=value.pack(&mut b); b.finish(root, None);},
"OptionalU64"=>{let value=parse_OptionalU64(v); let root=value.pack(&mut b); b.finish(root, None);},
"Point3d"=>{let value=parse_Point3d(v); let root=value.pack(&mut b); b.finish(root, None);},
"PoseArtifact"=>{let value=parse_PoseArtifact(v); let root=value.pack(&mut b); b.finish(root, None);},
"PoseData"=>{let value=parse_PoseData(v); let root=value.pack(&mut b); b.finish(root, None);},
"RigArtifact"=>{let value=parse_RigArtifact(v); let root=value.pack(&mut b); b.finish(root, None);},
"RigData"=>{let value=parse_RigData(v); let root=value.pack(&mut b); b.finish(root, None);},
"RigJoint"=>{let value=parse_RigJoint(v); let root=value.pack(&mut b); b.finish(root, None);},
"SkinArtifact"=>{let value=parse_SkinArtifact(v); let root=value.pack(&mut b); b.finish(root, None);},
"SkinData"=>{let value=parse_SkinData(v); let root=value.pack(&mut b); b.finish(root, None);},
"SkinSpaceData"=>{let value=parse_SkinSpaceData(v); let root=value.pack(&mut b); b.finish(root, None);},
"TopologyArtifact"=>{let value=parse_TopologyArtifact(v); let root=value.pack(&mut b); b.finish(root, None);},
 _=>return Err("Unknown root".into()) } Ok(b.finished_data().to_vec()) }
pub(crate) fn decode_raw(name:&str,b:&[u8])->Result<Value,String>{let options=flatbuffers::VerifierOptions {max_depth:64,max_tables:100000,max_apparent_size:64*1024*1024,..Default::default()}; match name {
"Matrix4d"=>serde_json::to_value(flatbuffers::root_with_opts::<Matrix4d>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"MeshArtifact"=>serde_json::to_value(flatbuffers::root_with_opts::<MeshArtifact>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"MeshData"=>serde_json::to_value(flatbuffers::root_with_opts::<MeshData>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"MeshDiagnostic"=>serde_json::to_value(flatbuffers::root_with_opts::<MeshDiagnostic>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"MeshProfileRecord"=>serde_json::to_value(flatbuffers::root_with_opts::<MeshProfileRecord>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"MeshTopology"=>serde_json::to_value(flatbuffers::root_with_opts::<MeshTopology>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"MeshValidationRecord"=>serde_json::to_value(flatbuffers::root_with_opts::<MeshValidationRecord>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"OptionalJointIndex"=>serde_json::to_value(flatbuffers::root_with_opts::<OptionalJointIndex>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"OptionalU64"=>serde_json::to_value(flatbuffers::root_with_opts::<OptionalU64>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"Point3d"=>serde_json::to_value(flatbuffers::root_with_opts::<Point3d>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"PoseArtifact"=>serde_json::to_value(flatbuffers::root_with_opts::<PoseArtifact>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"PoseData"=>serde_json::to_value(flatbuffers::root_with_opts::<PoseData>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"RigArtifact"=>serde_json::to_value(flatbuffers::root_with_opts::<RigArtifact>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"RigData"=>serde_json::to_value(flatbuffers::root_with_opts::<RigData>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"RigJoint"=>serde_json::to_value(flatbuffers::root_with_opts::<RigJoint>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"SkinArtifact"=>serde_json::to_value(flatbuffers::root_with_opts::<SkinArtifact>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"SkinData"=>serde_json::to_value(flatbuffers::root_with_opts::<SkinData>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"SkinSpaceData"=>serde_json::to_value(flatbuffers::root_with_opts::<SkinSpaceData>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"TopologyArtifact"=>serde_json::to_value(flatbuffers::root_with_opts::<TopologyArtifact>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
 _=>Err("Unknown root".into()) }}
