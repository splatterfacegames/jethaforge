//! Reusable surface validation, normalization and measurement primitives.
//! Anatomical and garment semantics belong to consuming applications.

pub mod bvh;
pub mod section;
pub mod skin;
pub mod transform;
pub mod types;
pub mod validate;

pub use bvh::{NearestSurface, RayHit, TriangleBvh};
pub use section::section_mesh;
pub use skin::{
    Influence, Joint, Pose, Rig, Skin, SkinSpace, evaluate_skin, evaluate_skin_counted,
    evaluate_skin_in_space, evaluate_skin_in_space_counted,
};
pub use transform::{
    anchor_from_triangle_weights, anchor_triangle_weights, evaluate_anchor, invert_affine,
    invert_affine_counted, transform_mesh, transform_mesh_counted,
};
pub use types::*;
pub use validate::{mesh_tolerance, validate_mesh, validate_mesh_counted};
