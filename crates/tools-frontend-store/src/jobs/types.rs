use crate::{Binding, Submission};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationIdentity {
    pub namespace: String,
    pub actor: String,
    pub resource: String,
    pub operation_id: String,
    pub binding: Binding,
    pub semantic_identity: Vec<u8>,
    pub expected_revision: Option<String>,
}
impl From<&Submission> for OperationIdentity {
    fn from(s: &Submission) -> Self {
        Self {
            namespace: s.namespace.clone(),
            actor: s.actor.clone(),
            resource: s.resource.clone(),
            operation_id: s.operation_id.clone(),
            binding: s.binding.clone(),
            semantic_identity: s.semantic_identity.clone(),
            expected_revision: s.expected_revision.clone(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevisionPin {
    pub namespace: String,
    pub resource: String,
    pub revision: String,
    pub snapshot_sha256: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlobRef {
    pub sha256: String,
    pub byte_count: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactKey {
    pub namespace: String,
    pub artifact_id: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactInput {
    pub key: ArtifactKey,
    pub blob: BlobRef,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutorBinding {
    pub executor_id: String,
    pub executor_version: String,
    pub bundle_sha256: String,
    pub catalog_revision: String,
    pub kind: String,
    pub input_descriptor: String,
    pub result_descriptor: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobBudget {
    pub wall_time_ms: u64,
    pub process_memory_bytes: u64,
    pub scratch_bytes: u64,
    pub output_bytes: u64,
    pub output_count: u32,
    pub max_processes: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewJob {
    pub job_id: String,
    pub attempt_id: String,
    pub inputs: Vec<RevisionPin>,
    pub artifacts: Vec<ArtifactInput>,
    pub executor: ExecutorBinding,
    pub parameters: Vec<u8>,
    pub semantic_fingerprint: Vec<u8>,
    pub budget: JobBudget,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedSourceCommit {
    pub snapshot: Vec<u8>,
    pub result: Vec<u8>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobSubmission {
    pub operation: OperationIdentity,
    pub job: NewJob,
    pub source_commit: Option<PreparedSourceCommit>,
    pub accepted_result: Vec<u8>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttemptFence {
    pub namespace: String,
    pub job_id: String,
    pub attempt_id: String,
    pub generation: u64,
    pub controller_epoch: u64,
    pub launch_id: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobControl {
    Cancel {
        attempt_id: String,
        generation: u64,
    },
    Retry {
        prior_attempt_id: String,
        generation: u64,
        new_attempt_id: String,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlSubmission {
    pub operation: OperationIdentity,
    pub job_id: String,
    pub control: JobControl,
    pub accepted_result: Vec<u8>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlDisposition {
    Requested,
    AlreadyTerminal,
    CancellationTooLate,
    Rejected,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupState {
    Unknown,
    Confirmed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttemptOutcome {
    Succeeded,
    Failed,
    Cancelled,
    TimedOut,
    Refused,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobObservation {
    Queued,
    Starting,
    Running,
    Cancelling,
    Unreachable,
    Terminal,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeEvent {
    pub cursor: u64,
    pub namespace: String,
    pub job_id: String,
    pub job_revision: String,
    pub job_sequence: u64,
    pub attempt_id: String,
    pub kind: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobView {
    pub namespace: String,
    pub job_id: String,
    pub revision: String,
    pub sequence: u64,
    pub generation: u64,
    pub current_attempt_id: String,
    pub cancel_requested: bool,
    pub observation: JobObservation,
    pub outcome: Option<AttemptOutcome>,
    pub cleanup: CleanupState,
    pub intent: NewJob,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttemptView {
    pub fence: AttemptFence,
    pub observation: JobObservation,
    pub outcome: Option<AttemptOutcome>,
    pub cleanup: CleanupState,
    pub predecessor_attempt_id: Option<String>,
    pub process_identity: Option<Vec<u8>>,
    pub candidate: Option<Vec<u8>>,
    pub candidate_sequence: Option<u64>,
    pub result: Option<Vec<u8>>,
    pub evidence: Option<TerminationEvidence>,
    pub diagnostic: Option<Vec<u8>>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchClaim {
    pub attempt: AttemptView,
    pub intent: NewJob,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminationEvidence {
    pub process_identity: Vec<u8>,
    pub exit_code: Option<i32>,
    pub process_tree_empty: bool,
    pub reason: String,
    pub observed_at_ms: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finalization {
    pub outcome: AttemptOutcome,
    pub result: Vec<u8>,
    pub evidence: TerminationEvidence,
    pub diagnostic: Option<Vec<u8>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinishDisposition {
    Applied,
    ExactReplay,
    StaleAttempt,
    AlreadyTerminal,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostEpoch {
    pub namespace: String,
    pub value: u64,
    pub owner_id: String,
}
