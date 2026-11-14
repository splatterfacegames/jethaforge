//! Data types from `packages/viewports/src/types.ts` that the viewport math
//! needs. Rendering-only fields (textures, filters, callbacks) are left out.

use glam::{Mat4, Quat, Vec3};
use std::fmt;

/// Error raised for invalid viewport input; the message matches the
/// TypeScript implementation's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewportError(pub String);

impl ViewportError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
    pub fn message(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ViewportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ViewportError {}

pub type Result<T, E = ViewportError> = std::result::Result<T, E>;

/// `Revision = string | number`. A numeric revision must be finite.
#[derive(Debug, Clone, PartialEq)]
pub enum Revision {
    Text(String),
    Number(f64),
}

impl Revision {
    pub fn is_valid(&self) -> bool {
        match self {
            Revision::Text(_) => true,
            Revision::Number(value) => value.is_finite(),
        }
    }
}

impl Default for Revision {
    fn default() -> Self {
        Revision::Number(0.0)
    }
}

impl From<&str> for Revision {
    fn from(value: &str) -> Self {
        Revision::Text(value.to_owned())
    }
}
impl From<String> for Revision {
    fn from(value: String) -> Self {
        Revision::Text(value)
    }
}
impl From<f64> for Revision {
    fn from(value: f64) -> Self {
        Revision::Number(value)
    }
}
impl From<i32> for Revision {
    fn from(value: i32) -> Self {
        Revision::Number(value.into())
    }
}
impl From<u32> for Revision {
    fn from(value: u32) -> Self {
        Revision::Number(value.into())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

impl Point2D {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bounds2D {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

/// Viewport size in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size2D {
    pub width: f64,
    pub height: f64,
}

impl Size2D {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D camera: `screen = world * zoom + (x, y)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera2D {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
}

impl Default for Camera2D {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PathDescriptor {
    pub entity_id: String,
    pub revision: Revision,
    pub points: Vec<Point2D>,
    pub holes: Vec<Vec<Point2D>>,
    pub closed: bool,
    pub control_points: Option<Vec<Point2D>>,
    pub stroke: Option<String>,
    pub fill: Option<String>,
    pub visible: bool,
}

impl Default for PathDescriptor {
    fn default() -> Self {
        Self {
            entity_id: String::new(),
            revision: Revision::default(),
            points: Vec::new(),
            holes: Vec::new(),
            closed: false,
            control_points: None,
            stroke: None,
            fill: None,
            visible: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pick2D {
    pub entity_id: String,
    pub revision: Revision,
    pub point: Point2D,
}

/// `MeshDescriptor.color`: a CSS colour string or a 0xRRGGBB integer.
#[derive(Debug, Clone, PartialEq)]
pub enum MeshColor {
    Css(String),
    Rgb(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MeshIndices {
    U16(Vec<u16>),
    U32(Vec<u32>),
}

impl MeshIndices {
    pub fn len(&self) -> usize {
        match self {
            MeshIndices::U16(v) => v.len(),
            MeshIndices::U32(v) => v.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn get(&self, index: usize) -> u32 {
        match self {
            MeshIndices::U16(v) => v[index].into(),
            MeshIndices::U32(v) => v[index],
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = u32> + '_ {
        (0..self.len()).map(|i| self.get(i))
    }
}

/// Local TRS with rotation as XYZ Euler radians (three.js `Euler` order
/// `'XYZ'`). Missing parts are identity. Also used for `MeshInstance`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MeshTransform {
    pub position: Option<Vec3>,
    pub rotation: Option<Vec3>,
    pub scale: Option<Vec3>,
}

pub type MeshInstance = MeshTransform;

/// Quaternion for XYZ Euler angles (three.js `Quaternion.setFromEuler`,
/// order `'XYZ'`: `R = Rx * Ry * Rz`).
pub fn quat_from_euler_xyz(rotation: Vec3) -> Quat {
    Quat::from_rotation_x(rotation.x)
        * Quat::from_rotation_y(rotation.y)
        * Quat::from_rotation_z(rotation.z)
}

impl MeshTransform {
    /// `Matrix4.compose(position, quaternion, scale)`: `T * R * S`.
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            self.scale.unwrap_or(Vec3::ONE),
            quat_from_euler_xyz(self.rotation.unwrap_or(Vec3::ZERO)),
            self.position.unwrap_or(Vec3::ZERO),
        )
    }
    fn vectors(&self) -> [Option<Vec3>; 3] {
        [self.position, self.rotation, self.scale]
    }
    pub(crate) fn is_finite(&self) -> bool {
        self.vectors().iter().flatten().all(|v| v.is_finite())
    }
}

/// Geometry-relevant fields of `MeshDescriptor`. Texture maps are not
/// part of the math port.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshDescriptor {
    pub entity_id: String,
    pub revision: Revision,
    /// XYZ triples.
    pub positions: Vec<f32>,
    pub indices: Option<MeshIndices>,
    pub normals: Option<Vec<f32>>,
    /// UV pairs, `v = 0` is the top row.
    pub uvs: Option<Vec<f32>>,
    pub alpha_test: Option<f32>,
    pub color: Option<MeshColor>,
    pub opacity: Option<f32>,
    pub visible: bool,
    pub wireframe: bool,
    pub transform: Option<MeshTransform>,
    /// Per-instance local transforms rendered from the same geometry.
    /// `Some(vec![])` is an instanced mesh with no instances.
    pub instances: Option<Vec<MeshInstance>>,
}

impl Default for MeshDescriptor {
    fn default() -> Self {
        Self {
            entity_id: String::new(),
            revision: Revision::default(),
            positions: Vec::new(),
            indices: None,
            normals: None,
            uvs: None,
            alpha_test: None,
            color: None,
            opacity: None,
            visible: true,
            wireframe: false,
            transform: None,
            instances: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pick3D {
    pub entity_id: String,
    pub revision: Revision,
    /// World-space hit point.
    pub point: Vec3,
    /// Triangle index within the mesh geometry.
    pub face_index: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraMode {
    #[default]
    Perspective,
    Orthographic,
}

/// A world-space ray; `direction` is unit length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

impl Ray {
    /// Normalises `direction`.
    pub fn new(origin: Vec3, direction: Vec3) -> Self {
        Self {
            origin,
            direction: direction.normalize_or_zero(),
        }
    }
    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.direction * t
    }
}
