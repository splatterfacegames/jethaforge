//! Reusable surface validation, normalization and measurement primitives.
//! Anatomical and garment semantics belong to consuming applications.

pub mod bvh;
pub mod section;
pub mod transform;
pub mod types;
pub mod validate;

pub use bvh::{NearestSurface, RayHit, TriangleBvh};
pub use section::section_mesh;
pub use transform::{
    anchor_from_triangle_weights, anchor_triangle_weights, evaluate_anchor, transform_mesh,
    transform_mesh_counted,
};
pub use types::*;
pub use validate::{mesh_tolerance, validate_mesh, validate_mesh_counted};
