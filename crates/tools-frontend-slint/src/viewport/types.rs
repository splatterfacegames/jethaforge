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

/// Tileable procedural weave pattern presets for generating micro-normal +
/// roughness fabric detail maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WeaveKind {
    #[default]
    Plain,
    Twill,
    Satin,
    Knit,
}

/// CPU-side RGBA8 texture image (row-major, `width * height * 4` bytes).
///
/// For base-color print textures, pixels are sRGB-encoded RGBA8.
/// For weave micro-normal + roughness maps, pixels are linear RGBA8 where
/// `RGB` encodes the tangent-space normal (`0.5 * n + 0.5`) and `A` encodes
/// micro-roughness modulation (`128` = neutral).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl TextureImage {
    /// Creates a validated RGBA8 image (`None` if dimensions are zero or byte length mismatches).
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Option<Self> {
        let expected = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        (width > 0 && height > 0 && rgba.len() == expected).then_some(Self {
            width,
            height,
            rgba,
        })
    }

    /// Generates a deterministic, seamlessly tileable fabric weave micro-normal +
    /// roughness texture (`RGB` = tangent-space normal, `A` = micro-roughness).
    pub fn procedural_weave(kind: WeaveKind, size: u32) -> Self {
        let size = size.clamp(16, 512);
        let n = size as usize;
        let tau = std::f32::consts::TAU;
        let mut heights = vec![0.0f32; n * n];
        let mut rough = vec![0.5f32; n * n];

        for y in 0..n {
            let v = y as f32 / size as f32;
            for x in 0..n {
                let u = x as f32 / size as f32;
                let (h, r) = match kind {
                    WeaveKind::Plain => {
                        // Fine 8x8 over-under plain weave (subtle woven micro-relief).
                        let gx = u * 8.0;
                        let gy = v * 8.0;
                        let ix = gx.floor() as i32;
                        let iy = gy.floor() as i32;
                        let fx = gx.fract();
                        let fy = gy.fract();
                        let warp_over = (ix + iy) % 2 == 0;
                        let warp_profile = (fx * std::f32::consts::PI).sin();
                        let weft_profile = (fy * std::f32::consts::PI).sin();
                        let warp_arch = 0.5
                            + 0.5
                                * ((gy + if warp_over { 0.0 } else { 1.0 }) * std::f32::consts::PI)
                                    .cos();
                        let weft_arch = 0.5
                            + 0.5
                                * ((gx + if warp_over { 1.0 } else { 0.0 }) * std::f32::consts::PI)
                                    .cos();
                        let warp_h = warp_profile * (0.5 + 0.5 * warp_arch);
                        let weft_h = weft_profile * (0.5 + 0.5 * weft_arch);
                        let h = warp_h.max(weft_h);
                        let gap = 1.0 - h;
                        (h, (0.46 + 0.14 * gap).clamp(0.0, 1.0))
                    }
                    WeaveKind::Twill => {
                        // Fine 2/2 diagonal twill (suiting / gabardine / denim).
                        let gx = u * 8.0;
                        let gy = v * 8.0;
                        let diag = (u * 8.0 + v * 8.0) * tau;
                        let rib = 0.5 + 0.5 * diag.sin();
                        let fine = 0.5 + 0.5 * (gx * tau).sin() * (gy * tau).cos();
                        let h = 0.68 * rib + 0.32 * fine;
                        (h, (0.45 + 0.14 * (1.0 - rib)).clamp(0.0, 1.0))
                    }
                    WeaveKind::Satin => {
                        // Smooth satin with ultra-fine directional warp luster.
                        let warp = 0.5 + 0.5 * (u * 12.0 * tau).sin();
                        let cross = 0.5 + 0.5 * ((v * 3.0 + u * 0.5) * tau).sin();
                        let h = 0.82 * warp + 0.18 * cross;
                        (h, (0.42 + 0.10 * (1.0 - warp)).clamp(0.0, 1.0))
                    }
                    WeaveKind::Knit => {
                        // Fine jersey knit V-loop texture.
                        let cols = u * 8.0;
                        let rows = v * 8.0;
                        let fx = cols.fract();
                        let v_offset = (fx - 0.5).abs() * 1.3;
                        let loop_y = (rows + v_offset).fract();
                        let wales = (fx * std::f32::consts::PI).sin();
                        let courses = (loop_y * std::f32::consts::PI).sin();
                        let h = (wales * 0.65 + courses * 0.5).clamp(0.0, 1.0);
                        (h, (0.48 + 0.14 * (1.0 - h)).clamp(0.0, 1.0))
                    }
                };
                heights[y * n + x] = h;
                rough[y * n + x] = r;
            }
        }

        let mut rgba = Vec::with_capacity(n * n * 4);
        // Subtle calibrated micro-relief slope so woven threads never read as stucco.
        let strength = 0.62;
        for y in 0..n {
            let ym = (y + n - 1) % n;
            let yp = (y + 1) % n;
            for x in 0..n {
                let xm = (x + n - 1) % n;
                let xp = (x + 1) % n;
                let dx = (heights[y * n + xp] - heights[y * n + xm]) * strength;
                let dy = (heights[yp * n + x] - heights[ym * n + x]) * strength;
                let normal = Vec3::new(-dx, -dy, 1.0).normalize();
                let to_u8 = |v: f32| ((v * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba.push(to_u8(normal.x));
                rgba.push(to_u8(normal.y));
                rgba.push(to_u8(normal.z));
                rgba.push((rough[y * n + x].clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
        Self {
            width: size,
            height: size,
            rgba,
        }
    }
}

/// UV placement and blending parameters for a garment print base-color texture.
#[derive(Debug, Clone, PartialEq)]
pub struct PrintPlacement {
    /// Optional sRGB RGBA8 print artwork image (used on [`MeshDescriptor`]).
    pub image: Option<TextureImage>,
    /// UV repeat / scale along `(u, v)`.
    pub scale: [f32; 2],
    /// UV translation offset `(u, v)`.
    pub offset: [f32; 2],
    /// UV rotation in radians around `(0.5, 0.5)`.
    pub rotation: f32,
    /// Vertical repeat stagger on odd tile columns (`0.0` = straight, `0.5` = half-drop).
    pub half_drop: f32,
    /// Print blend opacity over the base fabric colour (`0.0..=1.0`).
    pub opacity: f32,
}

impl Default for PrintPlacement {
    fn default() -> Self {
        Self {
            image: None,
            scale: [1.0, 1.0],
            offset: [0.0, 0.0],
            rotation: 0.0,
            half_drop: 0.0,
            opacity: 1.0,
        }
    }
}

impl PrintPlacement {
    pub fn with_image(mut self, image: TextureImage) -> Self {
        self.image = Some(image);
        self
    }

    pub fn with_scale(mut self, u: f32, v: f32) -> Self {
        self.scale = [u, v];
        self
    }

    pub fn with_offset(mut self, u: f32, v: f32) -> Self {
        self.offset = [u, v];
        self
    }

    pub fn with_rotation(mut self, radians: f32) -> Self {
        self.rotation = radians;
        self
    }

    pub fn with_half_drop(mut self, stagger: f32) -> Self {
        self.half_drop = stagger;
        self
    }

    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }
}

/// Tactile PBR material parameters for garments, trims, and avatars.
///
/// Defaults match the legacy standard material (`roughness: 0.75`,
/// `metallic: 0.05`, no sheen/anisotropy/weave) so existing callers retain
/// backwards-compatible shading until they opt into fabric presets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PbrMaterial {
    /// GGX microfacet roughness (`0.04..=1.0`).
    pub roughness: f32,
    /// Metallic factor (`0.0..=1.0`).
    pub metallic: f32,
    /// sRGB sheen colour for the Charlie cloth sheen BRDF.
    pub sheen_color: [f32; 3],
    /// Charlie sheen lobe roughness (`0.07..=1.0`).
    pub sheen_roughness: f32,
    /// Strength of the Charlie cloth sheen layer (`0.0..=1.0`).
    pub sheen_weight: f32,
    /// Specular anisotropy (`-1.0..=1.0`, aligned with UV warp/weft).
    pub anisotropy: f32,
    /// Anisotropy tangent rotation in radians.
    pub anisotropy_rotation: f32,
    /// sRGB multiplicative tint applied to the inner/back face of double-sided cloth.
    pub back_face_tint: [f32; 3],
    /// Subtle inner-face thickness/cavity shading offset (`0.0..=0.05`).
    pub back_face_offset: f32,
    /// UV tiling multiplier for weave micro-normal & roughness maps.
    pub weave_scale: f32,
    /// Micro-normal and roughness modulation intensity (`0.0..=1.0`).
    pub weave_strength: f32,
}

impl Default for PbrMaterial {
    fn default() -> Self {
        Self {
            roughness: 0.75,
            metallic: 0.05,
            sheen_color: [0.0, 0.0, 0.0],
            sheen_roughness: 0.5,
            sheen_weight: 0.0,
            anisotropy: 0.0,
            anisotropy_rotation: 0.0,
            back_face_tint: [1.0, 1.0, 1.0],
            back_face_offset: 0.0,
            weave_scale: 1.0,
            weave_strength: 0.0,
        }
    }
}

impl PbrMaterial {
    /// Tactile woven cotton / linen preset with soft Charlie sheen and fine micro-weave.
    pub fn cloth() -> Self {
        Self {
            roughness: 0.78,
            metallic: 0.0,
            sheen_color: [0.95, 0.93, 0.91],
            sheen_roughness: 0.58,
            sheen_weight: 0.32,
            anisotropy: 0.12,
            anisotropy_rotation: 0.0,
            back_face_tint: [0.84, 0.84, 0.87],
            back_face_offset: 0.002,
            weave_scale: 160.0,
            weave_strength: 0.09,
        }
    }

    /// Lustrous silk / satin preset with smooth anisotropic highlight and soft sheen.
    pub fn silk() -> Self {
        Self {
            roughness: 0.46,
            metallic: 0.0,
            sheen_color: [0.99, 0.96, 0.93],
            sheen_roughness: 0.28,
            sheen_weight: 0.55,
            anisotropy: 0.58,
            anisotropy_rotation: 0.0,
            back_face_tint: [0.86, 0.86, 0.90],
            back_face_offset: 0.0015,
            weave_scale: 220.0,
            weave_strength: 0.05,
        }
    }

    /// Plush velvet preset with deep saturated core and luminous grazing Charlie sheen.
    pub fn velvet() -> Self {
        Self {
            roughness: 0.86,
            metallic: 0.0,
            sheen_color: [1.0, 0.97, 0.97],
            sheen_roughness: 0.30,
            sheen_weight: 0.78,
            anisotropy: 0.0,
            anisotropy_rotation: 0.0,
            back_face_tint: [0.74, 0.74, 0.78],
            back_face_offset: 0.0025,
            weave_scale: 180.0,
            weave_strength: 0.08,
        }
    }

    /// Tailored diagonal twill / denim preset with fine micro-weave and light weft backing.
    pub fn denim() -> Self {
        Self {
            roughness: 0.84,
            metallic: 0.0,
            sheen_color: [0.82, 0.87, 0.94],
            sheen_roughness: 0.62,
            sheen_weight: 0.28,
            anisotropy: 0.25,
            anisotropy_rotation: std::f32::consts::FRAC_PI_4,
            back_face_tint: [0.90, 0.91, 0.94],
            back_face_offset: 0.0025,
            weave_scale: 140.0,
            weave_strength: 0.12,
        }
    }

    /// Crisp studio PBR mannequin / avatar shading preset.
    pub fn avatar() -> Self {
        Self {
            roughness: 0.52,
            metallic: 0.0,
            sheen_color: [0.96, 0.89, 0.85],
            sheen_roughness: 0.75,
            sheen_weight: 0.10,
            anisotropy: 0.0,
            anisotropy_rotation: 0.0,
            back_face_tint: [0.92, 0.92, 0.92],
            back_face_offset: 0.0,
            weave_scale: 1.0,
            weave_strength: 0.0,
        }
    }

    pub fn with_roughness(mut self, roughness: f32) -> Self {
        self.roughness = roughness;
        self
    }

    pub fn with_metallic(mut self, metallic: f32) -> Self {
        self.metallic = metallic;
        self
    }

    pub fn with_sheen(mut self, color: [f32; 3], roughness: f32, weight: f32) -> Self {
        self.sheen_color = color;
        self.sheen_roughness = roughness;
        self.sheen_weight = weight;
        self
    }

    pub fn with_anisotropy(mut self, anisotropy: f32, rotation_rad: f32) -> Self {
        self.anisotropy = anisotropy;
        self.anisotropy_rotation = rotation_rad;
        self
    }

    pub fn with_back_face(mut self, tint: [f32; 3], offset: f32) -> Self {
        self.back_face_tint = tint;
        self.back_face_offset = offset;
        self
    }

    pub fn with_weave(mut self, scale: f32, strength: f32) -> Self {
        self.weave_scale = scale;
        self.weave_strength = strength;
        self
    }
}

/// A 3D line segment rendered in world space (sewing threads, topstitching, pin tethers).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineSegment3D {
    pub a: Vec3,
    pub b: Vec3,
    /// sRGB-encoded RGBA colour.
    pub color: [f32; 4],
}

impl LineSegment3D {
    pub const fn new(a: Vec3, b: Vec3, color: [f32; 4]) -> Self {
        Self { a, b, color }
    }
}

/// An interactive 3D arrangement marker dot (MD-style blue dots on avatar bounding volumes).
#[derive(Debug, Clone, PartialEq)]
pub struct ArrangementPoint3D {
    pub id: String,
    pub position: Vec3,
    pub normal: Vec3,
    /// sRGB-encoded RGBA colour.
    pub color: [f32; 4],
    /// World-space radius in scene units.
    pub radius: f32,
}

impl ArrangementPoint3D {
    /// Creates an MD-style blue arrangement dot at `position` with outward `normal`.
    pub fn new(id: impl Into<String>, position: Vec3, normal: Vec3, radius: f32) -> Self {
        Self {
            id: id.into(),
            position,
            normal: normal.normalize_or_zero(),
            color: [0.22, 0.64, 1.0, 0.96],
            radius,
        }
    }

    pub fn with_color(mut self, color: [f32; 4]) -> Self {
        self.color = color;
        self
    }
}

/// Geometry and optional PBR material fields of `MeshDescriptor`.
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
    /// Optional tactile PBR material parameters (defaults to [`PbrMaterial::default`]).
    pub material: Option<PbrMaterial>,
    /// Optional tileable weave micro-normal (`RGB`) + roughness (`A`) map.
    pub weave_texture: Option<TextureImage>,
    /// Optional `PrintPlacement` base-color texture with UV tiling/rotation/half-drop.
    pub print: Option<PrintPlacement>,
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
            material: None,
            weave_texture: None,
            print: None,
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
