//! Generated runtime contracts and bounded semantic validation. Scheduling stays in the host.
#[path = "generated/artifacts_generated.rs"]
#[allow(unused_imports, clippy::all)]
pub mod artifacts_generated;
#[path = "generated/jobs_generated.rs"]
#[allow(unused_imports, clippy::all)]
pub mod jobs_generated;
#[path = "generated/worker_generated.rs"]
#[allow(unused_imports, clippy::all)]
pub mod worker_generated;
pub use artifacts_generated::tools_frontend::runtime::v1::*;
pub use jobs_generated::tools_frontend::runtime::v1::*;
pub use worker_generated::tools_frontend::runtime::v1::*;
#[path = "generated/projection_generated.rs"]
#[allow(clippy::all)]
mod projection_generated;
mod validation;
pub use validation::{MAX_FRAME_BYTES, RuntimeCodec};
pub fn runtime_codec() -> RuntimeCodec {
    RuntimeCodec::new()
}
