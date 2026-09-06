use crate::types::*;
use crate::validate::{check_mesh, check_profile, degenerate};

// Shared finite-affine admission and checked multiplication. Extracted from
// skinning without changing its arithmetic, accepted singular poses, or meter.
pub(crate) fn affine(matrix: &Mat4) -> MeshResult<()> {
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
pub(crate) fn matrix_product(a: &Mat4, b: &Mat4, work: &mut Work) -> MeshResult<Mat4> {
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

pub fn transform_mesh(mesh: &Mesh, matrix: &Mat4, profile: &MeshProfile) -> MeshResult<Mesh> {
    transform_mesh_counted(mesh, matrix, profile).map(|result| result.value)
}

pub(crate) fn affine_orientation(matrix: &Mat4) -> MeshResult<f64> {
    if !matrix.iter().all(|v| v.is_finite()) {
        return Err(error("nonfinite_transform", None, "matrix must be finite"));
    }
    if matrix[3] != 0.0 || matrix[7] != 0.0 || matrix[11] != 0.0 || matrix[15] != 1.0 {
        return Err(error(
            "non_affine_transform",
            None,
            "last row must be exactly [0,0,0,1]",
        ));
    }
    let columns = [
        [matrix[0], matrix[1], matrix[2]],
        [matrix[4], matrix[5], matrix[6]],
        [matrix[8], matrix[9], matrix[10]],
    ];
    let scales = columns.map(|column| column.into_iter().fold(0.0_f64, |a, b| a.max(b.abs())));
    if scales.contains(&0.0) {
        return Err(error(
            "singular_transform",
            None,
            "affine basis has a zero column",
        ));
    }
    let unit_columns: [Vec3; 3] = std::array::from_fn(|i| {
        let scaled = columns[i].map(|v| v / scales[i]);
        let length = norm(scaled);
        scaled.map(|v| v / length)
    });
    let determinant = dot(unit_columns[0], cross(unit_columns[1], unit_columns[2]));
    if !determinant.is_finite() || determinant.abs() <= 32.0 * f64::EPSILON {
        return Err(error(
            "singular_transform",
            None,
            "basis is singular or numerically unresolved",
        ));
    }
    Ok(determinant)
}

/// Transform with the exact consumed work from the same meter that enforces the
/// limit. Failed transformations return an error rather than a partial result.
pub fn transform_mesh_counted(
    mesh: &Mesh,
    matrix: &Mat4,
    profile: &MeshProfile,
) -> MeshResult<Counted<Mesh>> {
    let mut work = Work::new(profile.max_work);
    check_mesh(mesh, profile, &mut work)?;
    let orientation = affine_orientation(matrix)?;
    let mut transformed = mesh.clone();
    for (i, p) in transformed.positions.iter_mut().enumerate() {
        work.take(1)?;
        *p = [
            matrix[0] * p[0] + matrix[4] * p[1] + matrix[8] * p[2] + matrix[12],
            matrix[1] * p[0] + matrix[5] * p[1] + matrix[9] * p[2] + matrix[13],
            matrix[2] * p[0] + matrix[6] * p[1] + matrix[10] * p[2] + matrix[14],
        ];
        if !finite(*p) {
            return Err(error(
                "numeric_range",
                Some(mesh.vertex_ids[i]),
                "transformed position is not finite",
            ));
        }
    }
    if orientation < 0.0 {
        for triangle in &mut transformed.triangles {
            work.take(1)?;
            triangle.swap(1, 2);
        }
    }
    Ok(work.counted(transformed))
}

pub(crate) fn face_index(mesh: &Mesh, id: u64, work: &mut Work) -> MeshResult<usize> {
    for (i, &candidate) in mesh.face_ids.iter().enumerate() {
        work.take(1)?;
        if candidate == id {
            return Ok(i);
        }
    }
    Err(error(
        "missing_face",
        Some(id),
        "anchor face ID does not exist",
    ))
}
pub(crate) fn canonical_corners(mesh: &Mesh, face: usize) -> [usize; 3] {
    let mut corners = [0, 1, 2];
    corners.sort_by_key(|&c| mesh.vertex_ids[mesh.triangles[face][c] as usize]);
    corners
}
pub(crate) fn check_weights(weights: [f64; 3], _profile: &MeshProfile, id: u64) -> MeshResult<()> {
    if !weights
        .iter()
        .all(|v| v.is_finite() && *v >= 0.0 && *v <= 1.0)
        || (weights.iter().sum::<f64>() - 1.0).abs() > 32.0 * f64::EPSILON
    {
        return Err(error(
            "invalid_barycentric",
            Some(id),
            "weights must be finite, nonnegative and sum to one; no normalization applied",
        ));
    }
    Ok(())
}
pub(crate) fn from_corner_weights(mesh: &Mesh, face: usize, weights: [f64; 3]) -> SurfaceAnchor {
    let corners = canonical_corners(mesh, face);
    SurfaceAnchor {
        face_id: mesh.face_ids[face],
        barycentric: corners.map(|c| weights[c]),
    }
}

pub fn evaluate_anchor(
    mesh: &Mesh,
    anchor: &SurfaceAnchor,
    profile: &MeshProfile,
) -> MeshResult<Vec3> {
    let mut work = Work::new(profile.max_work);
    let (face, weights) = resolve_anchor(mesh, anchor, profile, &mut work)?;
    work.take(3)?;
    interpolate_triangle(
        mesh.triangles[face].map(|v| mesh.positions[v as usize]),
        weights,
    )
}

pub fn anchor_from_triangle_weights(
    mesh: &Mesh,
    face_id: u64,
    weights: [f64; 3],
    profile: &MeshProfile,
) -> MeshResult<SurfaceAnchor> {
    let mut work = Work::new(profile.max_work);
    let tolerance = check_mesh(mesh, profile, &mut work)?;
    check_weights(weights, profile, face_id)?;
    let face = face_index(mesh, face_id, &mut work)?;
    check_anchor_face(mesh, face, tolerance, &mut work)?;
    Ok(from_corner_weights(mesh, face, weights))
}

pub fn anchor_triangle_weights(
    mesh: &Mesh,
    anchor: &SurfaceAnchor,
    profile: &MeshProfile,
) -> MeshResult<[f64; 3]> {
    resolve_anchor(mesh, anchor, profile, &mut Work::new(profile.max_work))
        .map(|(_, weights)| weights)
}
fn resolve_anchor(
    mesh: &Mesh,
    anchor: &SurfaceAnchor,
    profile: &MeshProfile,
    work: &mut Work,
) -> MeshResult<(usize, [f64; 3])> {
    let tolerance = check_mesh(mesh, profile, work)?;
    check_weights(anchor.barycentric, profile, anchor.face_id)?;
    let face = face_index(mesh, anchor.face_id, work)?;
    let corners = canonical_corners(mesh, face);
    check_anchor_face(mesh, face, tolerance, work)?;
    let mut weights = [0.0; 3];
    for i in 0..3 {
        weights[corners[i]] = anchor.barycentric[i];
    }
    Ok((face, weights))
}

fn check_anchor_face(mesh: &Mesh, face: usize, tolerance: f64, work: &mut Work) -> MeshResult<()> {
    work.take(1)?;
    if degenerate(
        mesh.triangles[face].map(|v| mesh.positions[v as usize]),
        tolerance,
    ) {
        return Err(error(
            "degenerate_anchor_face",
            Some(mesh.face_ids[face]),
            "anchor support triangle altitude is at or below mesh tolerance",
        ));
    }
    Ok(())
}

/// Invert an affine matrix using scaled partial pivoting. Ill-conditioned or
/// unrepresentable inverses fail explicitly; no pseudoinverse is substituted.
pub fn invert_affine(matrix: &Mat4, profile: &MeshProfile) -> MeshResult<Mat4> {
    invert_affine_counted(matrix, profile).map(|result| result.value)
}

/// Inverse using the existing elimination meter, for bounded composed operations.
pub fn invert_affine_counted(matrix: &Mat4, profile: &MeshProfile) -> MeshResult<Counted<Mat4>> {
    check_profile(profile)?;
    affine_orientation(matrix)?;
    let mut work = Work::new(profile.max_work);
    let mut rows = [[0.0; 6]; 3];
    for r in 0..3 {
        for c in 0..3 {
            rows[r][c] = matrix[c * 4 + r];
        }
        rows[r][r + 3] = 1.0;
    }
    for c in 0..3 {
        work.take(1)?;
        let pivot = (c..3)
            .max_by(|&a, &b| {
                let sa = rows[a][..3].iter().fold(0.0_f64, |v, x| v.max(x.abs()));
                let sb = rows[b][..3].iter().fold(0.0_f64, |v, x| v.max(x.abs()));
                (rows[a][c].abs() / sa).total_cmp(&(rows[b][c].abs() / sb))
            })
            .expect("nonempty pivots");
        rows.swap(c, pivot);
        let value = rows[c][c];
        if value == 0.0 {
            return Err(error("singular_transform", None, "zero elimination pivot"));
        }
        for v in &mut rows[c] {
            *v /= value;
        }
        let pivot_row = rows[c];
        for (r, row) in rows.iter_mut().enumerate() {
            if r != c {
                let factor = row[c];
                for (value, pivot) in row.iter_mut().zip(pivot_row) {
                    *value -= factor * pivot;
                }
            }
        }
    }
    let mut result = [0.0; 16];
    result[15] = 1.0;
    for r in 0..3 {
        for c in 0..3 {
            result[c * 4 + r] = rows[r][c + 3];
        }
        result[12 + r] =
            -(rows[r][3] * matrix[12] + rows[r][4] * matrix[13] + rows[r][5] * matrix[14]);
    }
    if !result.iter().all(|v| v.is_finite()) {
        return Err(error(
            "numeric_range",
            None,
            "inverse exceeds finite arithmetic",
        ));
    }
    Ok(work.counted(result))
}
