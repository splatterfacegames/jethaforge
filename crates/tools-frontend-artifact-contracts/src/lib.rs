//! Generated artifact payload-reference contracts. References carry descriptor
//! metadata only; payload bytes live behind the referenced Store artifact.
#[path = "generated/payload-reference_generated.rs"]
#[allow(unused_imports, clippy::all)]
pub mod payload_reference_generated;
#[path = "generated/field_ids.rs"]
#[allow(dead_code)]
pub mod field_ids;
#[path = "generated/projection_generated.rs"]
#[allow(clippy::all)]
mod projection_generated;
pub use payload_reference_generated::tools_frontend::artifacts::v1::*;
/// Standalone artifact-reference codec over the raw verifier.
pub fn artifact_codec() -> tools_frontend_contracts::Codec<'static> {
    static METADATA: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    tools_frontend_contracts::Codec {
        metadata: METADATA.get_or_init(|| {
            serde_json::from_str(include_str!("../../../schemas/artifacts/generated/projection.json"))
                .expect("generated artifact descriptor")
        }),
        encode_raw: projection_generated::encode_raw,
        decode_raw: projection_generated::decode_raw,
    }
}
