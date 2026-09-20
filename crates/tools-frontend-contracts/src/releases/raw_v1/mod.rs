//! Frozen raw-codec/v1: the captured artifact-reader policy.
//! Self-contained strict descriptor traversal, presence probe, budget
//! accounting and complete-tuple payload dispatch. Public entrypoints accept
//! the stable public limit/budget types and convert them into the captured
//! internal forms below; nothing here imports the mutable current codec.
mod payload;
mod verifier;
pub use payload::{PayloadBinding, RawPayloadDispatch, RegisteredRawCodec, VerifyRootFn};
pub use verifier::{table_field_present, verify_root, verify_root_with_budget};
