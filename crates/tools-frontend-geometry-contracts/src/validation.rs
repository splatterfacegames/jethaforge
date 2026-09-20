//! Shared record-level conversions and the representation-admission helpers.
//! These move numbers verbatim; they never claim a numeric qualification.
use crate::*;
use tools_frontend_contracts::{DecodeBudget, DecodeLimits};
use tools_frontend_mesh::{Check as EngineCheck, Mat4, MeshProfile, MeshValidation, Vec3};

/// Elements per emitted vector; mirrors the shared verifier ceiling.
pub(crate) const MAX_ELEMENTS: usize = 1_000_000;

pub(crate) fn fail(message: &str) -> String {
    format!("GEOMETRY_REPRESENTATION_INVALID: {message}")
}

pub(crate) fn check_elements(count: usize, what: &str) -> Result<(), String> {
    if count > MAX_ELEMENTS {
        return Err(fail(&format!("{what} has {count} elements over {MAX_ELEMENTS}")));
    }
    Ok(())
}

pub(crate) fn check_table(budget: &mut DecodeBudget, limits: &DecodeLimits) -> Result<(), String> {
    budget.tables = budget
        .tables
        .checked_add(1)
        .ok_or_else(|| fail("table traversal overflowed"))?;
    if budget.tables > limits.max_tables {
        return Err(fail("table traversal exceeded max_tables"));
    }
    Ok(())
}

/// Charge apparent scalar bytes before any copy or builder growth.
pub(crate) fn check_apparent(budget: &mut DecodeBudget, limits: &DecodeLimits, bytes: usize) -> Result<(), String> {
    budget.apparent_bytes = budget
        .apparent_bytes
        .checked_add(bytes)
        .ok_or_else(|| fail("apparent byte traversal overflowed"))?;
    if budget.apparent_bytes > limits.max_apparent_bytes {
        return Err(fail("apparent byte traversal exceeded max_apparent_bytes"));
    }
    Ok(())
}

pub(crate) fn check_finite(value: f64, what: &str) -> Result<(), String> {
    if !value.is_finite() {
        return Err(fail(&format!("{what} is not finite")));
    }
    Ok(())
}

pub(crate) fn matrix_admit(values: &[f64], what: &str) -> Result<(), String> {
    if values.len() != 16 {
        return Err(fail(&format!("{what} must hold 16 values, not {}", values.len())));
    }
    for v in values {
        check_finite(*v, what)?;
    }
    Ok(())
}

pub fn matrix_to_data(matrix: &Mat4, limits: &DecodeLimits) -> Result<Matrix4dT, String> {
    let _ = limits;
    matrix_admit(matrix, "matrix")?;
    Ok(Matrix4dT { values: matrix.to_vec() })
}

pub fn matrix_from_data(data: &Matrix4dT, limits: &DecodeLimits) -> Result<Mat4, String> {
    let _ = limits;
    matrix_admit(&data.values, "matrix")?;
    let mut out = [0.0f64; 16];
    out.copy_from_slice(&data.values);
    Ok(out)
}

pub fn point_to_data(point: &Vec3, limits: &DecodeLimits) -> Result<Point3dT, String> {
    let _ = limits;
    if !point.iter().all(|v| v.is_finite()) {
        return Err(fail("point is not finite"));
    }
    Ok(Point3dT { values: point.to_vec() })
}

pub fn point_from_data(data: &Point3dT, limits: &DecodeLimits) -> Result<Vec3, String> {
    let _ = limits;
    if data.values.len() != 3 {
        return Err(fail("point must hold 3 values"));
    }
    if !data.values.iter().all(|v| v.is_finite()) {
        return Err(fail("point is not finite"));
    }
    let mut out = [0.0f64; 3];
    out.copy_from_slice(&data.values);
    Ok(out)
}

pub fn profile_to_data(profile: &MeshProfile, limits: &DecodeLimits) -> Result<MeshProfileRecordT, String> {
    let _ = limits;
    check_finite(profile.position_tolerance, "position_tolerance")?;
    check_finite(profile.relative_tolerance, "relative_tolerance")?;
    Ok(MeshProfileRecordT {
        position_tolerance: profile.position_tolerance,
        relative_tolerance: profile.relative_tolerance,
        max_vertices: u64::try_from(profile.max_vertices).map_err(|_| fail("max_vertices exceeds u64"))?,
        max_triangles: u64::try_from(profile.max_triangles).map_err(|_| fail("max_triangles exceeds u64"))?,
        max_work: profile.max_work,
    })
}

pub fn profile_from_data(data: &MeshProfileRecordT, limits: &DecodeLimits) -> Result<MeshProfile, String> {
    let _ = limits;
    check_finite(data.position_tolerance, "position_tolerance")?;
    check_finite(data.relative_tolerance, "relative_tolerance")?;
    Ok(MeshProfile {
        position_tolerance: data.position_tolerance,
        relative_tolerance: data.relative_tolerance,
        max_vertices: usize::try_from(data.max_vertices).map_err(|_| fail("max_vertices exceeds usize"))?,
        max_triangles: usize::try_from(data.max_triangles).map_err(|_| fail("max_triangles exceeds usize"))?,
        max_work: data.max_work,
    })
}

/// The engine and wire Check discriminants differ; map names, never cast.
fn check_to_wire(check: EngineCheck) -> Check {
    match check {
        EngineCheck::Pass => Check::Pass,
        EngineCheck::Fail => Check::Fail,
        EngineCheck::NotChecked => Check::NotChecked,
    }
}

pub fn report_to_data(report: &MeshValidation, limits: &DecodeLimits) -> Result<MeshValidationRecordT, String> {
    let mut budget = DecodeBudget::default();
    check_elements(report.boundary_edges.len(), "boundary_edges")?;
    check_elements(report.diagnostics.len(), "diagnostics")?;
    check_apparent(&mut budget, limits, report.boundary_edges.len().checked_mul(16).ok_or_else(|| fail("boundary edge bytes overflowed"))?)?;
    check_table(&mut budget, limits)?;
    let mut diagnostics = Vec::with_capacity(report.diagnostics.len());
    for diagnostic in &report.diagnostics {
        check_table(&mut budget, limits)?;
        check_elements(diagnostic.detail.len(), "diagnostic detail")?;
        if diagnostic.detail.len() > limits.max_detail_bytes {
            return Err(fail("diagnostic detail exceeds max_detail_bytes"));
        }
        diagnostics.push(MeshDiagnosticT {
            code: diagnostic.code.to_owned(),
            target: diagnostic.target.map(|t| Box::new(OptionalU64T { value: t })),
            detail: diagnostic.detail.clone(),
        });
    }
    Ok(MeshValidationRecordT {
        finite: check_to_wire(report.finite),
        nondegenerate: check_to_wire(report.nondegenerate),
        edge_manifold: check_to_wire(report.edge_manifold),
        vertex_manifold: check_to_wire(report.vertex_manifold),
        oriented: check_to_wire(report.oriented),
        self_intersection_free: check_to_wire(report.self_intersection_free),
        components: u64::try_from(report.components).map_err(|_| fail("components exceeds u64"))?,
        boundary_edges: report
            .boundary_edges
            .iter()
            .flat_map(|e| [e[0], e[1]])
            .collect(),
        diagnostics,
    })
}
