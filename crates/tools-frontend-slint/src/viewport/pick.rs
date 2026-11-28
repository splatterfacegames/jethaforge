//! Picking and bounds.
//!
//! - 2D: `pickPath` from `math2d.ts` (even-odd fill with holes, stroke
//!   proximity).
//! - 3D: the CPU side of `MeshScene` in `scene3d.ts` — mesh validation,
//!   per-entity world transforms incl. instances, `Box3.expandByObject`
//!   bounds and three.js `Raycaster` triangle picking (double-sided, nearest
//!   hit first).

use super::math2d::inside;
use super::types::{
    MeshColor, MeshDescriptor, PathDescriptor, Pick2D, Pick3D, Point2D, Ray, Result, Revision,
    ViewportError,
};
use glam::{Mat4, Vec3};
use std::collections::HashSet;

// ---------------------------------------------------------------- 2D paths

fn near_ring(point: Point2D, ring: &[Point2D], closed: bool, tolerance: f64) -> bool {
    if ring.len() == 1 {
        return (point.x - ring[0].x).hypot(point.y - ring[0].y) <= tolerance;
    }
    let edges = if closed {
        ring.len()
    } else {
        ring.len().saturating_sub(1)
    };
    for i in 0..edges {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length_sq = dx * dx + dy * dy;
        let denominator = if length_sq == 0.0 || length_sq.is_nan() {
            1.0
        } else {
            length_sq
        };
        let t = (((point.x - a.x) * dx + (point.y - a.y) * dy) / denominator).clamp(0.0, 1.0);
        if (point.x - a.x - t * dx).hypot(point.y - a.y - t * dy) <= tolerance {
            return true;
        }
    }
    false
}

/// Topmost (last) visible path whose even-odd fill contains `point` (closed
/// paths only) or whose outline lies within `tolerance` of it.
pub fn pick_path(paths: &[PathDescriptor], point: Point2D, tolerance: f64) -> Option<Pick2D> {
    for path in paths.iter().rev().filter(|p| p.visible) {
        let rings =
            || std::iter::once(path.points.as_slice()).chain(path.holes.iter().map(Vec::as_slice));
        let filled = path.closed
            && rings().fold(
                false,
                |value, ring| if inside(point, ring) { !value } else { value },
            );
        if filled || rings().any(|ring| near_ring(point, ring, path.closed, tolerance)) {
            return Some(Pick2D {
                entity_id: path.entity_id.clone(),
                revision: path.revision.clone(),
                point,
            });
        }
    }
    None
}

// ---------------------------------------------------------------- 3D bounds

/// Axis-aligned box (three.js `Box3`); empty when any `max < min`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Default for Aabb {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl Aabb {
    pub const EMPTY: Aabb = Aabb {
        min: Vec3::INFINITY,
        max: Vec3::NEG_INFINITY,
    };

    pub fn from_points(points: impl IntoIterator<Item = Vec3>) -> Self {
        let mut aabb = Self::EMPTY;
        for p in points {
            aabb.expand_by_point(p);
        }
        aabb
    }
    pub fn is_empty(&self) -> bool {
        self.max.x < self.min.x || self.max.y < self.min.y || self.max.z < self.min.z
    }
    pub fn expand_by_point(&mut self, p: Vec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }
    pub fn union(&self, other: &Aabb) -> Aabb {
        Aabb {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }
    pub fn center(&self) -> Vec3 {
        if self.is_empty() {
            Vec3::ZERO
        } else {
            (self.min + self.max) * 0.5
        }
    }
    pub fn size(&self) -> Vec3 {
        if self.is_empty() {
            Vec3::ZERO
        } else {
            self.max - self.min
        }
    }
    /// Box around the eight transformed corners (`Box3.applyMatrix4`).
    pub fn transformed(&self, matrix: &Mat4) -> Aabb {
        if self.is_empty() {
            return *self;
        }
        let (a, b) = (self.min, self.max);
        Aabb::from_points((0..8).map(|i| {
            matrix.transform_point3(Vec3::new(
                if i & 1 == 0 { a.x } else { b.x },
                if i & 2 == 0 { a.y } else { b.y },
                if i & 4 == 0 { a.z } else { b.z },
            ))
        }))
    }
    /// `Box3.getBoundingSphere`: centre and half-diagonal; `None` if empty.
    pub fn bounding_sphere(&self) -> Option<Sphere> {
        (!self.is_empty()).then(|| Sphere {
            center: self.center(),
            radius: self.size().length() * 0.5,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sphere {
    pub center: Vec3,
    pub radius: f32,
}

// ---------------------------------------------------------------- 3D meshes

pub fn validate_mesh(mesh: &MeshDescriptor) -> Result<()> {
    let fail = |message: &str| -> Result<()> {
        let id = if mesh.entity_id.is_empty() {
            "(unnamed)"
        } else {
            mesh.entity_id.as_str()
        };
        Err(ViewportError::new(format!("Mesh {id}: {message}")))
    };
    let all_finite = |values: &[f32]| values.iter().all(|v| v.is_finite());
    if mesh.entity_id.is_empty() {
        return fail("entity ID is required");
    }
    if !mesh.revision.is_valid() {
        return fail("revision must be a string or finite number");
    }
    let positions = &mesh.positions;
    if positions.len() < 9 || !positions.len().is_multiple_of(3) {
        return fail("positions must contain complete vertices for at least one triangle");
    }
    if !all_finite(positions) {
        return fail("positions must be finite");
    }
    let vertex_count = positions.len() / 3;
    if let Some(indices) = &mesh.indices {
        if indices.is_empty() || !indices.len().is_multiple_of(3) {
            return fail("indices must contain complete triangles");
        }
        if indices.iter().any(|i| i as usize >= vertex_count) {
            return fail("index is outside the position buffer");
        }
    } else if !positions.len().is_multiple_of(9) {
        return fail("nonindexed positions must contain complete triangles");
    }
    if let Some(normals) = &mesh.normals
        && (normals.len() != positions.len() || !all_finite(normals))
    {
        return fail("normals must match positions and be finite");
    }
    if let Some(uvs) = &mesh.uvs
        && (uvs.len() != vertex_count * 2 || !all_finite(uvs))
    {
        return fail("uvs must contain two finite values per vertex");
    }
    if let Some(alpha_test) = mesh.alpha_test
        && !(alpha_test.is_finite() && (0.0..=1.0).contains(&alpha_test))
    {
        return fail("alphaTest must be between zero and one");
    }
    if let Some(transform) = &mesh.transform
        && !transform.is_finite()
    {
        return fail("transform must contain three finite values");
    }
    if let Some(opacity) = mesh.opacity
        && !(opacity.is_finite() && (0.0..=1.0).contains(&opacity))
    {
        return fail("opacity must be between zero and one");
    }
    if let Some(MeshColor::Rgb(color)) = mesh.color
        && color > 0xffffff
    {
        return fail("numeric color must be an RGB integer");
    }
    if let Some(instances) = &mesh.instances
        && !instances.iter().all(|i| i.is_finite())
    {
        return fail("instances must contain three finite values");
    }
    if let Some(material) = &mesh.material {
        let finite = material.roughness.is_finite()
            && material.metallic.is_finite()
            && material.sheen_color.iter().all(|v| v.is_finite())
            && material.sheen_roughness.is_finite()
            && material.sheen_weight.is_finite()
            && material.anisotropy.is_finite()
            && material.anisotropy_rotation.is_finite()
            && material.back_face_tint.iter().all(|v| v.is_finite())
            && material.back_face_offset.is_finite()
            && material.weave_scale.is_finite()
            && material.weave_strength.is_finite();
        if !finite {
            return fail("material parameters must be finite");
        }
    }
    if let Some(print) = &mesh.print {
        let finite = print.scale.iter().all(|v| v.is_finite())
            && print.offset.iter().all(|v| v.is_finite())
            && print.rotation.is_finite()
            && print.half_drop.is_finite()
            && print.opacity.is_finite();
        if !finite {
            return fail("print placement parameters must be finite");
        }
    }
    Ok(())
}

/// Möller–Trumbore as in three.js `Ray.intersectTriangle`: the ray
/// parameter `t >= 0` of the hit, or `None`. Without `backface_culling` both
/// windings hit (the viewport's materials are `DoubleSide`).
pub fn intersect_triangle(
    ray: &Ray,
    a: Vec3,
    b: Vec3,
    c: Vec3,
    backface_culling: bool,
) -> Option<f32> {
    let edge1 = b - a;
    let edge2 = c - a;
    let normal = edge1.cross(edge2);
    let mut ddn = ray.direction.dot(normal);
    let sign = if ddn > 0.0 {
        if backface_culling {
            return None;
        }
        1.0
    } else if ddn < 0.0 {
        ddn = -ddn;
        -1.0
    } else {
        return None;
    };
    let diff = ray.origin - a;
    let ddqxe2 = sign * ray.direction.dot(diff.cross(edge2));
    if ddqxe2 < 0.0 {
        return None;
    }
    let dde1xq = sign * ray.direction.dot(edge1.cross(diff));
    if dde1xq < 0.0 || ddqxe2 + dde1xq > ddn {
        return None;
    }
    let qdn = -sign * diff.dot(normal);
    if qdn < 0.0 {
        return None;
    }
    Some(qdn / ddn)
}

#[derive(Debug, Clone)]
struct SceneMesh {
    entity_id: String,
    revision: Revision,
    vertices: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    local_bounds: Aabb,
    visible: bool,
    matrix: Mat4,
    /// `Some` for an instanced mesh (possibly with no instances).
    instances: Option<Vec<Mat4>>,
}

impl SceneMesh {
    fn new(descriptor: &MeshDescriptor) -> Self {
        let vertices: Vec<Vec3> = descriptor
            .positions
            .as_chunks::<3>()
            .0
            .iter()
            .map(|v| Vec3::from_array(*v))
            .collect();
        let triangles = match &descriptor.indices {
            Some(indices) => (0..indices.len() / 3)
                .map(|t| {
                    [
                        indices.get(t * 3),
                        indices.get(t * 3 + 1),
                        indices.get(t * 3 + 2),
                    ]
                })
                .collect(),
            None => (0..vertices.len() as u32 / 3)
                .map(|t| [t * 3, t * 3 + 1, t * 3 + 2])
                .collect(),
        };
        Self {
            entity_id: descriptor.entity_id.clone(),
            revision: descriptor.revision.clone(),
            local_bounds: Aabb::from_points(vertices.iter().copied()),
            vertices,
            triangles,
            visible: descriptor.visible,
            matrix: descriptor
                .transform
                .map(|t| t.matrix())
                .unwrap_or(Mat4::IDENTITY),
            instances: descriptor
                .instances
                .as_ref()
                .map(|list| list.iter().map(|i| i.matrix()).collect()),
        }
    }

    /// World matrices this mesh is drawn with: one per instance, or its own.
    fn world_matrices(&self) -> Vec<Mat4> {
        match &self.instances {
            Some(instances) => instances.iter().map(|m| self.matrix * *m).collect(),
            None => vec![self.matrix],
        }
    }

    /// `Box3.expandByObject`: the geometry box (unioned over instance
    /// matrices for an `InstancedMesh`) transformed by the object matrix.
    fn world_bounds(&self) -> Aabb {
        let object_box = match &self.instances {
            Some(instances) => instances.iter().fold(Aabb::EMPTY, |acc, m| {
                acc.union(&self.local_bounds.transformed(m))
            }),
            None => self.local_bounds,
        };
        object_box.transformed(&self.matrix)
    }
}

/// CPU-side scene of published meshes: validation, selection, bounds and
/// picking. Rendering is handled elsewhere.
#[derive(Debug, Clone, Default)]
pub struct MeshScene {
    meshes: Vec<SceneMesh>,
    selected: HashSet<String>,
}

impl MeshScene {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the published meshes. Validates everything first; on error
    /// the previous publication is kept. Selection persists across updates.
    pub fn update(&mut self, descriptors: &[MeshDescriptor]) -> Result<()> {
        let mut ids = HashSet::new();
        for descriptor in descriptors {
            validate_mesh(descriptor)?;
            if !ids.insert(descriptor.entity_id.as_str()) {
                return Err(ViewportError::new(format!(
                    "Duplicate mesh entity ID: {}",
                    descriptor.entity_id
                )));
            }
        }
        self.meshes = descriptors.iter().map(SceneMesh::new).collect();
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.meshes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.meshes.is_empty()
    }
    /// Published entity IDs in draw order.
    pub fn entity_ids(&self) -> impl Iterator<Item = &str> {
        self.meshes.iter().map(|m| m.entity_id.as_str())
    }
    pub fn contains(&self, entity_id: &str) -> bool {
        self.meshes.iter().any(|m| m.entity_id == entity_id)
    }
    /// World matrices for an entity: one per instance (none for an empty
    /// instance list), or the mesh transform.
    pub fn world_matrices(&self, entity_id: &str) -> Option<Vec<Mat4>> {
        self.meshes
            .iter()
            .find(|m| m.entity_id == entity_id)
            .map(SceneMesh::world_matrices)
    }

    /// Moves one mesh (a gizmo drag) without republishing the scene.
    pub fn set_transform(
        &mut self,
        entity_id: &str,
        transform: &super::types::MeshTransform,
    ) -> bool {
        match self.meshes.iter_mut().find(|m| m.entity_id == entity_id) {
            Some(mesh) => {
                mesh.matrix = transform.matrix();
                true
            }
            None => false,
        }
    }

    pub fn set_selection<S: AsRef<str>>(&mut self, ids: &[S]) {
        self.selected = ids.iter().map(|s| s.as_ref().to_owned()).collect();
    }
    pub fn is_selected(&self, entity_id: &str) -> bool {
        self.selected.contains(entity_id)
    }

    /// World bounds of visible meshes (only selected ones with
    /// `selection_only`); [`Aabb::EMPTY`] when there are none.
    pub fn bounds(&self, selection_only: bool) -> Aabb {
        self.meshes
            .iter()
            .filter(|m| m.visible && (!selection_only || self.selected.contains(&m.entity_id)))
            .fold(Aabb::EMPTY, |acc, m| acc.union(&m.world_bounds()))
    }

    /// Nearest double-sided triangle hit among visible meshes.
    pub fn pick(&self, ray: &Ray) -> Option<Pick3D> {
        let mut best: Option<(f32, Pick3D)> = None;
        for mesh in self.meshes.iter().filter(|m| m.visible) {
            for world in mesh.world_matrices() {
                if world.determinant() == 0.0 {
                    continue;
                }
                let inverse = world.inverse();
                let local = Ray::new(
                    inverse.transform_point3(ray.origin),
                    inverse.transform_vector3(ray.direction),
                );
                for (face, [a, b, c]) in mesh.triangles.iter().enumerate() {
                    let (a, b, c) = (
                        mesh.vertices[*a as usize],
                        mesh.vertices[*b as usize],
                        mesh.vertices[*c as usize],
                    );
                    let Some(t) = intersect_triangle(&local, a, b, c, false) else {
                        continue;
                    };
                    let point = world.transform_point3(local.at(t));
                    let distance = ray.origin.distance(point);
                    // Ties keep the first hit, like three's stable sort.
                    if best.as_ref().is_none_or(|(d, _)| distance < *d) {
                        let pick = Pick3D {
                            entity_id: mesh.entity_id.clone(),
                            revision: mesh.revision.clone(),
                            point,
                            face_index: Some(face as u32),
                        };
                        best = Some((distance, pick));
                    }
                }
            }
        }
        best.map(|(_, pick)| pick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::types::{MeshIndices, MeshTransform};
    use std::f32::consts::PI;

    fn p(x: f64, y: f64) -> Point2D {
        Point2D::new(x, y)
    }

    #[test]
    fn picks_exact_entity_revisions_while_respecting_holes_and_screen_tolerance() {
        let outer = vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)];
        let hole = vec![p(3.0, 3.0), p(7.0, 3.0), p(7.0, 7.0), p(3.0, 7.0)];
        let paths = [PathDescriptor {
            entity_id: "a".into(),
            revision: 9.into(),
            points: outer,
            holes: vec![hole],
            closed: true,
            ..Default::default()
        }];
        let hit = pick_path(&paths, p(1.0, 1.0), 0.1).unwrap();
        assert_eq!(
            (hit.entity_id.as_str(), &hit.revision),
            ("a", &Revision::Number(9.0))
        );
        assert_eq!(hit.point, p(1.0, 1.0));
        assert_eq!(pick_path(&paths, p(5.0, 5.0), 0.1), None);
        assert_eq!(
            pick_path(&paths, p(10.05, 5.0), 0.1).unwrap().entity_id,
            "a"
        );
    }

    #[test]
    fn picks_open_strokes_points_and_the_topmost_path() {
        let open = PathDescriptor {
            entity_id: "open".into(),
            points: vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)],
            ..Default::default()
        };
        // Open paths have no fill and no closing edge.
        assert_eq!(
            pick_path(std::slice::from_ref(&open), p(8.0, 2.0), 0.5),
            None
        );
        assert_eq!(
            pick_path(std::slice::from_ref(&open), p(5.0, 5.0), 0.5),
            None
        );
        assert!(pick_path(std::slice::from_ref(&open), p(5.0, 0.4), 0.5).is_some());
        let dot = PathDescriptor {
            entity_id: "dot".into(),
            points: vec![p(20.0, 20.0)],
            ..Default::default()
        };
        assert!(pick_path(std::slice::from_ref(&dot), p(20.0, 20.25), 0.5).is_some());
        assert!(pick_path(std::slice::from_ref(&dot), p(20.5, 20.5), 0.5).is_none());
        let under = PathDescriptor {
            entity_id: "under".into(),
            points: vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)],
            closed: true,
            ..Default::default()
        };
        let over = PathDescriptor {
            entity_id: "over".into(),
            ..under.clone()
        };
        let hidden = PathDescriptor {
            entity_id: "hidden".into(),
            visible: false,
            ..under.clone()
        };
        assert_eq!(
            pick_path(&[under.clone(), over, hidden], p(8.0, 2.0), 0.0)
                .unwrap()
                .entity_id,
            "over"
        );
        // The closing edge counts for closed paths.
        assert!(pick_path(&[under], p(5.0, 5.0), 0.01).is_some());
    }

    fn triangle() -> MeshDescriptor {
        MeshDescriptor {
            entity_id: "panel".into(),
            revision: 7.into(),
            positions: vec![-1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 0.0, 1.0, 0.0],
            ..Default::default()
        }
    }

    fn down_ray(x: f32, y: f32) -> Ray {
        Ray::new(Vec3::new(x, y, 5.0), Vec3::NEG_Z)
    }

    #[test]
    fn accepts_an_initially_empty_publication() {
        let mut scene = MeshScene::new();
        scene.update(&[]).unwrap();
        assert!(scene.is_empty());
        assert!(scene.bounds(false).is_empty());
        assert_eq!(scene.bounds(false).bounding_sphere(), None);
    }

    #[test]
    fn clears_populated_scenes() {
        let mut scene = MeshScene::new();
        scene.update(&[triangle()]).unwrap();
        assert_eq!(scene.len(), 1);
        scene.update(&[]).unwrap();
        assert!(scene.is_empty());
        assert!(scene.bounds(false).is_empty());
        assert_eq!(scene.pick(&down_ray(0.0, 0.0)), None);
    }

    #[test]
    fn rejects_malformed_positions_indices_normals_transforms_and_duplicate_ids() {
        let bad = [
            MeshDescriptor {
                positions: vec![0.0, 1.0],
                ..triangle()
            },
            MeshDescriptor {
                positions: vec![0.0, 0.0, f32::NAN],
                ..triangle()
            },
            MeshDescriptor {
                indices: Some(MeshIndices::U16(vec![0, 1, 3])),
                ..triangle()
            },
            MeshDescriptor {
                normals: Some(vec![0.0, 0.0, 1.0]),
                ..triangle()
            },
            MeshDescriptor {
                transform: Some(MeshTransform {
                    scale: Some(Vec3::new(1.0, f32::INFINITY, 1.0)),
                    ..Default::default()
                }),
                ..triangle()
            },
            MeshDescriptor {
                instances: Some(vec![MeshTransform {
                    position: Some(Vec3::new(0.0, 0.0, f32::NAN)),
                    ..Default::default()
                }]),
                ..triangle()
            },
            MeshDescriptor {
                entity_id: String::new(),
                ..triangle()
            },
            MeshDescriptor {
                revision: f64::INFINITY.into(),
                ..triangle()
            },
            MeshDescriptor {
                indices: Some(MeshIndices::U32(vec![])),
                ..triangle()
            },
            MeshDescriptor {
                positions: vec![0.0; 12],
                ..triangle()
            },
            MeshDescriptor {
                opacity: Some(1.5),
                ..triangle()
            },
            MeshDescriptor {
                color: Some(MeshColor::Rgb(0x1000000)),
                ..triangle()
            },
        ];
        for mesh in &bad {
            assert!(validate_mesh(mesh).is_err(), "{mesh:?}");
        }
        assert!(
            validate_mesh(&MeshDescriptor {
                positions: vec![0.0; 12],
                indices: Some(MeshIndices::U16(vec![0, 1, 3])),
                ..triangle()
            })
            .is_ok()
        );
        let mut scene = MeshScene::new();
        assert!(scene.update(&[triangle(), triangle()]).is_err());
        assert!(scene.is_empty());
    }

    #[test]
    fn rejects_malformed_uvs_and_alpha_test() {
        assert!(
            validate_mesh(&MeshDescriptor {
                uvs: Some(vec![0.0, 0.0]),
                ..triangle()
            })
            .is_err()
        );
        assert!(
            validate_mesh(&MeshDescriptor {
                uvs: Some(vec![0.0, 0.0, 1.0, f32::NAN, 0.5, 1.0]),
                ..triangle()
            })
            .is_err()
        );
        assert!(
            validate_mesh(&MeshDescriptor {
                alpha_test: Some(1.5),
                ..triangle()
            })
            .is_err()
        );
        assert!(
            validate_mesh(&MeshDescriptor {
                uvs: Some(vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0]),
                alpha_test: Some(0.5),
                ..triangle()
            })
            .is_ok()
        );
    }

    #[test]
    fn retains_meshes_through_selection_changes() {
        let mut scene = MeshScene::new();
        scene.update(&[triangle()]).unwrap();
        scene.set_selection(&["panel"]);
        assert!(scene.is_selected("panel"));
        assert_eq!(scene.len(), 1);
        scene
            .update(&[MeshDescriptor {
                revision: 8.into(),
                ..triangle()
            }])
            .unwrap();
        assert!(scene.is_selected("panel"), "selection survives publication");
        scene.set_selection::<&str>(&[]);
        assert!(!scene.is_selected("panel"));
    }

    #[test]
    fn composes_instance_transforms_like_three() {
        let mut scene = MeshScene::new();
        let instances = vec![
            MeshTransform {
                position: Some(Vec3::new(1.0, 2.0, 3.0)),
                rotation: Some(Vec3::new(0.0, PI / 2.0, 0.0)),
                scale: Some(Vec3::new(2.0, 3.0, 4.0)),
            },
            MeshTransform {
                position: Some(Vec3::new(-1.0, 0.0, 0.0)),
                ..Default::default()
            },
        ];
        scene
            .update(&[MeshDescriptor {
                instances: Some(instances),
                ..triangle()
            }])
            .unwrap();
        let matrices = scene.world_matrices("panel").unwrap();
        assert_eq!(matrices.len(), 2);
        let m = matrices[0].to_cols_array();
        let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(close(m[12], 1.0) && close(m[13], 2.0) && close(m[14], 3.0));
        assert!(close(m[0], 0.0) && close(m[5], 3.0) && close(m[10], 0.0));
        scene
            .update(&[MeshDescriptor {
                instances: Some(vec![MeshTransform {
                    position: Some(Vec3::new(4.0, 0.0, 0.0)),
                    ..Default::default()
                }]),
                ..triangle()
            }])
            .unwrap();
        assert_eq!(scene.world_matrices("panel").unwrap().len(), 1);
        scene
            .update(&[MeshDescriptor {
                instances: Some(vec![]),
                ..triangle()
            }])
            .unwrap();
        assert!(scene.world_matrices("panel").unwrap().is_empty());
        assert!(scene.bounds(false).is_empty());
        assert_eq!(scene.pick(&down_ray(0.0, 0.0)), None);
    }

    #[test]
    fn euler_xyz_matches_rx_ry_rz() {
        let r = Vec3::new(0.3, -1.1, 2.0);
        let expected =
            Mat4::from_rotation_x(r.x) * Mat4::from_rotation_y(r.y) * Mat4::from_rotation_z(r.z);
        let actual = MeshTransform {
            rotation: Some(r),
            ..Default::default()
        }
        .matrix();
        assert!(actual.abs_diff_eq(expected, 1e-6));
    }

    #[test]
    fn preserves_the_old_scene_if_any_replacement_input_is_invalid() {
        let mut scene = MeshScene::new();
        scene.update(&[triangle()]).unwrap();
        assert!(
            scene
                .update(&[MeshDescriptor {
                    positions: vec![f32::NAN],
                    ..triangle()
                }])
                .is_err()
        );
        assert_eq!(scene.entity_ids().collect::<Vec<_>>(), ["panel"]);
        assert_eq!(
            scene.pick(&down_ray(0.0, 0.0)).unwrap().revision,
            Revision::Number(7.0)
        );
    }

    #[test]
    fn resolves_published_entities_by_id() {
        let mut scene = MeshScene::new();
        scene
            .update(&[
                triangle(),
                MeshDescriptor {
                    entity_id: "other".into(),
                    ..triangle()
                },
            ])
            .unwrap();
        assert!(scene.contains("panel") && scene.contains("other") && !scene.contains("missing"));
        scene
            .update(&[MeshDescriptor {
                revision: 8.into(),
                ..triangle()
            }])
            .unwrap();
        assert!(scene.contains("panel") && !scene.contains("other"));
    }

    #[test]
    fn raycasts_the_presented_entity_revision_and_excludes_hidden_meshes() {
        let mut scene = MeshScene::new();
        scene.update(&[triangle()]).unwrap();
        let ray = down_ray(0.0, 0.0);
        let hit = scene.pick(&ray).unwrap();
        assert_eq!(
            hit,
            Pick3D {
                entity_id: "panel".into(),
                revision: 7.into(),
                point: Vec3::ZERO,
                face_index: Some(0)
            }
        );
        scene
            .update(&[MeshDescriptor {
                revision: 8.into(),
                visible: false,
                ..triangle()
            }])
            .unwrap();
        assert_eq!(scene.pick(&ray), None);
    }

    #[test]
    fn picks_the_nearest_hit_with_face_index_through_transforms_and_instances() {
        let quad = MeshDescriptor {
            entity_id: "quad".into(),
            revision: "r1".into(),
            positions: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0],
            indices: Some(MeshIndices::U16(vec![0, 1, 2, 0, 2, 3])),
            transform: Some(MeshTransform {
                position: Some(Vec3::new(0.0, 0.0, 1.0)),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut scene = MeshScene::new();
        scene.update(&[triangle(), quad.clone()]).unwrap();
        // Quad at z = 1 is in front of the triangle at z = 0.
        let hit = scene.pick(&down_ray(0.25, 0.75)).unwrap();
        assert_eq!((hit.entity_id.as_str(), hit.face_index), ("quad", Some(1)));
        assert!(hit.point.abs_diff_eq(Vec3::new(0.25, 0.75, 1.0), 1e-6));
        let hit = scene.pick(&down_ray(0.75, 0.25)).unwrap();
        assert_eq!(hit.face_index, Some(0));
        // From behind, the triangle is nearer; double-sided faces still hit.
        let back = Ray::new(Vec3::new(0.0, 0.0, -5.0), Vec3::Z);
        assert_eq!(scene.pick(&back).unwrap().entity_id, "panel");

        let instanced = MeshDescriptor {
            instances: Some(vec![
                MeshTransform {
                    position: Some(Vec3::new(10.0, 0.0, 0.0)),
                    ..Default::default()
                },
                MeshTransform {
                    position: Some(Vec3::new(20.0, 0.0, 0.0)),
                    scale: Some(Vec3::splat(2.0)),
                    ..Default::default()
                },
            ]),
            ..quad
        };
        scene.update(&[instanced]).unwrap();
        assert_eq!(scene.pick(&down_ray(0.5, 0.5)), None);
        let hit = scene.pick(&down_ray(10.5, 0.2)).unwrap();
        assert!(hit.point.abs_diff_eq(Vec3::new(10.5, 0.2, 1.0), 1e-5));
        let hit = scene.pick(&down_ray(21.5, 1.8)).unwrap();
        assert_eq!(hit.face_index, Some(1));
        assert!(hit.point.abs_diff_eq(Vec3::new(21.5, 1.8, 1.0), 1e-5));
    }

    #[test]
    fn bounds_include_transforms_instances_and_selection() {
        let mut scene = MeshScene::new();
        let moved = MeshDescriptor {
            entity_id: "moved".into(),
            transform: Some(MeshTransform {
                position: Some(Vec3::new(10.0, 0.0, 0.0)),
                rotation: Some(Vec3::new(0.0, 0.0, PI / 2.0)),
                scale: None,
            }),
            ..triangle()
        };
        let instanced = MeshDescriptor {
            entity_id: "instanced".into(),
            instances: Some(vec![
                MeshTransform {
                    position: Some(Vec3::new(0.0, -10.0, 0.0)),
                    ..Default::default()
                },
                MeshTransform {
                    scale: Some(Vec3::splat(3.0)),
                    ..Default::default()
                },
            ]),
            ..triangle()
        };
        let hidden = MeshDescriptor {
            entity_id: "hidden".into(),
            visible: false,
            transform: Some(MeshTransform {
                position: Some(Vec3::splat(100.0)),
                ..Default::default()
            }),
            ..triangle()
        };
        scene
            .update(&[triangle(), moved, instanced, hidden])
            .unwrap();
        let all = scene.bounds(false);
        assert!(
            all.min.abs_diff_eq(Vec3::new(-3.0, -11.0, 0.0), 1e-5),
            "{all:?}"
        );
        assert!(
            all.max.abs_diff_eq(Vec3::new(11.0, 3.0, 0.0), 1e-5),
            "{all:?}"
        );
        assert!(scene.bounds(true).is_empty());
        scene.set_selection(&["moved"]);
        let selected = scene.bounds(true);
        assert!(
            selected.min.abs_diff_eq(Vec3::new(9.0, -1.0, 0.0), 1e-5),
            "{selected:?}"
        );
        assert!(
            selected.max.abs_diff_eq(Vec3::new(11.0, 1.0, 0.0), 1e-5),
            "{selected:?}"
        );
        let sphere = selected.bounding_sphere().unwrap();
        assert!(sphere.center.abs_diff_eq(Vec3::new(10.0, 0.0, 0.0), 1e-5));
        assert!((sphere.radius - 2f32.sqrt()).abs() < 1e-5);
    }

    #[test]
    fn intersect_triangle_matches_three_edge_rules() {
        let (a, b, c) = (Vec3::ZERO, Vec3::X, Vec3::Y);
        let ray = Ray::new(Vec3::new(0.25, 0.25, 1.0), Vec3::NEG_Z);
        assert_eq!(intersect_triangle(&ray, a, b, c, false), Some(1.0));
        // Front face is counter-clockwise seen from +Z; looking at it from +Z
        // means direction · normal < 0, so culling keeps it.
        assert_eq!(intersect_triangle(&ray, a, b, c, true), Some(1.0));
        assert_eq!(intersect_triangle(&ray, a, c, b, true), None);
        assert_eq!(intersect_triangle(&ray, a, c, b, false), Some(1.0));
        // Behind the origin and parallel rays miss.
        assert_eq!(
            intersect_triangle(
                &Ray::new(Vec3::new(0.25, 0.25, 1.0), Vec3::Z),
                a,
                b,
                c,
                false
            ),
            None
        );
        assert_eq!(
            intersect_triangle(
                &Ray::new(Vec3::new(0.25, 0.25, 1.0), Vec3::X),
                a,
                b,
                c,
                false
            ),
            None
        );
        assert_eq!(
            intersect_triangle(
                &Ray::new(Vec3::new(0.75, 0.75, 1.0), Vec3::NEG_Z),
                a,
                b,
                c,
                false
            ),
            None
        );
    }
}
