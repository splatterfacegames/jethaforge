//! Generic affine composition and oriented frame construction.
use crate::transform::{affine, affine_orientation, matrix_product};
use crate::types::*;
use crate::validate::check_profile;

#[derive(Debug, Clone, PartialEq)]
/// Right-handed orthonormal column basis and original translation. Values are
/// checked Float64 results, not rigorous error bounds on an exact input frame.
pub struct Frame {
    pub matrix: Mat4,
    /// Sine between the normalized Y direction and X hint before projection.
    pub transverse_sine: f64,
}

#[derive(Debug, Clone, PartialEq)]
/// Segment frame plus checked Float64 geometric metadata. Length and minimum
/// triangle altitude use the input point units; they are not physical-error
/// certificates, anatomical measurements, or a rig-readiness verdict.
pub struct SegmentFrame {
    pub matrix: Mat4,
    pub length: f64,
    pub plane_altitude: f64,
    pub transverse_sine: f64,
}

/// Checked column-major product `a*b`, acting on column vectors (apply `b`
/// first). Finite affine singular matrices are admitted, as in current skin
/// poses. This does not claim invertibility or bound coefficient roundoff.
/// Uses the skinning multiplication kernel and its actual meter: two input
/// admissions plus one product. Nonfinite intermediates/results are refused.
pub fn compose_affine_counted(
    a: &Mat4,
    b: &Mat4,
    profile: &MeshProfile,
) -> MeshResult<Counted<Mat4>> {
    check_profile(profile)?;
    let mut work = Work::new(profile.max_work);
    for matrix in [a, b] {
        work.take(1)?;
        affine(matrix)?;
    }
    let value = matrix_product(a, b, &mut work)?;
    Ok(work.counted(value))
}

/// Construct a right-handed column-major frame at `origin`. Its +Y column
/// aligns with `y_direction`; +X is the normalized projection of `x_hint` onto
/// the plane perpendicular to Y, and Z is X cross Y. The hint's sign is retained.
/// Direction magnitudes are arbitrary, including subnormal and very large
/// finite values. No positional threshold or fallback axis changes them.
///
/// The transverse sine must exceed `max(relative_tolerance,128*EPSILON)`.
/// Zero, unresolved near-parallel, nonfinite, or unrepresentable cases fail.
pub fn frame_from_y_x_counted(
    origin: Vec3,
    y_direction: Vec3,
    x_hint: Vec3,
    profile: &MeshProfile,
) -> MeshResult<Counted<Frame>> {
    check_profile(profile)?;
    let mut work = Work::new(profile.max_work);
    admit(&[origin, y_direction, x_hint], &mut work)?;
    let value = frame(origin, y_direction, x_hint, profile, &mut work)?;
    Ok(work.counted(value))
}

/// Frame with +Y from `head` to `tail` and X hint from the ordered plane normal
/// `(plane[1]-plane[0]) cross (plane[2]-plane[0])`. The normal is orthogonalized;
/// no perpendicularity, chain connectivity, or application convention is assumed.
/// Swapping two plane points reverses X and Z while preserving Y.
///
/// Segment length and the plane triangle's minimum altitude must exceed
/// `position_tolerance + relative_tolerance * five_point_bbox_diagonal`.
/// This threshold is independent of world-origin distance. Plane and frame
/// angular conditioning also obey the direction API's transverse-sine floor.
/// A single actual meter covers admission, geometry, and frame construction.
pub fn segment_frame_counted(
    head: Vec3,
    tail: Vec3,
    plane: [Vec3; 3],
    profile: &MeshProfile,
) -> MeshResult<Counted<SegmentFrame>> {
    check_profile(profile)?;
    let mut work = Work::new(profile.max_work);
    let points = [head, tail, plane[0], plane[1], plane[2]];
    admit(&points, &mut work)?;
    work.take(1)?;
    let low =
        std::array::from_fn(|axis| points.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min));
    let high = std::array::from_fn(|axis| {
        points
            .iter()
            .map(|p| p[axis])
            .fold(f64::NEG_INFINITY, f64::max)
    });
    let extent = magnitude(difference(high, low, &mut work)?, &mut work)?;
    let tolerance = profile.position_tolerance + profile.relative_tolerance * extent;
    if !tolerance.is_finite() {
        return Err(error(
            "numeric_range",
            None,
            "frame threshold exceeds finite arithmetic",
        ));
    }
    let direction = difference(tail, head, &mut work)?;
    let length = magnitude(direction, &mut work)?;
    if length <= tolerance {
        return Err(error(
            "degenerate_segment",
            None,
            "segment length is at or below input extent tolerance",
        ));
    }
    let a = difference(plane[1], plane[0], &mut work)?;
    let b = difference(plane[2], plane[0], &mut work)?;
    let opposite = difference(plane[2], plane[1], &mut work)?;
    let la = magnitude(a, &mut work)?;
    let lb = magnitude(b, &mut work)?;
    let longest = la.max(lb).max(magnitude(opposite, &mut work)?);
    if la == 0. || lb == 0. || longest == 0. {
        return Err(error(
            "degenerate_frame_plane",
            None,
            "plane triangle has repeated points",
        ));
    }
    let au = unit(a, &mut work)?;
    let bu = unit(b, &mut work)?;
    let normal = crossed(au, bu, &mut work)?;
    let plane_sine = magnitude(normal, &mut work)?;
    work.take(1)?;
    // |a cross b| / longest is the minimum triangle altitude. Arrange the
    // product so the ratio stays in [1/2,1], avoiding squared world-unit lengths.
    let plane_altitude = la.min(lb) * (la.max(lb) / longest) * plane_sine;
    if !plane_altitude.is_finite() {
        return Err(error(
            "numeric_range",
            None,
            "plane altitude exceeds finite arithmetic",
        ));
    }
    if plane_altitude <= tolerance || plane_sine <= angular_floor(profile) {
        return Err(error(
            "degenerate_frame_plane",
            None,
            "plane altitude or angle is unresolved at the declared tolerance",
        ));
    }
    let f = frame(head, direction, normal, profile, &mut work)?;
    Ok(work.counted(SegmentFrame {
        matrix: f.matrix,
        length,
        plane_altitude,
        transverse_sine: f.transverse_sine,
    }))
}

fn angular_floor(profile: &MeshProfile) -> f64 {
    profile.relative_tolerance.max(128. * f64::EPSILON)
}

fn admit(vectors: &[Vec3], work: &mut Work) -> MeshResult<()> {
    for &vector in vectors {
        work.take(1)?;
        if !finite(vector) {
            return Err(error(
                "nonfinite_frame",
                None,
                "frame points and directions must be finite",
            ));
        }
    }
    Ok(())
}

fn difference(a: Vec3, b: Vec3, work: &mut Work) -> MeshResult<Vec3> {
    work.take(1)?;
    let value = sub(a, b);
    if !finite(value) {
        return Err(error(
            "numeric_range",
            None,
            "frame displacement exceeds finite arithmetic",
        ));
    }
    Ok(value)
}

fn crossed(a: Vec3, b: Vec3, work: &mut Work) -> MeshResult<Vec3> {
    work.take(1)?;
    let value = cross(a, b);
    if !finite(value) {
        return Err(error(
            "numeric_range",
            None,
            "frame cross product exceeds finite arithmetic",
        ));
    }
    Ok(value)
}

fn magnitude(a: Vec3, work: &mut Work) -> MeshResult<f64> {
    work.take(1)?;
    let value = norm(a);
    if !value.is_finite() {
        return Err(error(
            "numeric_range",
            None,
            "frame length exceeds finite arithmetic",
        ));
    }
    Ok(value)
}

fn unit(a: Vec3, work: &mut Work) -> MeshResult<Vec3> {
    work.take(1)?;
    let scale = a.into_iter().fold(0.0_f64, |a, b| a.max(b.abs()));
    if !finite(a) {
        return Err(error("numeric_range", None, "frame direction is nonfinite"));
    }
    if scale == 0. {
        return Err(error(
            "degenerate_frame_direction",
            None,
            "frame direction must be nonzero",
        ));
    }
    let scaled = a.map(|v| v / scale);
    let length = norm(scaled);
    let value = scaled.map(|v| v / length);
    if !finite(value) {
        return Err(error(
            "numeric_range",
            None,
            "frame normalization is not representable",
        ));
    }
    Ok(value)
}

fn frame(
    origin: Vec3,
    y_direction: Vec3,
    x_hint: Vec3,
    profile: &MeshProfile,
    work: &mut Work,
) -> MeshResult<Frame> {
    let y = unit(y_direction, work)?;
    let hint = unit(x_hint, work)?;
    let transverse = crossed(hint, y, work)?;
    let transverse_sine = magnitude(transverse, work)?;
    if transverse_sine <= angular_floor(profile) {
        return Err(error(
            "unresolved_frame_orientation",
            None,
            "X hint is parallel or unresolved relative to Y; no fallback axis",
        ));
    }
    let z = unit(transverse, work)?;
    // Y cross (hint cross Y) is the orthogonal projection of hint onto Y's
    // transverse plane. Crosses avoid subtracting nearly equal parallel vectors.
    let x = unit(crossed(y, z, work)?, work)?;
    let z = unit(crossed(x, y, work)?, work)?;
    work.take(1)?;
    let mut matrix = [0.; 16];
    for (c, axis) in [x, y, z, origin].into_iter().enumerate() {
        matrix[c * 4..c * 4 + 3].copy_from_slice(&axis);
    }
    matrix[15] = 1.;
    let orthonormal = [x, y, z]
        .into_iter()
        .all(|v| (norm(v) - 1.).abs() <= 256. * f64::EPSILON)
        && [dot(x, y), dot(y, z), dot(z, x)]
            .into_iter()
            .all(|v| v.abs() <= 256. * f64::EPSILON);
    if !orthonormal || affine_orientation(&matrix)? <= 0. {
        return Err(error(
            "unresolved_frame_orientation",
            None,
            "constructed frame is not a resolved right-handed orthonormal basis",
        ));
    }
    Ok(Frame {
        matrix,
        transverse_sine,
    })
}
