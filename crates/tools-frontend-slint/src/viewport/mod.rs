//! Viewport math ported from `packages/viewports`: the 2D camera and path
//! picking (`math2d.ts`), path-fill triangulation (`triangulatePath.ts`) and
//! the orbit camera, bounds and ray picking that `scene3d.ts` and
//! `controller3d.ts` get from three.js. Nothing here renders.
//!
//! Conventions match the React viewports:
//! - 2D: +X right, +Y down, screen = world * zoom + (x, y).
//! - 3D: right-handed, +Y up, the camera looks down -Z; projection matrices
//!   map depth to wgpu's 0..1 range.

pub mod camera3d;
pub mod controller;
pub mod gizmo;
pub mod math2d;
pub mod pick;
pub mod render;
pub mod triangulate;
pub mod types;

pub use camera3d::{CLICK_SLOP_PX, OrbitCamera, WheelDeltaMode};
pub use controller::{
    Drag2D, DragPhase, Modifiers, Pointer2D, Pointer3D, PointerButton, PointerKind, Tool2D,
    Viewport2D, Viewport3D, ViewportEvent, ViewportHost, pick_marker,
};
pub use math2d::{
    DEFAULT_FIT_PADDING, DRAG_THRESHOLD_PX, Grid2D, PICK_RADIUS_PX, fit_bounds_2d, grid_2d, pan_2d,
    path_bounds, pick_tolerance, resize_keep_center, screen_to_world, validate_camera_2d,
    validate_paths, wheel_zoom_2d, world_to_screen, zoom_at,
};
pub use pick::{Aabb, MeshScene, Sphere, intersect_triangle, pick_path, validate_mesh};
pub use render::{
    BACKGROUND, ExternalMesh, ExternalPath2D, Frame3D, MaterialTexture, Renderer2D, Renderer3D,
    RgbaImage, Scene2D, Target, TextureSource,
};
pub use triangulate::{earcut, triangulate_path, triangulate_shape};
pub use types::*;
