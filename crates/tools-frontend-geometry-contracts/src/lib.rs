//! Generated geometry contracts plus shared engine<->wire conversion adapters.
//! Float64 positions, u64 identities and CSR skin weights move verbatim; the
//! adapters perform representation admission only, never geometric qualification.
#[path = "generated/geometry_generated.rs"]
#[allow(unused_imports, clippy::all)]
pub mod geometry_generated;
#[path = "generated/field_ids.rs"]
#[allow(dead_code)]
pub mod field_ids;
#[path = "generated/projection_generated.rs"]
#[allow(clippy::all)]
mod projection_generated;
pub use geometry_generated::app::geometry::v1::*;
pub mod mesh;
pub mod pose;
pub mod rig;
pub mod skin;
pub mod validation;
/// Standalone geometry codec over the raw verifier.
pub fn geometry_codec() -> tools_frontend_contracts::Codec<'static> {
    static METADATA: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    tools_frontend_contracts::Codec {
        metadata: METADATA.get_or_init(|| {
            serde_json::from_str(include_str!("../../../schemas/geometry/generated/projection.json"))
                .expect("generated geometry descriptor")
        }),
        encode_raw: projection_generated::encode_raw,
        decode_raw: projection_generated::decode_raw,
    }
}
