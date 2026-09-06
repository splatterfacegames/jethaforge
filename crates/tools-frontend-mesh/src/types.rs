//! Float64 geometry in a consistent caller-declared length unit.
use std::fmt;

pub type Vec3 = [f64; 3];
/// Column-major affine matrix acting on column vectors.
pub type Mat4 = [f64; 16];
pub type MeshResult<T> = Result<T, MeshError>;

/// Successful numerical result and the work actually consumed from its supplied
/// profile. Consumers can subtract `work_used` before starting a following stage.
#[derive(Debug, Clone, PartialEq)]
pub struct Counted<T> {
    pub value: T,
    pub work_used: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeshError {
    pub code: &'static str,
    pub target: Option<u64>,
    pub detail: String,
}
impl fmt::Display for MeshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}
impl std::error::Error for MeshError {}

#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    pub vertex_ids: Vec<u64>,
    pub face_ids: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeshProfile {
    pub position_tolerance: f64,
    pub relative_tolerance: f64,
    pub max_vertices: usize,
    pub max_triangles: usize,
    pub max_work: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Pass,
    Fail,
    NotChecked,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeshValidation {
    pub finite: Check,
    pub nondegenerate: Check,
    /// At most two incident faces per edge. Open boundary edges are reported separately.
    pub edge_manifold: Check,
    pub vertex_manifold: Check,
    pub oriented: Check,
    /// NotChecked unless an actual triangle intersection pass has run.
    pub self_intersection_free: Check,
    /// Face components connected through source vertices; unused vertices are excluded.
    pub components: usize,
    pub boundary_edges: Vec<[u64; 2]>,
    pub diagnostics: Vec<MeshError>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceAnchor {
    pub face_id: u64,
    /// Weights follow ascending stable vertex IDs of the face, independent of winding
    /// and array order. Use the conversion helpers for triangle-corner weights.
    pub barycentric: [f64; 3],
}
#[derive(Debug, Clone, PartialEq)]
pub struct SurfacePoint {
    pub position: Vec3,
    pub anchor: SurfaceAnchor,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Plane {
    pub origin: Vec3,
    pub normal: Vec3,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Contour {
    /// Deterministic ordinal in this section result, not a persistent anatomical
    /// identity. Bind selections to their exact mesh and plane revisions.
    pub id: u64,
    /// A closed contour does not repeat its first point at the end.
    pub points: Vec<SurfacePoint>,
    pub closed: bool,
    pub length: f64,
    pub support_faces: Vec<u64>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub contours: Vec<Contour>,
    pub diagnostics: Vec<MeshError>,
}

pub(crate) fn error(
    code: &'static str,
    target: Option<u64>,
    detail: impl Into<String>,
) -> MeshError {
    MeshError {
        code,
        target,
        detail: detail.into(),
    }
}

/// A work unit is a visited vertex, triangle, adjacency, or query node; it is not
/// a wall-clock deadline. All algorithms charge before expanding those inputs.
pub(crate) struct Work {
    initial: u64,
    remaining: u64,
}
impl Work {
    pub(crate) fn new(limit: u64) -> Self {
        Self {
            initial: limit,
            remaining: limit,
        }
    }
    pub(crate) fn take(&mut self, amount: u64) -> MeshResult<()> {
        self.remaining = self
            .remaining
            .checked_sub(amount)
            .ok_or_else(|| error("work_limit", None, "mesh work budget exhausted"))?;
        Ok(())
    }
    pub(crate) fn remaining(&self) -> u64 {
        self.remaining
    }
    pub(crate) fn counted<T>(self, value: T) -> Counted<T> {
        Counted {
            value,
            work_used: self.initial - self.remaining,
        }
    }
}
pub(crate) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(crate) fn mul(a: Vec3, s: f64) -> Vec3 {
    a.map(|v| v * s)
}
pub(crate) fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(crate) fn norm(a: Vec3) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
pub(crate) fn finite(a: Vec3) -> bool {
    a.into_iter().all(f64::is_finite)
}

/// Interpolate already-validated convex weights without overflowing on a
/// finite constant coordinate near MAX. Bound only final arithmetic roundoff
/// to the input convex hull; never repair or renormalize supplied weights.
pub(crate) fn interpolate_triangle(points: [Vec3; 3], weights: [f64; 3]) -> MeshResult<Vec3> {
    let mut result = [0.0; 3];
    for (axis, coordinate) in result.iter_mut().enumerate() {
        let scale = points.iter().fold(0.0_f64, |a, p| a.max(p[axis].abs()));
        if scale == 0.0 {
            continue;
        }
        let normalized = points.map(|p| p[axis] / scale);
        let low = normalized.into_iter().fold(f64::INFINITY, f64::min);
        let high = normalized.into_iter().fold(f64::NEG_INFINITY, f64::max);
        let value = normalized
            .into_iter()
            .zip(weights)
            .map(|(p, w)| p * w)
            .sum::<f64>();
        if !value.is_finite() {
            return Err(error(
                "numeric_range",
                None,
                "surface interpolation exceeds finite arithmetic",
            ));
        }
        *coordinate = value.clamp(low, high) * scale;
    }
    if !finite(result) {
        return Err(error(
            "numeric_range",
            None,
            "surface interpolation produced a nonfinite coordinate",
        ));
    }
    Ok(result)
}

pub fn distance_between(a: Vec3, b: Vec3) -> MeshResult<f64> {
    if !finite(a) || !finite(b) {
        return Err(error(
            "nonfinite_point",
            None,
            "distance endpoints must be finite",
        ));
    }
    let value = norm(sub(a, b));
    if !value.is_finite() {
        return Err(error(
            "numeric_range",
            None,
            "distance exceeds finite arithmetic",
        ));
    }
    Ok(value)
}
pub fn signed_distance_to_plane(point: Vec3, plane: &Plane) -> MeshResult<f64> {
    if !finite(point) {
        return Err(error("nonfinite_point", None, "point must be finite"));
    }
    let normal = plane_normal(plane)?;
    let value = dot(sub(point, plane.origin), normal);
    if !value.is_finite() {
        return Err(error(
            "numeric_range",
            None,
            "plane distance exceeds finite arithmetic",
        ));
    }
    Ok(value)
}
pub(crate) fn plane_normal(plane: &Plane) -> MeshResult<Vec3> {
    if !finite(plane.origin) || !finite(plane.normal) {
        return Err(error(
            "invalid_plane",
            None,
            "plane requires finite origin and normal",
        ));
    }
    let scale = plane
        .normal
        .into_iter()
        .fold(0.0_f64, |a, b| a.max(b.abs()));
    if scale == 0.0 {
        return Err(error("invalid_plane", None, "plane normal must be nonzero"));
    }
    let scaled = plane.normal.map(|v| v / scale);
    let length = norm(scaled);
    Ok(scaled.map(|v| v / length))
}
