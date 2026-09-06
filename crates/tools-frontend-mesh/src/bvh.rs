use crate::transform::from_corner_weights;
use crate::types::*;
use crate::validate::{check_mesh, degenerate};

#[derive(Debug, Clone, PartialEq)]
pub struct NearestSurface {
    pub point: SurfacePoint,
    pub distance: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RayHit {
    pub point: SurfacePoint,
    pub distance: f64,
}
#[derive(Clone, Copy)]
struct Bounds {
    low: Vec3,
    high: Vec3,
}
impl Bounds {
    fn empty() -> Self {
        Self {
            low: [f64::INFINITY; 3],
            high: [f64::NEG_INFINITY; 3],
        }
    }
    fn include(&mut self, point: Vec3) {
        for (axis, &v) in point.iter().enumerate() {
            self.low[axis] = self.low[axis].min(v);
            self.high[axis] = self.high[axis].max(v);
        }
    }
    fn extend(&mut self, b: Self) {
        self.include(b.low);
        self.include(b.high);
    }
    fn distance(self, point: Vec3) -> f64 {
        let delta = std::array::from_fn(|a| {
            if point[a] < self.low[a] {
                self.low[a] - point[a]
            } else if point[a] > self.high[a] {
                point[a] - self.high[a]
            } else {
                0.0
            }
        });
        norm(delta)
    }
    fn ray_entry(self, origin: Vec3, direction: Vec3, limit: f64) -> Option<f64> {
        let mut entry = 0.0_f64;
        let mut exit = limit;
        for axis in 0..3 {
            if direction[axis] == 0.0 {
                if origin[axis] < self.low[axis] || origin[axis] > self.high[axis] {
                    return None;
                }
            } else {
                let a = (self.low[axis] - origin[axis]) / direction[axis];
                let b = (self.high[axis] - origin[axis]) / direction[axis];
                entry = entry.max(a.min(b));
                exit = exit.min(a.max(b));
                if entry > exit {
                    return None;
                }
            }
        }
        Some(entry)
    }
}
struct Node {
    bounds: Bounds,
    range: std::ops::Range<usize>,
    children: Option<[usize; 2]>,
}

/// Immutable borrowed triangle index. A BVH does not establish closedness,
/// self-intersection freedom, or a signed interior. Degenerate faces are rejected.
pub struct TriangleBvh<'a> {
    mesh: &'a Mesh,
    faces: Vec<usize>,
    nodes: Vec<Node>,
}

impl<'a> TriangleBvh<'a> {
    pub fn build(mesh: &'a Mesh, profile: &MeshProfile) -> MeshResult<Self> {
        let mut work = Work::new(profile.max_work);
        let tolerance = check_mesh(mesh, profile, &mut work)?;
        let mut bounds = Vec::with_capacity(mesh.triangles.len());
        let mut centers = Vec::with_capacity(mesh.triangles.len());
        for (face, triangle) in mesh.triangles.iter().enumerate() {
            work.take(1)?;
            let points = triangle.map(|v| mesh.positions[v as usize]);
            if degenerate(points, tolerance) {
                return Err(error(
                    "degenerate_bvh_face",
                    Some(mesh.face_ids[face]),
                    "BVH requires nondegenerate triangles",
                ));
            }
            let mut b = Bounds::empty();
            for p in points {
                b.include(p);
            }
            centers.push(std::array::from_fn(|a| b.low[a] * 0.5 + b.high[a] * 0.5));
            bounds.push(b);
        }
        let mut bvh = Self {
            mesh,
            faces: (0..mesh.triangles.len()).collect(),
            nodes: Vec::new(),
        };
        if !bvh.faces.is_empty() {
            bvh.build_node(0..bvh.faces.len(), &bounds, &centers, &mut work)?;
        }
        Ok(bvh)
    }
    fn build_node(
        &mut self,
        range: std::ops::Range<usize>,
        bounds: &[Bounds],
        centers: &[Vec3],
        work: &mut Work,
    ) -> MeshResult<usize> {
        work.take(1)?;
        let mut bound = Bounds::empty();
        for &face in &self.faces[range.clone()] {
            work.take(1)?;
            bound.extend(bounds[face]);
        }
        let index = self.nodes.len();
        self.nodes.push(Node {
            bounds: bound,
            range: range.clone(),
            children: None,
        });
        if range.len() > 4 {
            let axis = (0..3)
                .max_by(|&a, &b| {
                    (bound.high[a] - bound.low[a]).total_cmp(&(bound.high[b] - bound.low[b]))
                })
                .unwrap();
            // Charge a conservative comparison-scale allowance before sorting,
            // in addition to each face/node expansion. Size limits also bound memory.
            work.take((range.len() as u64).saturating_mul(u64::from(range.len().ilog2()) + 2))?;
            self.faces[range.clone()].sort_by(|&a, &b| {
                centers[a][axis]
                    .total_cmp(&centers[b][axis])
                    .then(self.mesh.face_ids[a].cmp(&self.mesh.face_ids[b]))
            });
            let mid = range.start + range.len() / 2;
            let left = self.build_node(range.start..mid, bounds, centers, work)?;
            let right = self.build_node(mid..range.end, bounds, centers, work)?;
            self.nodes[index].children = Some([left, right]);
        }
        Ok(index)
    }
    pub fn nearest(
        &self,
        point: Vec3,
        max_distance: Option<f64>,
        max_work: u64,
    ) -> MeshResult<Option<NearestSurface>> {
        if !finite(point) {
            return Err(error("nonfinite_point", None, "query point must be finite"));
        }
        if max_distance.is_some_and(|v| !v.is_finite() || v < 0.0) {
            return Err(error(
                "invalid_distance_limit",
                None,
                "distance limit must be finite and nonnegative",
            ));
        }
        let mut limit = max_distance.unwrap_or(f64::INFINITY);
        let mut best: Option<NearestSurface> = None;
        let mut work = Work::new(max_work);
        let mut pending = if self.nodes.is_empty() {
            Vec::new()
        } else {
            vec![0]
        };
        while let Some(index) = pending.pop() {
            work.take(1)?;
            let node = &self.nodes[index];
            if node.bounds.distance(point) > limit {
                continue;
            }
            if let Some([a, b]) = node.children {
                work.take(2)?;
                let da = self.nodes[a].bounds.distance(point);
                let db = self.nodes[b].bounds.distance(point);
                if da <= db {
                    pending.push(b);
                    pending.push(a);
                } else {
                    pending.push(a);
                    pending.push(b);
                }
            } else {
                for &face in &self.faces[node.range.clone()] {
                    work.take(1)?;
                    let weights = closest_weights(
                        self.mesh.triangles[face].map(|v| self.mesh.positions[v as usize]),
                        point,
                    )?;
                    let surface = self.surface_point(face, weights)?;
                    let distance = distance_between(surface.position, point)?;
                    if distance <= limit
                        && best.as_ref().is_none_or(|old| {
                            distance < old.distance
                                || (distance == old.distance
                                    && surface.anchor.face_id < old.point.anchor.face_id)
                        })
                    {
                        limit = distance;
                        best = Some(NearestSurface {
                            point: surface,
                            distance,
                        });
                    }
                }
            }
        }
        Ok(best)
    }
    /// Double-sided ray cast. Direction is normalized; `distance` and the finite
    /// limit use mesh length units. Coplanar rays report `coplanar_ray` when the
    /// bounded ray overlaps a coplanar triangle at or before the nearest transverse
    /// hit. Unrelated faces and farther overlaps cannot invalidate that hit.
    pub fn raycast(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f64,
        max_work: u64,
    ) -> MeshResult<Option<RayHit>> {
        if !finite(origin)
            || !finite(direction)
            || direction == [0.0; 3]
            || !max_distance.is_finite()
            || max_distance < 0.0
        {
            return Err(error(
                "invalid_ray",
                None,
                "ray requires finite origin, nonzero direction, and nonnegative finite distance",
            ));
        }
        let direction = plane_normal(&Plane {
            origin,
            normal: direction,
        })?;
        let mut limit = max_distance;
        let mut best: Option<RayHit> = None;
        let mut coplanar: Option<(f64, u64)> = None;
        let mut work = Work::new(max_work);
        let mut pending = if self.nodes.is_empty() {
            Vec::new()
        } else {
            vec![0]
        };
        while let Some(index) = pending.pop() {
            work.take(1)?;
            let node = &self.nodes[index];
            if node.bounds.ray_entry(origin, direction, limit).is_none() {
                continue;
            }
            if let Some([a, b]) = node.children {
                pending.push(b);
                pending.push(a);
            } else {
                for &face in &self.faces[node.range.clone()] {
                    work.take(1)?;
                    let points = self.mesh.triangles[face].map(|v| self.mesh.positions[v as usize]);
                    let intersection = ray_triangle(points, origin, direction, limit)?;
                    if let Some(TriangleRay::Coplanar(entry)) = intersection {
                        let candidate = (entry, self.mesh.face_ids[face]);
                        if coplanar.is_none_or(|old| candidate < old) {
                            coplanar = Some(candidate);
                        }
                    }
                    if let Some(TriangleRay::Transverse(distance, weights)) = intersection {
                        let surface = self.surface_point(face, weights)?;
                        if best.as_ref().is_none_or(|old| {
                            distance < old.distance
                                || (distance == old.distance
                                    && surface.anchor.face_id < old.point.anchor.face_id)
                        }) {
                            limit = distance;
                            best = Some(RayHit {
                                point: surface,
                                distance,
                            });
                        }
                    }
                }
            }
        }
        if let Some((entry, face_id)) = coplanar {
            if best.as_ref().is_none_or(|hit| entry <= hit.distance) {
                return Err(error(
                    "coplanar_ray",
                    Some(face_id),
                    "coplanar overlap precedes or coincides with the nearest transverse hit",
                ));
            }
        }
        Ok(best)
    }
    fn surface_point(&self, face: usize, weights: [f64; 3]) -> MeshResult<SurfacePoint> {
        let position = interpolate_triangle(
            self.mesh.triangles[face].map(|v| self.mesh.positions[v as usize]),
            weights,
        )?;
        Ok(SurfacePoint {
            position,
            anchor: from_corner_weights(self.mesh, face, weights),
        })
    }
}

fn plane_weights(points: [Vec3; 3], point: Vec3) -> MeshResult<([f64; 3], Vec3)> {
    let e = sub(points[1], points[0]);
    let f = sub(points[2], points[0]);
    let scale = norm(e).max(norm(f));
    let e = e.map(|v| v / scale);
    let f = f.map(|v| v / scale);
    let n = cross(e, f);
    let nn = dot(n, n);
    let p = sub(point, points[0]).map(|v| v / scale);
    let b = dot(cross(p, f), n) / nn;
    let c = dot(cross(e, p), n) / nn;
    let weights = [1.0 - b - c, b, c];
    if !weights.iter().all(|v| v.is_finite()) {
        return Err(error(
            "numeric_range",
            None,
            "triangle projection exceeded finite arithmetic",
        ));
    }
    Ok((weights, n))
}

fn closest_weights(points: [Vec3; 3], point: Vec3) -> MeshResult<[f64; 3]> {
    let (weights, _) = plane_weights(points, point)?;
    if weights.iter().all(|v| *v >= 0.0 && *v <= 1.0) {
        return Ok(weights);
    }
    let mut best = [1.0, 0.0, 0.0];
    let mut distance = f64::INFINITY;
    for a in 0..3 {
        let b = (a + 1) % 3;
        let edge = sub(points[b], points[a]);
        let length = norm(edge);
        let unit = edge.map(|v| v / length);
        let t = (dot(sub(point, points[a]), unit) / length).clamp(0.0, 1.0);
        let mut edge_weights = [0.0; 3];
        edge_weights[a] = 1.0 - t;
        edge_weights[b] = t;
        let q = interpolate_triangle(points, edge_weights)?;
        let d = distance_between(point, q)?;
        if d < distance {
            distance = d;
            best = [0.0; 3];
            best[a] = 1.0 - t;
            best[b] = t;
        }
    }
    Ok(best)
}

#[derive(Clone, Copy)]
enum TriangleRay {
    Transverse(f64, [f64; 3]),
    Coplanar(f64),
}

fn ray_triangle(
    points: [Vec3; 3],
    origin: Vec3,
    direction: Vec3,
    limit: f64,
) -> MeshResult<Option<TriangleRay>> {
    let (_, n) = plane_weights(points, points[0])?;
    let denominator = dot(n, direction);
    let numerator = dot(n, sub(points[0], origin));
    if denominator == 0.0 {
        if numerator == 0.0 {
            return Ok(
                coplanar_ray_entry(points, origin, direction, limit)?.map(TriangleRay::Coplanar)
            );
        }
        return Ok(None);
    }
    let distance = numerator / denominator;
    if distance < 0.0 || distance > limit {
        return Ok(None);
    }
    if !distance.is_finite() {
        return Err(error(
            "numeric_range",
            None,
            "ray intersection is not finite",
        ));
    }
    let point = add(origin, mul(direction, distance));
    let (weights, _) = plane_weights(points, point)?;
    if weights.iter().all(|v| *v >= 0.0 && *v <= 1.0) {
        Ok(Some(TriangleRay::Transverse(distance, weights)))
    } else {
        Ok(None)
    }
}

fn coplanar_ray_entry(
    points: [Vec3; 3],
    origin: Vec3,
    direction: Vec3,
    limit: f64,
) -> MeshResult<Option<f64>> {
    let (weights, n) = plane_weights(points, origin)?;
    let e = sub(points[1], points[0]);
    let f = sub(points[2], points[0]);
    let scale = norm(e).max(norm(f));
    let e = e.map(|v| v / scale);
    let f = f.map(|v| v / scale);
    let d = direction.map(|v| v / scale);
    let nn = dot(n, n);
    let db = dot(cross(d, f), n) / nn;
    let dc = dot(cross(e, d), n) / nn;
    let derivatives = [-db - dc, db, dc];
    if !derivatives.into_iter().all(f64::is_finite) {
        return Err(error(
            "numeric_range",
            None,
            "coplanar ray interval exceeded finite arithmetic",
        ));
    }
    let mut enter = 0.0_f64;
    let mut exit = limit;
    // Each barycentric half-space clips one parameter interval. All three
    // nonnegative weights with unit sum are precisely the source triangle.
    for (weight, derivative) in weights.into_iter().zip(derivatives) {
        if derivative == 0.0 {
            if weight < 0.0 {
                return Ok(None);
            }
        } else if derivative > 0.0 {
            enter = enter.max(-weight / derivative);
        } else {
            exit = exit.min(-weight / derivative);
        }
        if enter > exit {
            return Ok(None);
        }
    }
    Ok((enter <= exit).then_some(enter))
}
