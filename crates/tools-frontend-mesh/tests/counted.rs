use tools_frontend_mesh::transform::transform_mesh_counted;
use tools_frontend_mesh::validate::validate_mesh_counted;
use tools_frontend_mesh::{Check, Mat4, Mesh, MeshProfile};

fn mesh() -> Mesh {
    Mesh {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        triangles: vec![[0, 1, 2]],
        vertex_ids: vec![10, 11, 12],
        face_ids: vec![20],
    }
}
fn profile(max_work: u64) -> MeshProfile {
    MeshProfile {
        position_tolerance: 1e-10,
        relative_tolerance: 1e-12,
        max_vertices: 100,
        max_triangles: 100,
        max_work,
    }
}
fn reflection() -> Mat4 {
    [
        -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

#[test]
fn transformation_reports_the_exact_successful_budget_boundary() {
    let output = transform_mesh_counted(&mesh(), &reflection(), &profile(10_000)).unwrap();
    assert_eq!(output.value.positions[1], [-1.0, 0.0, 0.0]);
    assert_eq!(output.value.triangles[0], [0, 2, 1]);
    assert!(output.work_used > 0 && output.work_used < 10_000);
    let exact = transform_mesh_counted(&mesh(), &reflection(), &profile(output.work_used)).unwrap();
    assert_eq!(exact.work_used, output.work_used);
    assert_eq!(
        transform_mesh_counted(&mesh(), &reflection(), &profile(output.work_used - 1))
            .unwrap_err()
            .code,
        "work_limit"
    );
}

#[test]
fn validation_reports_consumption_independently_of_unused_allowance() {
    let output = validate_mesh_counted(&mesh(), &profile(10_000)).unwrap();
    assert_eq!(output.value.nondegenerate, Check::Pass);
    assert_eq!(
        output.value.boundary_edges,
        vec![[10, 11], [10, 12], [11, 12]]
    );
    assert!(output.work_used > 0 && output.work_used < 10_000);
    let exact = validate_mesh_counted(&mesh(), &profile(output.work_used)).unwrap();
    assert_eq!(exact.work_used, output.work_used);
    assert_eq!(
        validate_mesh_counted(&mesh(), &profile(output.work_used - 1))
            .unwrap_err()
            .code,
        "work_limit"
    );
}

#[test]
fn composed_stages_cannot_reuse_consumed_work() {
    let initial = transform_mesh_counted(&mesh(), &reflection(), &profile(10_000)).unwrap();
    let validation = validate_mesh_counted(&initial.value, &profile(10_000)).unwrap();
    assert!(initial.work_used > 0 && validation.work_used > 0);
    let total = initial.work_used + validation.work_used;
    let transformed = transform_mesh_counted(&mesh(), &reflection(), &profile(total)).unwrap();
    let second =
        validate_mesh_counted(&transformed.value, &profile(total - transformed.work_used)).unwrap();
    assert_eq!(transformed.work_used + second.work_used, total);
    let transformed = transform_mesh_counted(&mesh(), &reflection(), &profile(total - 1)).unwrap();
    assert_eq!(
        validate_mesh_counted(
            &transformed.value,
            &profile(total - 1 - transformed.work_used)
        )
        .unwrap_err()
        .code,
        "work_limit"
    );
}
