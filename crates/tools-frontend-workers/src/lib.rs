//! Bounded, uncontained worker transport. Native containment and durable result
//! authority belong to the host; a candidate frame or direct exit proves neither.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerError {
    pub code: &'static str,
    pub detail: String,
}

impl WorkerError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for WorkerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for WorkerError {}

pub type Result<T> = std::result::Result<T, WorkerError>;

pub mod framing;
pub mod limits;
pub use framing::{read_frame, write_frame};
pub use limits::WorkerLimits;
pub mod session;
pub use session::{
    AttachError, DirectChildExit, IoStatus, PayloadBindingKey, PreparedWorker, SessionIdentity,
    StderrSnapshot, TerminalKind, WorkerObservation, WorkerRegistration, WorkerSession,
};
pub mod supervise;
pub use supervise::{SupervisedProcess, TreeState, WorkerCommand, WorkerSupervisor};
