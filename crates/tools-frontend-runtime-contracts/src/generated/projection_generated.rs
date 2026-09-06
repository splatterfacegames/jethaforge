// Generated from BFBS; do not edit.
use crate::*;
use serde_json::Value;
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
fn parse_AttemptFence(v: &Value) -> AttemptFenceT { let mut result = AttemptFenceT::default();
if let Some(value) = v.get("namespace").filter(|v| !v.is_null()) { result.namespace = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("job_id").filter(|v| !v.is_null()) { result.job_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("attempt_id").filter(|v| !v.is_null()) { result.attempt_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("generation").filter(|v| !v.is_null()) { result.generation = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("controller_epoch").filter(|v| !v.is_null()) { result.controller_epoch = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("launch_id").filter(|v| !v.is_null()) { result.launch_id = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_AttemptView(v: &Value) -> AttemptViewT { let mut result = AttemptViewT::default();
if let Some(value) = v.get("fence").filter(|v| !v.is_null()) { result.fence = Box::new(parse_AttemptFence(value)); }
if let Some(value) = v.get("observation").filter(|v| !v.is_null()) { result.observation = JobObservation(value.as_u64().unwrap() as u8); }
if let Some(value) = v.get("outcome").filter(|v| !v.is_null()) { result.outcome = Some(JobOutcome(value.as_u64().unwrap() as u8)); }
if let Some(value) = v.get("cleanup").filter(|v| !v.is_null()) { result.cleanup = JobCleanup(value.as_u64().unwrap() as u8); }
if let Some(value) = v.get("predecessor_attempt_id").filter(|v| !v.is_null()) { result.predecessor_attempt_id = Some(value.as_str().unwrap().to_owned()); }
if let Some(value) = v.get("result").filter(|v| !v.is_null()) { result.result = Some(Box::new(parse_BoundPayload(value))); }
if let Some(value) = v.get("diagnostic").filter(|v| !v.is_null()) { result.diagnostic = Some(Box::new(parse_BoundPayload(value))); }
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
fn parse_BundleFile(v: &Value) -> BundleFileT { let mut result = BundleFileT::default();
if let Some(value) = v.get("path").filter(|v| !v.is_null()) { result.path = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("sha256").filter(|v| !v.is_null()) { result.sha256 = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("byte_count").filter(|v| !v.is_null()) { result.byte_count = value.as_u64().unwrap() as u64; }
result }
#[allow(non_snake_case)]
fn parse_BundleManifest(v: &Value) -> BundleManifestT { let mut result = BundleManifestT::default();
if let Some(value) = v.get("schema").filter(|v| !v.is_null()) { result.schema = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("platform").filter(|v| !v.is_null()) { result.platform = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("python_version").filter(|v| !v.is_null()) { result.python_version = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("files").filter(|v| !v.is_null()) { result.files = value.as_array().unwrap().iter().map(|v| parse_BundleFile(v)).collect(); }
if let Some(value) = v.get("dependencies").filter(|v| !v.is_null()) { result.dependencies = value.as_array().unwrap().iter().map(|v| parse_WorkerDependency(v)).collect(); }
result }
#[allow(non_snake_case)]
fn parse_CancelJob(v: &Value) -> CancelJobT { let mut result = CancelJobT::default();
if let Some(value) = v.get("job_id").filter(|v| !v.is_null()) { result.job_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("attempt_id").filter(|v| !v.is_null()) { result.attempt_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("generation").filter(|v| !v.is_null()) { result.generation = value.as_u64().unwrap() as u64; }
result }
#[allow(non_snake_case)]
fn parse_ExecutorBinding(v: &Value) -> ExecutorBindingT { let mut result = ExecutorBindingT::default();
if let Some(value) = v.get("executor_id").filter(|v| !v.is_null()) { result.executor_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("executor_version").filter(|v| !v.is_null()) { result.executor_version = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("bundle_sha256").filter(|v| !v.is_null()) { result.bundle_sha256 = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("catalog_revision").filter(|v| !v.is_null()) { result.catalog_revision = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("kind").filter(|v| !v.is_null()) { result.kind = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("input_descriptor").filter(|v| !v.is_null()) { result.input_descriptor = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("result_descriptor").filter(|v| !v.is_null()) { result.result_descriptor = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_JobBudget(v: &Value) -> JobBudgetT { let mut result = JobBudgetT::default();
if let Some(value) = v.get("wall_time_ms").filter(|v| !v.is_null()) { result.wall_time_ms = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("process_memory_bytes").filter(|v| !v.is_null()) { result.process_memory_bytes = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("scratch_bytes").filter(|v| !v.is_null()) { result.scratch_bytes = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("output_bytes").filter(|v| !v.is_null()) { result.output_bytes = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("output_count").filter(|v| !v.is_null()) { result.output_count = value.as_u64().unwrap() as u32; }
if let Some(value) = v.get("max_processes").filter(|v| !v.is_null()) { result.max_processes = value.as_u64().unwrap() as u32; }
result }
#[allow(non_snake_case)]
fn parse_JobProgress(v: &Value) -> JobProgressT { let mut result = JobProgressT::default();
if let Some(value) = v.get("stage_id").filter(|v| !v.is_null()) { result.stage_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("completed").filter(|v| !v.is_null()) { result.completed = Some(value.as_u64().unwrap() as u64); }
if let Some(value) = v.get("total").filter(|v| !v.is_null()) { result.total = Some(value.as_u64().unwrap() as u64); }
if let Some(value) = v.get("fraction").filter(|v| !v.is_null()) { result.fraction = Some(value.as_f64().unwrap() as f64); }
if let Some(value) = v.get("message").filter(|v| !v.is_null()) { result.message = Some(value.as_str().unwrap().to_owned()); }
result }
#[allow(non_snake_case)]
fn parse_JobView(v: &Value) -> JobViewT { let mut result = JobViewT::default();
if let Some(value) = v.get("namespace").filter(|v| !v.is_null()) { result.namespace = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("job_id").filter(|v| !v.is_null()) { result.job_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("revision").filter(|v| !v.is_null()) { result.revision = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("sequence").filter(|v| !v.is_null()) { result.sequence = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("current_attempt_id").filter(|v| !v.is_null()) { result.current_attempt_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("generation").filter(|v| !v.is_null()) { result.generation = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("desired").filter(|v| !v.is_null()) { result.desired = JobDesired(value.as_u64().unwrap() as u8); }
if let Some(value) = v.get("observation").filter(|v| !v.is_null()) { result.observation = JobObservation(value.as_u64().unwrap() as u8); }
if let Some(value) = v.get("outcome").filter(|v| !v.is_null()) { result.outcome = Some(JobOutcome(value.as_u64().unwrap() as u8)); }
if let Some(value) = v.get("cleanup").filter(|v| !v.is_null()) { result.cleanup = JobCleanup(value.as_u64().unwrap() as u8); }
if let Some(value) = v.get("sources").filter(|v| !v.is_null()) { result.sources = Some(value.as_array().unwrap().iter().map(|v| parse_RevisionPin(v)).collect()); }
if let Some(value) = v.get("artifacts").filter(|v| !v.is_null()) { result.artifacts = Some(value.as_array().unwrap().iter().map(|v| parse_ArtifactInput(v)).collect()); }
if let Some(value) = v.get("executor").filter(|v| !v.is_null()) { result.executor = Some(Box::new(parse_ExecutorBinding(value))); }
if let Some(value) = v.get("budget").filter(|v| !v.is_null()) { result.budget = Some(Box::new(parse_JobBudget(value))); }
if let Some(value) = v.get("progress").filter(|v| !v.is_null()) { result.progress = Some(Box::new(parse_JobProgress(value))); }
if let Some(value) = v.get("result").filter(|v| !v.is_null()) { result.result = Some(Box::new(parse_BoundPayload(value))); }
result }
#[allow(non_snake_case)]
fn parse_RetryJob(v: &Value) -> RetryJobT { let mut result = RetryJobT::default();
if let Some(value) = v.get("job_id").filter(|v| !v.is_null()) { result.job_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("prior_attempt_id").filter(|v| !v.is_null()) { result.prior_attempt_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("generation").filter(|v| !v.is_null()) { result.generation = value.as_u64().unwrap() as u64; }
result }
#[allow(non_snake_case)]
fn parse_RevisionPin(v: &Value) -> RevisionPinT { let mut result = RevisionPinT::default();
if let Some(value) = v.get("namespace").filter(|v| !v.is_null()) { result.namespace = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("resource").filter(|v| !v.is_null()) { result.resource = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("revision").filter(|v| !v.is_null()) { result.revision = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("snapshot_sha256").filter(|v| !v.is_null()) { result.snapshot_sha256 = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_RuntimeEvent(v: &Value) -> RuntimeEventT { let mut result = RuntimeEventT::default();
if let Some(value) = v.get("stream").filter(|v| !v.is_null()) { result.stream = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("cursor").filter(|v| !v.is_null()) { result.cursor = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("namespace").filter(|v| !v.is_null()) { result.namespace = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("job_id").filter(|v| !v.is_null()) { result.job_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("job_revision").filter(|v| !v.is_null()) { result.job_revision = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("job_sequence").filter(|v| !v.is_null()) { result.job_sequence = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("attempt_id").filter(|v| !v.is_null()) { result.attempt_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("kind").filter(|v| !v.is_null()) { result.kind = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("details").filter(|v| !v.is_null()) { result.details = Some(Box::new(parse_BoundPayload(value))); }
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
#[allow(non_snake_case)]
fn parse_WorkerCancel(v: &Value) -> WorkerCancelT { let mut result = WorkerCancelT::default();
if let Some(value) = v.get("fence").filter(|v| !v.is_null()) { result.fence = Box::new(parse_AttemptFence(value)); }
if let Some(value) = v.get("control_operation_id").filter(|v| !v.is_null()) { result.control_operation_id = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_WorkerCancelled(v: &Value) -> WorkerCancelledT { let mut result = WorkerCancelledT::default();
if let Some(value) = v.get("fence").filter(|v| !v.is_null()) { result.fence = Box::new(parse_AttemptFence(value)); }
if let Some(value) = v.get("code").filter(|v| !v.is_null()) { result.code = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("detail").filter(|v| !v.is_null()) { result.detail = Some(value.as_str().unwrap().to_owned()); }
if let Some(value) = v.get("outputs").filter(|v| !v.is_null()) { result.outputs = Some(value.as_array().unwrap().iter().map(|v| parse_WorkerOutputToken(v)).collect()); }
result }
#[allow(non_snake_case)]
fn parse_WorkerCompleted(v: &Value) -> WorkerCompletedT { let mut result = WorkerCompletedT::default();
if let Some(value) = v.get("fence").filter(|v| !v.is_null()) { result.fence = Box::new(parse_AttemptFence(value)); }
if let Some(value) = v.get("result").filter(|v| !v.is_null()) { result.result = Box::new(parse_BoundPayload(value)); }
if let Some(value) = v.get("outputs").filter(|v| !v.is_null()) { result.outputs = value.as_array().unwrap().iter().map(|v| parse_WorkerOutputToken(v)).collect(); }
if let Some(value) = v.get("dependencies").filter(|v| !v.is_null()) { result.dependencies = value.as_array().unwrap().iter().map(|v| parse_WorkerDependency(v)).collect(); }
if let Some(value) = v.get("diagnostic").filter(|v| !v.is_null()) { result.diagnostic = Some(Box::new(parse_BoundPayload(value))); }
result }
#[allow(non_snake_case)]
fn parse_WorkerDependency(v: &Value) -> WorkerDependencyT { let mut result = WorkerDependencyT::default();
if let Some(value) = v.get("name").filter(|v| !v.is_null()) { result.name = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("version").filter(|v| !v.is_null()) { result.version = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("sha256").filter(|v| !v.is_null()) { result.sha256 = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_WorkerFailed(v: &Value) -> WorkerFailedT { let mut result = WorkerFailedT::default();
if let Some(value) = v.get("fence").filter(|v| !v.is_null()) { result.fence = Box::new(parse_AttemptFence(value)); }
if let Some(value) = v.get("code").filter(|v| !v.is_null()) { result.code = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("detail").filter(|v| !v.is_null()) { result.detail = Some(value.as_str().unwrap().to_owned()); }
if let Some(value) = v.get("outputs").filter(|v| !v.is_null()) { result.outputs = Some(value.as_array().unwrap().iter().map(|v| parse_WorkerOutputToken(v)).collect()); }
result }
#[allow(non_snake_case)]
fn parse_WorkerFrame(v: &Value) -> WorkerFrameT { let mut result = WorkerFrameT::default();
if let Some(value) = v.get("protocol_version").filter(|v| !v.is_null()) { result.protocol_version = value.as_u64().unwrap() as u32; }
if let Some(value) = v.get("session_id").filter(|v| !v.is_null()) { result.session_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("sequence").filter(|v| !v.is_null()) { result.sequence = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("kind").filter(|v| !v.is_null()) { result.kind = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("payload_catalog_revision").filter(|v| !v.is_null()) { result.payload_catalog_revision = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("payload_descriptor").filter(|v| !v.is_null()) { result.payload_descriptor = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("payload").filter(|v| !v.is_null()) { result.payload = value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u8).collect(); }
if let Some(value) = v.get("request_id").filter(|v| !v.is_null()) { result.request_id = Some(value.as_str().unwrap().to_owned()); }
if let Some(value) = v.get("reply_to").filter(|v| !v.is_null()) { result.reply_to = Some(value.as_str().unwrap().to_owned()); }
result }
#[allow(non_snake_case)]
fn parse_WorkerHello(v: &Value) -> WorkerHelloT { let mut result = WorkerHelloT::default();
if let Some(value) = v.get("versions").filter(|v| !v.is_null()) { result.versions = value.as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u32).collect(); }
if let Some(value) = v.get("host_nonce").filter(|v| !v.is_null()) { result.host_nonce = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("executor").filter(|v| !v.is_null()) { result.executor = Box::new(parse_ExecutorBinding(value)); }
if let Some(value) = v.get("limits").filter(|v| !v.is_null()) { result.limits = Box::new(parse_WorkerNegotiatedLimits(value)); }
if let Some(value) = v.get("capabilities").filter(|v| !v.is_null()) { result.capabilities = value.as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_owned()).collect(); }
result }
#[allow(non_snake_case)]
fn parse_WorkerInputToken(v: &Value) -> WorkerInputTokenT { let mut result = WorkerInputTokenT::default();
if let Some(value) = v.get("artifact_id").filter(|v| !v.is_null()) { result.artifact_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("token").filter(|v| !v.is_null()) { result.token = value.as_str().unwrap().to_owned(); }
result }
#[allow(non_snake_case)]
fn parse_WorkerNegotiatedLimits(v: &Value) -> WorkerNegotiatedLimitsT { let mut result = WorkerNegotiatedLimitsT::default();
if let Some(value) = v.get("frame_bytes").filter(|v| !v.is_null()) { result.frame_bytes = value.as_u64().unwrap() as u32; }
if let Some(value) = v.get("chunk_bytes").filter(|v| !v.is_null()) { result.chunk_bytes = value.as_u64().unwrap() as u32; }
if let Some(value) = v.get("queue_frames").filter(|v| !v.is_null()) { result.queue_frames = value.as_u64().unwrap() as u32; }
if let Some(value) = v.get("heartbeat_interval_ms").filter(|v| !v.is_null()) { result.heartbeat_interval_ms = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("heartbeat_timeout_ms").filter(|v| !v.is_null()) { result.heartbeat_timeout_ms = value.as_u64().unwrap() as u64; }
result }
#[allow(non_snake_case)]
fn parse_WorkerOutputToken(v: &Value) -> WorkerOutputTokenT { let mut result = WorkerOutputTokenT::default();
if let Some(value) = v.get("token").filter(|v| !v.is_null()) { result.token = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("kind").filter(|v| !v.is_null()) { result.kind = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("media_type").filter(|v| !v.is_null()) { result.media_type = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("claimed_sha256").filter(|v| !v.is_null()) { result.claimed_sha256 = Some(value.as_str().unwrap().to_owned()); }
if let Some(value) = v.get("claimed_bytes").filter(|v| !v.is_null()) { result.claimed_bytes = Some(value.as_u64().unwrap() as u64); }
if let Some(value) = v.get("partial").filter(|v| !v.is_null()) { result.partial = value.as_bool().unwrap() as bool; }
result }
#[allow(non_snake_case)]
fn parse_WorkerPing(v: &Value) -> WorkerPingT { let mut result = WorkerPingT::default();
if let Some(value) = v.get("nonce").filter(|v| !v.is_null()) { result.nonce = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("fence").filter(|v| !v.is_null()) { result.fence = Some(Box::new(parse_AttemptFence(value))); }
result }
#[allow(non_snake_case)]
fn parse_WorkerPong(v: &Value) -> WorkerPongT { let mut result = WorkerPongT::default();
if let Some(value) = v.get("nonce").filter(|v| !v.is_null()) { result.nonce = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("fence").filter(|v| !v.is_null()) { result.fence = Some(Box::new(parse_AttemptFence(value))); }
result }
#[allow(non_snake_case)]
fn parse_WorkerProgress(v: &Value) -> WorkerProgressT { let mut result = WorkerProgressT::default();
if let Some(value) = v.get("fence").filter(|v| !v.is_null()) { result.fence = Box::new(parse_AttemptFence(value)); }
if let Some(value) = v.get("stage_id").filter(|v| !v.is_null()) { result.stage_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("completed").filter(|v| !v.is_null()) { result.completed = Some(value.as_u64().unwrap() as u64); }
if let Some(value) = v.get("total").filter(|v| !v.is_null()) { result.total = Some(value.as_u64().unwrap() as u64); }
if let Some(value) = v.get("fraction").filter(|v| !v.is_null()) { result.fraction = Some(value.as_f64().unwrap() as f64); }
if let Some(value) = v.get("message").filter(|v| !v.is_null()) { result.message = Some(value.as_str().unwrap().to_owned()); }
result }
#[allow(non_snake_case)]
fn parse_WorkerReady(v: &Value) -> WorkerReadyT { let mut result = WorkerReadyT::default();
if let Some(value) = v.get("selected_version").filter(|v| !v.is_null()) { result.selected_version = value.as_u64().unwrap() as u32; }
if let Some(value) = v.get("host_nonce").filter(|v| !v.is_null()) { result.host_nonce = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("executor").filter(|v| !v.is_null()) { result.executor = Box::new(parse_ExecutorBinding(value)); }
if let Some(value) = v.get("limits").filter(|v| !v.is_null()) { result.limits = Box::new(parse_WorkerNegotiatedLimits(value)); }
if let Some(value) = v.get("capabilities").filter(|v| !v.is_null()) { result.capabilities = value.as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_owned()).collect(); }
result }
#[allow(non_snake_case)]
fn parse_WorkerStart(v: &Value) -> WorkerStartT { let mut result = WorkerStartT::default();
if let Some(value) = v.get("request_id").filter(|v| !v.is_null()) { result.request_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("namespace").filter(|v| !v.is_null()) { result.namespace = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("job_id").filter(|v| !v.is_null()) { result.job_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("attempt_id").filter(|v| !v.is_null()) { result.attempt_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("generation").filter(|v| !v.is_null()) { result.generation = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("controller_epoch").filter(|v| !v.is_null()) { result.controller_epoch = value.as_u64().unwrap() as u64; }
if let Some(value) = v.get("launch_id").filter(|v| !v.is_null()) { result.launch_id = value.as_str().unwrap().to_owned(); }
if let Some(value) = v.get("executor").filter(|v| !v.is_null()) { result.executor = Box::new(parse_ExecutorBinding(value)); }
if let Some(value) = v.get("sources").filter(|v| !v.is_null()) { result.sources = value.as_array().unwrap().iter().map(|v| parse_RevisionPin(v)).collect(); }
if let Some(value) = v.get("artifacts").filter(|v| !v.is_null()) { result.artifacts = value.as_array().unwrap().iter().map(|v| parse_ArtifactInput(v)).collect(); }
if let Some(value) = v.get("input_tokens").filter(|v| !v.is_null()) { result.input_tokens = value.as_array().unwrap().iter().map(|v| parse_WorkerInputToken(v)).collect(); }
if let Some(value) = v.get("parameters").filter(|v| !v.is_null()) { result.parameters = Box::new(parse_BoundPayload(value)); }
if let Some(value) = v.get("budget").filter(|v| !v.is_null()) { result.budget = Box::new(parse_JobBudget(value)); }
result }
pub(crate) fn encode_raw(name:&str,v:&Value)->Result<Vec<u8>,String>{ let mut b=flatbuffers::FlatBufferBuilder::new(); match name {
"ArtifactDescriptor"=>{let value=parse_ArtifactDescriptor(v); let root=value.pack(&mut b); b.finish(root, Some("TFA1"));},
"ArtifactInput"=>{let value=parse_ArtifactInput(v); let root=value.pack(&mut b); b.finish(root, None);},
"ArtifactKey"=>{let value=parse_ArtifactKey(v); let root=value.pack(&mut b); b.finish(root, None);},
"ArtifactRead"=>{let value=parse_ArtifactRead(v); let root=value.pack(&mut b); b.finish(root, None);},
"AttemptFence"=>{let value=parse_AttemptFence(v); let root=value.pack(&mut b); b.finish(root, None);},
"AttemptView"=>{let value=parse_AttemptView(v); let root=value.pack(&mut b); b.finish(root, None);},
"BeginUpload"=>{let value=parse_BeginUpload(v); let root=value.pack(&mut b); b.finish(root, None);},
"BlobRef"=>{let value=parse_BlobRef(v); let root=value.pack(&mut b); b.finish(root, None);},
"BoundPayload"=>{let value=parse_BoundPayload(v); let root=value.pack(&mut b); b.finish(root, None);},
"BundleFile"=>{let value=parse_BundleFile(v); let root=value.pack(&mut b); b.finish(root, None);},
"BundleManifest"=>{let value=parse_BundleManifest(v); let root=value.pack(&mut b); b.finish(root, None);},
"CancelJob"=>{let value=parse_CancelJob(v); let root=value.pack(&mut b); b.finish(root, None);},
"ExecutorBinding"=>{let value=parse_ExecutorBinding(v); let root=value.pack(&mut b); b.finish(root, None);},
"JobBudget"=>{let value=parse_JobBudget(v); let root=value.pack(&mut b); b.finish(root, None);},
"JobProgress"=>{let value=parse_JobProgress(v); let root=value.pack(&mut b); b.finish(root, None);},
"JobView"=>{let value=parse_JobView(v); let root=value.pack(&mut b); b.finish(root, Some("TFJ1"));},
"RetryJob"=>{let value=parse_RetryJob(v); let root=value.pack(&mut b); b.finish(root, None);},
"RevisionPin"=>{let value=parse_RevisionPin(v); let root=value.pack(&mut b); b.finish(root, None);},
"RuntimeEvent"=>{let value=parse_RuntimeEvent(v); let root=value.pack(&mut b); b.finish(root, None);},
"SealUpload"=>{let value=parse_SealUpload(v); let root=value.pack(&mut b); b.finish(root, None);},
"UploadView"=>{let value=parse_UploadView(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerCancel"=>{let value=parse_WorkerCancel(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerCancelled"=>{let value=parse_WorkerCancelled(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerCompleted"=>{let value=parse_WorkerCompleted(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerDependency"=>{let value=parse_WorkerDependency(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerFailed"=>{let value=parse_WorkerFailed(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerFrame"=>{let value=parse_WorkerFrame(v); let root=value.pack(&mut b); b.finish(root, Some("TFW1"));},
"WorkerHello"=>{let value=parse_WorkerHello(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerInputToken"=>{let value=parse_WorkerInputToken(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerNegotiatedLimits"=>{let value=parse_WorkerNegotiatedLimits(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerOutputToken"=>{let value=parse_WorkerOutputToken(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerPing"=>{let value=parse_WorkerPing(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerPong"=>{let value=parse_WorkerPong(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerProgress"=>{let value=parse_WorkerProgress(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerReady"=>{let value=parse_WorkerReady(v); let root=value.pack(&mut b); b.finish(root, None);},
"WorkerStart"=>{let value=parse_WorkerStart(v); let root=value.pack(&mut b); b.finish(root, None);},
 _=>return Err("Unknown root".into()) } Ok(b.finished_data().to_vec()) }
pub(crate) fn decode_raw(name:&str,b:&[u8])->Result<Value,String>{let options=flatbuffers::VerifierOptions {max_depth:32,max_tables:100000,max_apparent_size:64*1024*1024,..Default::default()}; match name {
"ArtifactDescriptor"=>serde_json::to_value(flatbuffers::root_with_opts::<ArtifactDescriptor>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"ArtifactInput"=>serde_json::to_value(flatbuffers::root_with_opts::<ArtifactInput>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"ArtifactKey"=>serde_json::to_value(flatbuffers::root_with_opts::<ArtifactKey>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"ArtifactRead"=>serde_json::to_value(flatbuffers::root_with_opts::<ArtifactRead>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"AttemptFence"=>serde_json::to_value(flatbuffers::root_with_opts::<AttemptFence>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"AttemptView"=>serde_json::to_value(flatbuffers::root_with_opts::<AttemptView>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"BeginUpload"=>serde_json::to_value(flatbuffers::root_with_opts::<BeginUpload>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"BlobRef"=>serde_json::to_value(flatbuffers::root_with_opts::<BlobRef>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"BoundPayload"=>serde_json::to_value(flatbuffers::root_with_opts::<BoundPayload>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"BundleFile"=>serde_json::to_value(flatbuffers::root_with_opts::<BundleFile>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"BundleManifest"=>serde_json::to_value(flatbuffers::root_with_opts::<BundleManifest>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"CancelJob"=>serde_json::to_value(flatbuffers::root_with_opts::<CancelJob>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"ExecutorBinding"=>serde_json::to_value(flatbuffers::root_with_opts::<ExecutorBinding>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"JobBudget"=>serde_json::to_value(flatbuffers::root_with_opts::<JobBudget>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"JobProgress"=>serde_json::to_value(flatbuffers::root_with_opts::<JobProgress>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"JobView"=>serde_json::to_value(flatbuffers::root_with_opts::<JobView>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"RetryJob"=>serde_json::to_value(flatbuffers::root_with_opts::<RetryJob>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"RevisionPin"=>serde_json::to_value(flatbuffers::root_with_opts::<RevisionPin>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"RuntimeEvent"=>serde_json::to_value(flatbuffers::root_with_opts::<RuntimeEvent>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"SealUpload"=>serde_json::to_value(flatbuffers::root_with_opts::<SealUpload>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"UploadView"=>serde_json::to_value(flatbuffers::root_with_opts::<UploadView>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerCancel"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerCancel>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerCancelled"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerCancelled>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerCompleted"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerCompleted>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerDependency"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerDependency>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerFailed"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerFailed>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerFrame"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerFrame>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerHello"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerHello>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerInputToken"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerInputToken>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerNegotiatedLimits"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerNegotiatedLimits>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerOutputToken"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerOutputToken>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerPing"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerPing>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerPong"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerPong>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerProgress"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerProgress>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerReady"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerReady>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
"WorkerStart"=>serde_json::to_value(flatbuffers::root_with_opts::<WorkerStart>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),
 _=>Err("Unknown root".into()) }}
