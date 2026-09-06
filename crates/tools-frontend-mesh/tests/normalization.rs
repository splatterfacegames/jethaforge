use tools_frontend_mesh::*;

fn profile() -> MeshProfile {
    MeshProfile {
        position_tolerance: 1e-10,
        relative_tolerance: 1e-12,
        max_vertices: 100_000,
        max_triangles: 200_000,
        max_work: 10_000_000,
    }
}
fn prism(scale: f64) -> Mesh {
    Mesh {
        positions: vec![
            [-0.2, 0.0, -0.1],
            [0.2, 0.0, -0.1],
            [0.2, 1.8, -0.1],
            [-0.2, 1.8, -0.1],
            [-0.2, 0.0, 0.1],
            [0.2, 0.0, 0.1],
            [0.2, 1.8, 0.1],
            [-0.2, 1.8, 0.1],
        ]
        .into_iter()
        .map(|p| p.map(|v| v * scale))
        .collect(),
        triangles: vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [3, 7, 6],
            [3, 6, 2],
            [0, 4, 7],
            [0, 7, 3],
            [1, 2, 6],
            [1, 6, 5],
        ],
        vertex_ids: (100..108).collect(),
        face_ids: (200..212).collect(),
    }
}
fn scale(x: f64, y: f64, z: f64) -> Mat4 {
    [
        x, 0.0, 0.0, 0.0, 0.0, y, 0.0, 0.0, 0.0, 0.0, z, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}
fn volume(mesh: &Mesh) -> f64 {
    mesh.triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
            (a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0
        })
        .sum()
}

#[test]
fn equivalent_unit_inputs_preserve_metric_positions_and_stable_ids() {
    for (input, factor) in [(1.0, 1.0), (100.0, 0.01), (1000.0, 0.001)] {
        let m = transform_mesh(&prism(input), &scale(factor, factor, factor), &profile()).unwrap();
        assert_eq!(m.vertex_ids, (100..108).collect::<Vec<_>>());
        assert_eq!(m.face_ids, (200..212).collect::<Vec<_>>());
        for (p, expected) in m.positions.iter().zip(prism(1.0).positions) {
            for axis in 0..3 {
                assert!((p[axis] - expected[axis]).abs() < 1e-9);
            }
        }
        assert!((volume(&m) - 0.144).abs() < 1e-12);
    }
}

#[test]
fn reflection_changes_winding_without_changing_anchor_identity() {
    let mesh = prism(1.0);
    let anchor = anchor_from_triangle_weights(&mesh, 200, [0.2, 0.3, 0.5], &profile()).unwrap();
    assert_eq!(anchor.barycentric, [0.2, 0.5, 0.3]);
    assert_eq!(
        anchor_triangle_weights(&mesh, &anchor, &profile()).unwrap(),
        [0.2, 0.3, 0.5]
    );
    let reflected = transform_mesh(&mesh, &scale(-1.0, 1.0, 1.0), &profile()).unwrap();
    assert!((volume(&reflected) - 0.144).abs() < 1e-12);
    let actual = evaluate_anchor(&reflected, &anchor, &profile()).unwrap();
    for (a, e) in actual.into_iter().zip([-0.12, 0.54, -0.1]) {
        assert!((a - e).abs() < 1e-12);
    }
}

#[test]
fn array_permutations_do_not_rebind_surface_anchors() {
    let mut mesh = prism(1.0);
    mesh.positions.reverse();
    mesh.vertex_ids.reverse();
    for t in &mut mesh.triangles {
        for i in t {
            *i = 7 - *i;
        }
    }
    mesh.triangles.reverse();
    mesh.face_ids.reverse();
    let p = evaluate_anchor(
        &mesh,
        &SurfaceAnchor {
            face_id: 200,
            barycentric: [0.2, 0.5, 0.3],
        },
        &profile(),
    )
    .unwrap();
    for (a, e) in p.into_iter().zip([0.12, 0.54, -0.1]) {
        assert!((a - e).abs() < 1e-12);
    }
}

#[test]
fn rejects_invalid_identity_coordinates_indices_and_profiles() {
    let mut cases = Vec::new();
    let mut m = prism(1.0);
    m.positions[0][0] = f64::NAN;
    cases.push((m, "nonfinite_position"));
    let mut m = prism(1.0);
    m.vertex_ids[1] = 100;
    cases.push((m, "duplicate_vertex_id"));
    let mut m = prism(1.0);
    m.face_ids[1] = 200;
    cases.push((m, "duplicate_face_id"));
    let mut m = prism(1.0);
    m.triangles[0][0] = 99;
    cases.push((m, "invalid_index"));
    let mut m = prism(1.0);
    m.face_ids.pop();
    cases.push((m, "identity_count"));
    for (m, code) in cases {
        assert_eq!(validate_mesh(&m, &profile()).unwrap_err().code, code);
    }
    let mut p = profile();
    p.relative_tolerance = f64::NAN;
    assert_eq!(
        validate_mesh(&prism(1.0), &p).unwrap_err().code,
        "invalid_profile"
    );
    let mut p = profile();
    p.max_vertices = 4;
    assert_eq!(
        validate_mesh(&prism(1.0), &p).unwrap_err().code,
        "size_limit"
    );
    let mut p = profile();
    p.max_work = 1;
    assert_eq!(
        validate_mesh(&prism(1.0), &p).unwrap_err().code,
        "work_limit"
    );
}

#[test]
fn affine_transform_rejects_singular_projective_and_nonfinite_inputs() {
    for (m, code) in [
        (scale(0.0, 1.0, 1.0), "singular_transform"),
        (scale(f64::INFINITY, 1.0, 1.0), "nonfinite_transform"),
    ] {
        assert_eq!(
            transform_mesh(&prism(1.0), &m, &profile())
                .unwrap_err()
                .code,
            code
        );
    }
    let mut m = scale(1.0, 1.0, 1.0);
    m[3] = 1.0;
    assert_eq!(
        transform_mesh(&prism(1.0), &m, &profile())
            .unwrap_err()
            .code,
        "non_affine_transform"
    );
}

#[test]
fn closed_prism_reports_executed_topology_checks_but_no_intersection_claim() {
    let v = validate_mesh(&prism(1.0), &profile()).unwrap();
    assert_eq!(
        (
            v.finite,
            v.nondegenerate,
            v.edge_manifold,
            v.vertex_manifold,
            v.oriented
        ),
        (
            Check::Pass,
            Check::Pass,
            Check::Pass,
            Check::Pass,
            Check::Pass
        )
    );
    assert_eq!(v.self_intersection_free, Check::NotChecked);
    assert!(v.boundary_edges.is_empty());
    assert_eq!(v.components, 1);
}

#[test]
fn open_surface_remains_admissible_and_reports_its_exact_boundary() {
    let mut m = prism(1.0);
    m.triangles.remove(0);
    m.face_ids.remove(0);
    let v = validate_mesh(&m, &profile()).unwrap();
    assert_eq!(v.boundary_edges, vec![[100, 101], [100, 102], [101, 102]]);
    assert_eq!(v.vertex_manifold, Check::Pass);
    assert_eq!(v.edge_manifold, Check::Pass);
}

#[test]
fn vertex_link_detects_bow_tie_even_when_all_edges_are_manifold() {
    let m = Mesh {
        positions: vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, -1.0, 0.0],
        ],
        triangles: vec![[0, 1, 2], [0, 3, 4]],
        vertex_ids: vec![10, 11, 12, 13, 14],
        face_ids: vec![20, 21],
    };
    let v = validate_mesh(&m, &profile()).unwrap();
    assert_eq!(v.edge_manifold, Check::Pass);
    assert_eq!(v.vertex_manifold, Check::Fail);
    assert!(
        v.diagnostics
            .iter()
            .any(|d| d.code == "nonmanifold_vertex" && d.target == Some(10))
    );
}

#[test]
fn degenerate_and_badly_oriented_faces_are_reported_without_repair() {
    let mut m = prism(1.0);
    m.triangles[0].swap(0, 1);
    assert_eq!(validate_mesh(&m, &profile()).unwrap().oriented, Check::Fail);
    m.positions[0] = m.positions[1];
    assert_eq!(
        validate_mesh(&m, &profile()).unwrap().nondegenerate,
        Check::Fail
    );
}

#[test]
fn unused_helper_vertices_survive_normalization() {
    let mut m = prism(1.0);
    m.positions.push([3.0, 4.0, 5.0]);
    m.vertex_ids.push(999);
    let actual = transform_mesh(&m, &scale(2.0, 2.0, 2.0), &profile()).unwrap();
    assert_eq!(actual.positions[8], [6.0, 8.0, 10.0]);
    assert_eq!(actual.vertex_ids[8], 999);
    let v = validate_mesh(&actual, &profile()).unwrap();
    assert_eq!(v.vertex_manifold, Check::Pass);
    assert!(
        v.diagnostics
            .iter()
            .any(|d| d.code == "unused_vertex" && d.target == Some(999))
    );
}

#[test]
fn invalid_anchor_weights_are_never_normalized_silently() {
    for weights in [[0.2, 0.3, 0.4], [-0.1, 0.5, 0.6], [f64::NAN, 0.0, 1.0]] {
        assert_eq!(
            evaluate_anchor(
                &prism(1.0),
                &SurfaceAnchor {
                    face_id: 200,
                    barycentric: weights
                },
                &profile()
            )
            .unwrap_err()
            .code,
            "invalid_barycentric"
        );
    }
    assert_eq!(
        evaluate_anchor(
            &prism(1.0),
            &SurfaceAnchor {
                face_id: 999,
                barycentric: [1.0, 0.0, 0.0]
            },
            &profile()
        )
        .unwrap_err()
        .code,
        "missing_face"
    );
}

#[test]
fn bounded_nearest_queries_return_exact_surface_positions_and_stable_ties() {
    let m = prism(1.0);
    let bvh = tools_frontend_mesh::bvh::TriangleBvh::build(&m, &profile()).unwrap();
    let nearest = bvh.nearest([0.3, 0.9, 0.0], None, 1000).unwrap().unwrap();
    assert!((nearest.distance - 0.1).abs() < 1e-12);
    for (a, e) in nearest.point.position.into_iter().zip([0.2, 0.9, 0.0]) {
        assert!((a - e).abs() < 1e-12);
    }
    assert_eq!(nearest.point.anchor.face_id, 210);
    let evaluated = evaluate_anchor(&m, &nearest.point.anchor, &profile()).unwrap();
    for (a, e) in evaluated.into_iter().zip(nearest.point.position) {
        assert!((a - e).abs() < 1e-12);
    }
    assert!(
        bvh.nearest([0.3, 0.9, 0.0], Some(0.05), 1000)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        bvh.nearest([0.3, 0.9, 0.0], None, 1).unwrap_err().code,
        "work_limit"
    );
}

#[test]
fn ray_query_normalizes_direction_and_uses_physical_distance() {
    let m = prism(1.0);
    let bvh = tools_frontend_mesh::bvh::TriangleBvh::build(&m, &profile()).unwrap();
    let hit = bvh
        .raycast([1.0, 0.9, 0.0], [-2.0, 0.0, 0.0], 2.0, 1000)
        .unwrap()
        .unwrap();
    assert!((hit.distance - 0.8).abs() < 1e-12);
    for (a, e) in hit.point.position.into_iter().zip([0.2, 0.9, 0.0]) {
        assert!((a - e).abs() < 1e-12);
    }
    assert!(
        bvh.raycast([1.0, 0.9, 0.0], [-1.0, 0.0, 0.0], 0.7, 1000)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        bvh.raycast([0.0; 3], [0.0; 3], 1.0, 1000).unwrap_err().code,
        "invalid_ray"
    );
}

#[test]
fn nearly_coincident_triangles_do_not_hide_query_budget_exhaustion() {
    let mut m = Mesh {
        positions: Vec::new(),
        triangles: Vec::new(),
        vertex_ids: Vec::new(),
        face_ids: Vec::new(),
    };
    for i in 0..128_u32 {
        let z = i as f64 * 1e-12;
        m.positions
            .extend([[0.0, 0.0, z], [1.0, 0.0, z], [0.0, 1.0, z]]);
        m.vertex_ids.extend((i * 3..i * 3 + 3).map(u64::from));
        m.triangles.push([i * 3, i * 3 + 1, i * 3 + 2]);
        m.face_ids.push(u64::from(i));
    }
    let bvh = tools_frontend_mesh::bvh::TriangleBvh::build(&m, &profile()).unwrap();
    assert_eq!(
        bvh.nearest([0.2, 0.2, -1.0], None, 20).unwrap_err().code,
        "work_limit"
    );
    let p = bvh
        .nearest([0.2, 0.2, -1.0], None, 10_000)
        .unwrap()
        .unwrap();
    assert_eq!(p.point.anchor.face_id, 0);
    assert!((p.distance - 1.0).abs() < 1e-12);
}

#[test]
fn affine_inverse_restores_a_translated_sheared_point() {
    let matrix = [
        2.0, 0.0, 0.0, 0.0, 0.5, 3.0, 0.0, 0.0, 0.0, 0.0, -4.0, 0.0, 5.0, -7.0, 2.0, 1.0,
    ];
    let inverse = tools_frontend_mesh::transform::invert_affine(&matrix, &profile()).unwrap();
    let mut m = prism(1.0);
    m.positions.push([9.0, -1.0, -10.0]);
    m.vertex_ids.push(999);
    let actual = transform_mesh(&m, &inverse, &profile()).unwrap();
    for (a, e) in actual.positions[8].into_iter().zip([1.5, 2.0, 3.0]) {
        assert!((a - e).abs() < 1e-12);
    }
}

#[test]
fn anchor_lookup_charges_one_budget_across_validation_and_evaluation() {
    let mut p = profile();
    p.max_work = 57;
    assert_eq!(
        evaluate_anchor(
            &prism(1.0),
            &SurfaceAnchor {
                face_id: 200,
                barycentric: [1.0, 0.0, 0.0]
            },
            &p
        )
        .unwrap_err()
        .code,
        "work_limit"
    );
}

#[test]
fn distances_are_checked_physical_quantities_with_normalized_plane_normal() {
    assert_eq!(
        distance_between([1.0, 2.0, 3.0], [4.0, 6.0, 3.0]).unwrap(),
        5.0
    );
    let plane = Plane {
        origin: [0.0, 2.0, 0.0],
        normal: [0.0, 8.0, 0.0],
    };
    assert_eq!(
        signed_distance_to_plane([1.0, -1.0, 3.0], &plane).unwrap(),
        -3.0
    );
    assert_eq!(
        distance_between([f64::NAN, 0.0, 0.0], [0.0; 3])
            .unwrap_err()
            .code,
        "nonfinite_point"
    );
    assert_eq!(
        distance_between([f64::MAX, 0.0, 0.0], [-f64::MAX, 0.0, 0.0])
            .unwrap_err()
            .code,
        "numeric_range"
    );
    assert_eq!(
        signed_distance_to_plane(
            [0.0; 3],
            &Plane {
                origin: [0.0; 3],
                normal: [0.0; 3]
            }
        )
        .unwrap_err()
        .code,
        "invalid_plane"
    );
}

#[test]
fn nonmanifold_edge_does_not_claim_verified_orientation() {
    let m = Mesh {
        positions: vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
        ],
        triangles: vec![[0, 1, 2], [1, 0, 3], [0, 1, 4]],
        vertex_ids: (10..15).collect(),
        face_ids: vec![20, 21, 22],
    };
    let report = validate_mesh(&m, &profile()).unwrap();
    assert_eq!(report.edge_manifold, Check::Fail);
    assert_eq!(report.oriented, Check::NotChecked);
}

#[test]
fn tiny_finite_faces_do_not_turn_nan_predicates_into_a_validation_pass() {
    let m = Mesh {
        positions: vec![[0.0, 0.0, 0.0], [1e-320, 0.0, 0.0], [2e-320, 0.0, 0.0]],
        triangles: vec![[0, 1, 2]],
        vertex_ids: vec![0, 1, 2],
        face_ids: vec![0],
    };
    let mut p = profile();
    p.position_tolerance = 0.0;
    assert_eq!(validate_mesh(&m, &p).unwrap().nondegenerate, Check::Fail);
}

#[test]
fn finite_subnormal_reflection_still_corrects_winding() {
    let reflected = transform_mesh(&prism(1.0), &scale(-1e-320, 1.0, 1.0), &profile()).unwrap();
    assert!(volume(&reflected) > 0.0);
}

#[test]
fn bvh_rejects_degenerate_faces_and_unusable_query_values() {
    let mut m = prism(1.0);
    m.positions[0] = m.positions[1];
    assert!(matches!(TriangleBvh::build(&m,&profile()),Err(e) if e.code=="degenerate_bvh_face"));
    let m = prism(1.0);
    let tree = TriangleBvh::build(&m, &profile()).unwrap();
    assert_eq!(
        tree.nearest([0.0; 3], Some(-1.0), 1000).unwrap_err().code,
        "invalid_distance_limit"
    );
    assert_eq!(
        tree.nearest([f64::NAN, 0.0, 0.0], None, 1000)
            .unwrap_err()
            .code,
        "nonfinite_point"
    );
    assert_eq!(
        tree.raycast([0.0; 3], [1.0, 0.0, 0.0], f64::INFINITY, 1000)
            .unwrap_err()
            .code,
        "invalid_ray"
    );
}

#[test]
fn geometry_tolerance_cannot_relax_the_barycentric_partition_of_unity() {
    let mut p = profile();
    p.relative_tolerance = 0.2;
    let anchor = SurfaceAnchor {
        face_id: 200,
        barycentric: [0.2, 0.3, 0.4],
    };
    assert_eq!(
        evaluate_anchor(&prism(1.0), &anchor, &p).unwrap_err().code,
        "invalid_barycentric"
    );
}

#[test]
fn mesh_tolerance_uses_extent_and_is_invariant_under_exact_translation() {
    let mut mesh = Mesh {
        positions: vec![[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [0.0, 4.0, 0.0]],
        triangles: vec![[0, 1, 2]],
        vertex_ids: vec![0, 1, 2],
        face_ids: vec![0],
    };
    let mut p = profile();
    p.position_tolerance = 0.001;
    p.relative_tolerance = 0.001;
    assert!(
        (tools_frontend_mesh::validate::mesh_tolerance(&mesh, &p).unwrap() - 0.006).abs() < 1e-15
    );
    for position in &mut mesh.positions {
        for coordinate in position {
            *coordinate += 1_000_000.0;
        }
    }
    assert!(
        (tools_frontend_mesh::validate::mesh_tolerance(&mesh, &p).unwrap() - 0.006).abs() < 1e-15
    );
    p.max_work = 1;
    assert_eq!(
        tools_frontend_mesh::validate::mesh_tolerance(&mesh, &p)
            .unwrap_err()
            .code,
        "work_limit"
    );
}

#[test]
fn collapsed_anchor_support_fails_without_rejecting_an_unrelated_valid_face() {
    let mesh = Mesh {
        positions: vec![
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [2.0, 1.0, 0.0],
            [0.0, 1.0, 1.0],
        ],
        triangles: vec![[0, 1, 2], [0, 1, 3]],
        vertex_ids: vec![10, 11, 12, 13],
        face_ids: vec![20, 21],
    };
    assert_eq!(
        validate_mesh(&mesh, &profile()).unwrap().nondegenerate,
        Check::Fail
    );
    let anchor = SurfaceAnchor {
        face_id: 20,
        barycentric: [0.2, 0.3, 0.5],
    };
    assert_eq!(
        evaluate_anchor(&mesh, &anchor, &profile())
            .unwrap_err()
            .code,
        "degenerate_anchor_face"
    );
    assert_eq!(
        anchor_from_triangle_weights(&mesh, 20, [0.2, 0.3, 0.5], &profile())
            .unwrap_err()
            .code,
        "degenerate_anchor_face"
    );
    assert_eq!(
        anchor_triangle_weights(&mesh, &anchor, &profile())
            .unwrap_err()
            .code,
        "degenerate_anchor_face"
    );
    let valid = anchor_from_triangle_weights(&mesh, 21, [0.2, 0.3, 0.5], &profile()).unwrap();
    let position = evaluate_anchor(&mesh, &valid, &profile()).unwrap();
    for (actual, expected) in position.into_iter().zip([0.3, 1.0, 0.5]) {
        assert!((actual - expected).abs() < 1e-12);
    }
    assert_eq!(
        anchor_triangle_weights(&mesh, &valid, &profile()).unwrap(),
        [0.2, 0.3, 0.5]
    );
}

#[test]
fn finite_large_triangle_never_returns_an_infinite_ray_surface_point() {
    let mesh = Mesh {
        positions: vec![
            [f64::MAX, 0.0, 0.0],
            [f64::MAX, 1.0, 0.0],
            [f64::MAX, 0.0, 1.0],
        ],
        triangles: vec![[0, 1, 2]],
        vertex_ids: vec![0, 1, 2],
        face_ids: vec![0],
    };
    let tree = TriangleBvh::build(&mesh, &profile()).unwrap();
    let origin = [
        f64::from_bits(f64::MAX.to_bits() - 1),
        0.48885045431813845,
        0.01595230668702792,
    ];
    let hit = tree
        .raycast(origin, [1.0, 0.0, 0.0], 3e292, 1000)
        .unwrap()
        .unwrap();
    assert!(hit.point.position.into_iter().all(f64::is_finite));
    assert_eq!(hit.point.position[0], f64::MAX);
    assert!((hit.distance - 1.99584030953472e292).abs() <= 1e277);
    let evaluated = evaluate_anchor(&mesh, &hit.point.anchor, &profile()).unwrap();
    assert!(evaluated.into_iter().all(f64::is_finite));
    assert_eq!(evaluated[0], f64::MAX);
    let closest = tree.nearest(origin, None, 1000).unwrap().unwrap();
    assert!(closest.point.position.into_iter().all(f64::is_finite));
}

#[test]
fn off_ray_coplanar_triangles_do_not_invalidate_a_transverse_hit() {
    let mesh = Mesh {
        positions: vec![
            [1.0, -1.0, -1.0],
            [1.0, 1.0, -1.0],
            [1.0, 0.0, 1.0],
            [3.0, 3.0, 0.0],
            [4.0, 3.0, 0.0],
            [3.0, 4.0, 0.0],
        ],
        triangles: vec![[0, 1, 2], [3, 4, 5]],
        vertex_ids: (0..6).collect(),
        face_ids: vec![0, 1],
    };
    let tree = TriangleBvh::build(&mesh, &profile()).unwrap();
    let hit = tree
        .raycast([0.0; 3], [1.0, 0.0, 0.0], 2.0, 1000)
        .unwrap()
        .unwrap();
    assert_eq!(hit.point.anchor.face_id, 0);
    assert_eq!(hit.distance, 1.0);
}

#[test]
fn coplanar_ray_requires_overlap_with_triangle_not_just_its_bounds() {
    let mesh = Mesh {
        positions: vec![[1.0, 0.5, 0.0], [2.0, 0.5, 0.0], [2.0, -1.0, 0.0]],
        triangles: vec![[0, 1, 2]],
        vertex_ids: vec![0, 1, 2],
        face_ids: vec![0],
    };
    let tree = TriangleBvh::build(&mesh, &profile()).unwrap();
    assert!(
        tree.raycast([0.0; 3], [1.0, 0.0, 0.0], 1.0, 1000)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        tree.raycast([0.0; 3], [1.0, 0.0, 0.0], 3.0, 1000)
            .unwrap_err()
            .code,
        "coplanar_ray"
    );
}

#[test]
fn coplanar_overlap_behind_the_first_hit_is_irrelevant_in_either_face_order() {
    let mut mesh = Mesh {
        positions: vec![
            [1.0, -1.0, -1.0],
            [1.0, 1.0, -1.0],
            [1.0, 0.0, 1.0],
            [2.0, -1.0, 0.0],
            [3.0, -1.0, 0.0],
            [2.0, 1.0, 0.0],
        ],
        triangles: vec![[3, 4, 5], [0, 1, 2]],
        vertex_ids: (0..6).collect(),
        face_ids: vec![1, 0],
    };
    for _ in 0..2 {
        let tree = TriangleBvh::build(&mesh, &profile()).unwrap();
        let hit = tree
            .raycast([0.0; 3], [1.0, 0.0, 0.0], 4.0, 1000)
            .unwrap()
            .unwrap();
        assert_eq!(hit.point.anchor.face_id, 0);
        assert_eq!(hit.distance, 1.0);
        mesh.triangles.reverse();
        mesh.face_ids.reverse();
    }
}
