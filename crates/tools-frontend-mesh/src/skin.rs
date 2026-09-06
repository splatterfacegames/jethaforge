//! Generic CPU position skinning. Attribute conversion and animation are separate stages.
use crate::transform::{affine_orientation, invert_affine_counted};
use crate::types::*;
use crate::validate::check_mesh;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq)]
/// Explicit influence; no top-N truncation or automatic normalization.
pub struct Influence {
    pub joint: u32,
    pub weight: f64,
}
#[derive(Debug, Clone, PartialEq)]
/// `rest_local` is the declared bind pose, relative to `parent` (or rig space).
/// Separate reference/arrangement poses must be supplied as `Pose`, not overwrite it.
pub struct Joint {
    pub id: String,
    pub parent: Option<u32>,
    pub rest_local: Mat4,
}
#[derive(Debug, Clone, PartialEq)]
/// Each inverse bind maps original mesh-local bind coordinates into the matching
/// joint's bind-local coordinates. It includes the mesh-node bind placement:
/// `bind_global[j] * inverse_bind[j]` must share a common mesh-to-rig transform.
/// This is not necessarily `inverse(bind_global[j])`.
pub struct Rig {
    pub joints: Vec<Joint>,
    pub inverse_bind: Vec<Mat4>,
}
#[derive(Debug, Clone, PartialEq)]
/// One complete influence list per source vertex, in exact source array order.
/// Joint indices bind to this exact rig; no stable-identity remapping is inferred.
pub struct Skin {
    pub influences: Vec<Vec<Influence>>,
}
#[derive(Debug, Clone, PartialEq)]
/// Absolute replacement locals in exact rig order (not deltas from bind pose).
/// Morph weights apply to full mesh-local delta arrays before inverse bind/skin.
/// Only finite affine matrices enter this API; quaternion/TRS decoding belongs to
/// a future explicit import/animation adapter.
pub struct Pose {
    pub local: Vec<Mat4>,
    pub morph_weights: Vec<f64>,
}
#[derive(Debug, Clone, PartialEq)]
/// Current frame mappings. Evaluation returns current mesh-local positions using
/// inverse(mesh_to_world) * rig_to_world * joint_global * inverse_bind.
/// All coordinates and translations use the caller's consistent length unit.
pub struct SkinSpace {
    pub rig_to_world: Mat4,
    pub mesh_to_world: Mat4,
}
impl Default for SkinSpace {
    fn default() -> Self {
        Self {
            rig_to_world: IDENTITY,
            mesh_to_world: IDENTITY,
        }
    }
}
const IDENTITY: Mat4 = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];

/// Position-only linear blend skinning with identity current rig/mesh frames.
/// Normals/tangents are absent from Mesh and are not synthesized here.
pub fn evaluate_skin(
    mesh: &Mesh,
    morphs: &[Vec<Vec3>],
    rig: &Rig,
    skin: &Skin,
    pose: &Pose,
    profile: &MeshProfile,
) -> MeshResult<Mesh> {
    evaluate_skin_counted(mesh, morphs, rig, skin, pose, profile).map(|r| r.value)
}
pub fn evaluate_skin_counted(
    mesh: &Mesh,
    morphs: &[Vec<Vec3>],
    rig: &Rig,
    skin: &Skin,
    pose: &Pose,
    profile: &MeshProfile,
) -> MeshResult<Counted<Mesh>> {
    evaluate_skin_in_space_counted(
        mesh,
        morphs,
        rig,
        skin,
        pose,
        &SkinSpace::default(),
        profile,
    )
}
pub fn evaluate_skin_in_space(
    mesh: &Mesh,
    morphs: &[Vec<Vec3>],
    rig: &Rig,
    skin: &Skin,
    pose: &Pose,
    space: &SkinSpace,
    profile: &MeshProfile,
) -> MeshResult<Mesh> {
    evaluate_skin_in_space_counted(mesh, morphs, rig, skin, pose, space, profile).map(|r| r.value)
}
/// Evaluate positions in the current mesh node's local coordinates. The source
/// mesh, morph targets, joints, weights and topology are never repaired or mutated.
/// A success is not a nondegeneracy, orientation or self-intersection verdict.
pub fn evaluate_skin_in_space_counted(
    mesh: &Mesh,
    morphs: &[Vec<Vec3>],
    rig: &Rig,
    skin: &Skin,
    pose: &Pose,
    space: &SkinSpace,
    profile: &MeshProfile,
) -> MeshResult<Counted<Mesh>> {
    let mut work = Work::new(profile.max_work);
    let translation_tolerance = check_mesh(mesh, profile, &mut work)?;
    let count = rig.joints.len();
    if count > u32::MAX as usize {
        return Err(error("size_limit", None, "joint indices exceed u32"));
    }
    for (valid, code) in [
        (rig.inverse_bind.len() == count, "bind_count"),
        (pose.local.len() == count, "pose_count"),
        (skin.influences.len() == mesh.positions.len(), "skin_count"),
        (pose.morph_weights.len() == morphs.len(), "morph_count"),
    ] {
        if !valid {
            return Err(error(
                code,
                None,
                "source arrays must have exact corresponding lengths",
            ));
        }
    }
    // Charge the outer arrays before allocating derived arrays or walking them.
    charge_len(&mut work, count)?;
    charge_len(&mut work, morphs.len())?;
    let mut identities = BTreeSet::new();
    for (i, joint) in rig.joints.iter().enumerate() {
        work.take(1)?;
        charge_len(&mut work, joint.id.len())?;
        let target = Some(i as u64);
        if joint.id.is_empty() {
            return Err(error("empty_joint_id", target, "joint ID cannot be empty"));
        }
        if !identities.insert(joint.id.as_str()) {
            return Err(error(
                "duplicate_joint_id",
                target,
                "joint ID must be unique",
            ));
        }
        if joint.parent.is_some_and(|p| p as usize >= count) {
            return Err(error(
                "invalid_parent_index",
                target,
                "parent is outside the rig",
            ));
        }
        work.take(3)?;
        affine_orientation(&joint.rest_local)?;
        affine_orientation(&rig.inverse_bind[i])?;
        affine(&pose.local[i])?;
    }
    for (target, &weight) in morphs.iter().zip(&pose.morph_weights) {
        work.take(1)?;
        if !weight.is_finite() {
            return Err(error(
                "nonfinite_morph_weight",
                None,
                "all morph weights must be finite",
            ));
        }
        if target.len() != mesh.positions.len() {
            return Err(error(
                "morph_vertex_count",
                None,
                "every morph needs a delta for every source vertex",
            ));
        }
        for (&delta, &id) in target.iter().zip(&mesh.vertex_ids) {
            work.take(1)?;
            if !finite(delta) {
                return Err(error(
                    "nonfinite_morph",
                    Some(id),
                    "every morph delta must be finite, including inactive targets",
                ));
            }
        }
    }
    for (influences, &id) in skin.influences.iter().zip(&mesh.vertex_ids) {
        work.take(1)?;
        let mut joints = BTreeSet::new();
        let mut sum = 0.;
        for influence in influences {
            work.take(1)?;
            if influence.joint as usize >= count {
                return Err(error(
                    "invalid_joint_index",
                    Some(id),
                    "influence references a missing joint",
                ));
            }
            if !joints.insert(influence.joint) {
                return Err(error(
                    "duplicate_influence",
                    Some(id),
                    "a vertex may reference each joint only once",
                ));
            }
            if !influence.weight.is_finite() || influence.weight < 0. || influence.weight > 1. {
                return Err(error(
                    "invalid_skin_weights",
                    Some(id),
                    "skin weights must be finite and in [0,1]",
                ));
            }
            sum += influence.weight;
        }
        // Absolute dimensionless Float64 encoding tolerance; no geometry tolerance
        // changes influence normalization. The supplied weights are used unchanged.
        if influences.is_empty() || (sum - 1.).abs() > 32. * f64::EPSILON {
            return Err(error(
                "invalid_skin_weights",
                Some(id),
                "complete weights must sum to one within 32 Float64 epsilons; no normalization applied",
            ));
        }
    }
    work.take(1)?;
    affine_orientation(&space.rig_to_world)?;
    let mut remaining = profile.clone();
    remaining.max_work = work.remaining();
    let mesh_inverse = invert_affine_counted(&space.mesh_to_world, &remaining)?;
    work.take(mesh_inverse.work_used)?;
    let to_mesh = matrix_product(&mesh_inverse.value, &space.rig_to_world, &mut work)?;
    let mut state = vec![0u8; count];
    let mut globals = vec![IDENTITY; count];
    let mut bind_globals = vec![[Interval::exact(0.); 16]; count];
    let mut bind_values = vec![IDENTITY; count];
    let mut common_bind: Option<[Interval; 16]> = None;
    // Iterative traversal admits arbitrary storage order without risking stack
    // overflow on deep hierarchies. Each joint enters and leaves the stack once.
    for start in 0..count {
        work.take(1)?;
        if state[start] == 2 {
            continue;
        }
        let mut stack = Vec::new();
        let mut next = Some(start);
        while let Some(i) = next {
            work.take(1)?;
            if state[i] == 2 {
                break;
            }
            if state[i] == 1 {
                return Err(error(
                    "joint_cycle",
                    Some(i as u64),
                    "joint hierarchy contains a cycle",
                ));
            }
            state[i] = 1;
            stack.push(i);
            next = rig.joints[i].parent.map(|v| v as usize);
        }
        while let Some(i) = stack.pop() {
            work.take(1)?;
            if let Some(parent) = rig.joints[i].parent {
                globals[i] = matrix_product(&globals[parent as usize], &pose.local[i], &mut work)?;
                bind_values[i] = matrix_product(
                    &bind_values[parent as usize],
                    &rig.joints[i].rest_local,
                    &mut work,
                )?;
                bind_globals[i] = interval_product(
                    &bind_globals[parent as usize],
                    &rig.joints[i].rest_local.map(Interval::exact),
                    &mut work,
                )?;
            } else {
                globals[i] = pose.local[i];
                bind_values[i] = rig.joints[i].rest_local;
                bind_globals[i] = rig.joints[i].rest_local.map(Interval::exact);
            }
            work.take(1)?;
            affine_orientation(&bind_values[i])?;
            let bind_value = matrix_product(&bind_values[i], &rig.inverse_bind[i], &mut work)?;
            work.take(1)?;
            affine_orientation(&bind_value)?;
            let bind = interval_product(
                &bind_globals[i],
                &rig.inverse_bind[i].map(Interval::exact),
                &mut work,
            )?;
            if let Some(reference) = common_bind {
                check_bind(
                    &reference,
                    &bind,
                    translation_tolerance,
                    profile.relative_tolerance,
                    i as u64,
                )?;
            } else {
                common_bind = Some(bind);
            }
            state[i] = 2;
        }
    }
    let mut matrices = Vec::with_capacity(count);
    for (global, bind) in globals.iter().zip(&rig.inverse_bind) {
        work.take(1)?;
        let in_rig = matrix_product(global, bind, &mut work)?;
        matrices.push(matrix_product(&to_mesh, &in_rig, &mut work)?);
    }
    let mut positions = Vec::with_capacity(mesh.positions.len());
    for (i, &source) in mesh.positions.iter().enumerate() {
        work.take(1)?;
        let mut morphed = source;
        for (target, &weight) in morphs.iter().zip(&pose.morph_weights) {
            work.take(1)?;
            for (coordinate, delta) in morphed.iter_mut().zip(target[i]) {
                *coordinate += delta * weight;
            }
            if !finite(morphed) {
                return Err(error(
                    "numeric_range",
                    Some(mesh.vertex_ids[i]),
                    "morph accumulation exceeds finite arithmetic",
                ));
            }
        }
        let mut result = [0.; 3];
        for influence in &skin.influences[i] {
            work.take(1)?;
            if influence.weight == 0. {
                continue;
            }
            let m = &matrices[influence.joint as usize];
            for axis in 0..3 {
                let value = m[axis] * morphed[0]
                    + m[4 + axis] * morphed[1]
                    + m[8 + axis] * morphed[2]
                    + m[12 + axis];
                result[axis] += influence.weight * value;
            }
            if !finite(result) {
                return Err(error(
                    "numeric_range",
                    Some(mesh.vertex_ids[i]),
                    "skin accumulation exceeds finite arithmetic",
                ));
            }
        }
        positions.push(result);
    }
    charge_len(&mut work, mesh.triangles.len())?;
    Ok(work.counted(Mesh {
        positions,
        triangles: mesh.triangles.clone(),
        vertex_ids: mesh.vertex_ids.clone(),
        face_ids: mesh.face_ids.clone(),
    }))
}

fn charge_len(work: &mut Work, len: usize) -> MeshResult<()> {
    work.take(u64::try_from(len).map_err(|_| {
        error(
            "size_limit",
            None,
            "collection length exceeds work representation",
        )
    })?)
}
fn affine(matrix: &Mat4) -> MeshResult<()> {
    if !matrix.iter().all(|v| v.is_finite()) {
        return Err(error("nonfinite_transform", None, "matrix must be finite"));
    }
    if matrix[3] != 0. || matrix[7] != 0. || matrix[11] != 0. || matrix[15] != 1. {
        return Err(error(
            "non_affine_transform",
            None,
            "last row must be exactly [0,0,0,1]",
        ));
    }
    Ok(())
}
fn matrix_product(a: &Mat4, b: &Mat4, work: &mut Work) -> MeshResult<Mat4> {
    work.take(1)?;
    let mut result = [0.; 16];
    for c in 0..4 {
        for r in 0..3 {
            result[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    result[15] = 1.;
    affine(&result)?;
    Ok(result)
}

// Enclosures for bind coherence only; output positions are ordinary checked
// Float64 LBS, not an interval-certified deformed surface. Directed one-ULP
// rounding follows every finite nontrivial operation; exact 0/1 identities are
// retained to avoid manufacturing uncertainty in sparse identity matrices.
#[derive(Clone, Copy)]
struct Interval {
    low: f64,
    high: f64,
}
impl Interval {
    const fn exact(x: f64) -> Self {
        Self { low: x, high: x }
    }
    fn zero(self) -> bool {
        self.low == 0. && self.high == 0.
    }
    fn one(self) -> bool {
        self.low == 1. && self.high == 1.
    }
    fn add(self, other: Self) -> MeshResult<Self> {
        if self.zero() {
            return Ok(other);
        }
        if other.zero() {
            return Ok(self);
        }
        Self::checked(down(self.low + other.low), up(self.high + other.high))
    }
    fn multiply(self, other: Self) -> MeshResult<Self> {
        if self.zero() || other.zero() {
            return Ok(Self::exact(0.));
        }
        if self.one() {
            return Ok(other);
        }
        if other.one() {
            return Ok(self);
        }
        let products = [
            self.low * other.low,
            self.low * other.high,
            self.high * other.low,
            self.high * other.high,
        ];
        if !products.iter().all(|x| x.is_finite()) {
            return Err(error(
                "numeric_range",
                None,
                "bind product is not representable",
            ));
        }
        Self::checked(
            down(products.into_iter().fold(f64::INFINITY, f64::min)),
            up(products.into_iter().fold(f64::NEG_INFINITY, f64::max)),
        )
    }
    fn checked(low: f64, high: f64) -> MeshResult<Self> {
        if !low.is_finite() || !high.is_finite() {
            Err(error(
                "numeric_range",
                None,
                "bind roundoff enclosure is not finite",
            ))
        } else {
            Ok(Self { low, high })
        }
    }
}
fn up(x: f64) -> f64 {
    if x == f64::INFINITY {
        x
    } else if x == 0. {
        f64::from_bits(1)
    } else if x > 0. {
        f64::from_bits(x.to_bits() + 1)
    } else {
        f64::from_bits(x.to_bits() - 1)
    }
}
fn down(x: f64) -> f64 {
    -up(-x)
}
fn interval_product(
    a: &[Interval; 16],
    b: &[Interval; 16],
    work: &mut Work,
) -> MeshResult<[Interval; 16]> {
    work.take(1)?;
    let mut result = [Interval::exact(0.); 16];
    for c in 0..4 {
        for r in 0..3 {
            for k in 0..4 {
                result[c * 4 + r] = result[c * 4 + r].add(a[k * 4 + r].multiply(b[c * 4 + k])?)?;
            }
        }
    }
    result[15] = Interval::exact(1.);
    Ok(result)
}
fn check_bind(
    reference: &[Interval; 16],
    actual: &[Interval; 16],
    translation_tolerance: f64,
    relative_tolerance: f64,
    id: u64,
) -> MeshResult<()> {
    for c in 0..4 {
        for r in 0..3 {
            let a = reference[c * 4 + r];
            let b = actual[c * 4 + r];
            // Basis entries are dimensionless; translation entries use the admitted
            // mesh's absolute + relative extent tolerance, never world-origin size.
            let tolerance = if c == 3 {
                translation_tolerance
            } else {
                relative_tolerance
                    * a.low
                        .abs()
                        .max(a.high.abs())
                        .max(b.low.abs())
                        .max(b.high.abs())
                        .max(1.)
            };
            let distance = |x: f64, y: f64| if x == y { 0. } else { up((x - y).abs()) };
            let upper = distance(a.low, b.high).max(distance(a.high, b.low));
            if upper > tolerance {
                let lower = (a.low - b.high).max(b.low - a.high).max(0.);
                let code = if lower > tolerance {
                    "inconsistent_bind"
                } else {
                    "unresolved_bind"
                };
                return Err(error(
                    code,
                    Some(id),
                    "bind globals times inverse binds must share one common mesh-to-rig transform within the declared coefficient tolerances, including roundoff enclosures",
                ));
            }
        }
    }
    Ok(())
}
