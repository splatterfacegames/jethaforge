//! Trusted transport policy. Callers may lower limits but cannot raise ceilings.

use crate::WorkerError;

pub(crate) const MIN_FRAME_BYTES: u32 = 8;
pub(crate) const MAX_FRAME_BYTES: u32 = 1_048_576;
pub(crate) const MAX_REQUESTS: usize = 16_384;
pub(crate) const STDERR_TAIL_BYTES: usize = 1_048_576;
pub(crate) const STDERR_DIAGNOSTIC_BYTES: usize = 4_194_304;
pub(crate) const MAX_WALL_TIME_MS: u64 = 900_000;
pub(crate) const MAX_INBOUND_FRAMES_PER_SECOND: usize = 64;
pub(crate) const MAX_INBOUND_BYTES_PER_SECOND: usize = 4_194_304;

/// Maximum negotiated sizes and monotonic-clock deadlines for one session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerLimits {
    pub frame_bytes: u32,
    pub chunk_bytes: u32,
    pub queue_frames: u32,
    pub hello_timeout_ms: u64,
    pub heartbeat_interval_ms: u64,
    pub heartbeat_timeout_ms: u64,
    pub cancel_grace_ms: u64,
    pub write_timeout_ms: u64,
    pub drain_timeout_ms: u64,
}

impl Default for WorkerLimits {
    fn default() -> Self {
        Self {
            frame_bytes: MAX_FRAME_BYTES,
            chunk_bytes: 4_194_304,
            queue_frames: 8,
            hello_timeout_ms: 10_000,
            heartbeat_interval_ms: 2_000,
            heartbeat_timeout_ms: 10_000,
            cancel_grace_ms: 2_000,
            write_timeout_ms: 1_000,
            drain_timeout_ms: 2_000,
        }
    }
}

impl WorkerLimits {
    /// Reject invalid windows and policy increases before creating a session.
    pub fn validate(&self) -> crate::Result<()> {
        let fields = [
            ("frame_bytes", u64::from(self.frame_bytes), 8, 1_048_576),
            ("chunk_bytes", u64::from(self.chunk_bytes), 1, 4_194_304),
            ("queue_frames", u64::from(self.queue_frames), 1, 8),
            ("hello_timeout_ms", self.hello_timeout_ms, 1, 10_000),
            (
                "heartbeat_interval_ms",
                self.heartbeat_interval_ms,
                1,
                2_000,
            ),
            ("heartbeat_timeout_ms", self.heartbeat_timeout_ms, 1, 10_000),
            ("cancel_grace_ms", self.cancel_grace_ms, 1, 2_000),
            ("write_timeout_ms", self.write_timeout_ms, 1, 1_000),
            ("drain_timeout_ms", self.drain_timeout_ms, 1, 2_000),
        ];
        for (name, value, minimum, maximum) in fields {
            if !(minimum..=maximum).contains(&value) {
                return Err(WorkerError::new(
                    "WORKER_LIMITS_INVALID",
                    format!("{name} must be in {minimum}..={maximum}"),
                ));
            }
        }
        if self.heartbeat_interval_ms >= self.heartbeat_timeout_ms {
            return Err(WorkerError::new(
                "WORKER_LIMITS_INVALID",
                "heartbeat interval must be shorter than its timeout",
            ));
        }
        Ok(())
    }
}
