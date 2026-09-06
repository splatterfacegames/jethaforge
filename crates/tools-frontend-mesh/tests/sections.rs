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
fn prism(width: f64, depth: f64, offset: f64, base: u64) -> Mesh {
    let (a, b) = (-width / 2.0 + offset, width / 2.0 + offset);
    let (c, d) = (-depth / 2.0, depth / 2.0);
    Mesh {
        positions: vec![
            [a, 0.0, c],
            [b, 0.0, c],
            [b, 1.8, c],
            [a, 1.8, c],
            [a, 0.0, d],
            [b, 0.0, d],
            [b, 1.8, d],
            [a, 1.8, d],
        ],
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
        vertex_ids: (base..base + 8).collect(),
        face_ids: (base + 100..base + 112).collect(),
    }
}
fn plane(y: f64) -> Plane {
    Plane {
        origin: [0.0, y, 0.0],
        normal: [0.0, 1.0, 0.0],
    }
}
fn combine(mut a: Mesh, b: Mesh) -> Mesh {
    let n = a.positions.len() as u32;
    a.positions.extend(b.positions);
    a.vertex_ids.extend(b.vertex_ids);
    a.face_ids.extend(b.face_ids);
    a.triangles
        .extend(b.triangles.into_iter().map(|t| t.map(|i| i + n)));
    a
}

#[test]
fn prism_section_returns_metric_perimeter_and_evaluable_source_anchors() {
    let m = prism(0.4, 0.2, 0.0, 100);
    let section = section_mesh(&m, &plane(0.9), &profile()).unwrap();
    assert_eq!(section.contours.len(), 1);
    let c = &section.contours[0];
    assert!(c.closed);
    assert!((c.length - 1.2).abs() < 1e-12);
    assert_eq!(c.points.len(), 8);
    assert_eq!(
        c.support_faces,
        vec![200, 201, 202, 203, 208, 209, 210, 211]
    );
    for p in &c.points {
        assert!((p.position[1] - 0.9).abs() < 1e-12);
        let evaluated = evaluate_anchor(&m, &p.anchor, &profile()).unwrap();
        for (actual, expected) in evaluated.into_iter().zip(p.position) {
            assert!((actual - expected).abs() < 1e-12);
        }
    }
}

#[test]
fn returns_all_components_without_largest_contour_selection() {
    let m = combine(prism(0.2, 0.1, -1.0, 100), prism(0.25, 0.15, 1.0, 1000));
    let s = section_mesh(&m, &plane(0.9), &profile()).unwrap();
    assert_eq!(s.contours.len(), 2);
    assert!((s.contours[0].length - 0.6).abs() < 1e-12);
    assert!((s.contours[1].length - 0.8).abs() < 1e-12);
    assert!(s.contours.iter().all(|c| c.closed));
}

#[test]
fn separate_source_edges_are_not_welded_even_when_they_coincide() {
    let m = combine(prism(0.4, 0.2, 0.0, 100), prism(0.4, 0.2, 0.0, 1000));
    let s = section_mesh(&m, &plane(0.9), &profile()).unwrap();
    assert_eq!(s.contours.len(), 2);
    assert!(
        s.contours
            .iter()
            .all(|c| c.closed && (c.length - 1.2).abs() < 1e-12)
    );
}

#[test]
fn missing_side_produces_an_open_route_instead_of_an_invented_loop() {
    let mut m = prism(0.4, 0.2, 0.0, 100);
    m.triangles.truncate(10);
    m.face_ids.truncate(10);
    let s = section_mesh(&m, &plane(0.9), &profile()).unwrap();
    assert_eq!(s.contours.len(), 1);
    assert!(!s.contours[0].closed);
    assert!((s.contours[0].length - 1.0).abs() < 1e-12);
    assert!(s.diagnostics.iter().any(|d| d.code == "open_contour"));
}

#[test]
fn coplanar_face_reports_ambiguity_and_emits_only_its_boundary() {
    let m = prism(0.4, 0.2, 0.0, 100);
    let s = section_mesh(&m, &plane(1.8), &profile()).unwrap();
    assert_eq!(s.contours.len(), 1);
    assert!(s.contours[0].closed);
    assert_eq!(s.contours[0].points.len(), 4);
    assert!((s.contours[0].length - 1.2).abs() < 1e-12);
    assert!(s.diagnostics.iter().any(|d| d.code == "coplanar_face"));
}

#[test]
fn edge_and_vertex_contacts_have_no_duplicate_or_zero_length_segments() {
    let m = Mesh {
        positions: vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
        ],
        triangles: vec![[0, 1, 2], [1, 0, 3]],
        vertex_ids: vec![10, 11, 12, 13],
        face_ids: vec![20, 21],
    };
    let s = section_mesh(&m, &plane(0.0), &profile()).unwrap();
    assert_eq!(s.contours.len(), 1);
    assert_eq!(s.contours[0].points.len(), 2);
    assert_eq!(s.contours[0].length, 1.0);
    let s = section_mesh(&m, &plane(1.0), &profile()).unwrap();
    assert!(s.contours.is_empty());
    assert!(s.diagnostics.iter().any(|d| d.code == "tangent_vertex"));
}

#[test]
fn diagonal_choice_and_face_order_do_not_change_perimeter() {
    let mut m = prism(0.4, 0.2, 0.0, 100);
    m.triangles[0] = [0, 3, 1];
    m.triangles[1] = [1, 3, 2];
    let a = section_mesh(&m, &plane(0.45), &profile()).unwrap();
    m.triangles.reverse();
    m.face_ids.reverse();
    let b = section_mesh(&m, &plane(0.45), &profile()).unwrap();
    assert_eq!(a, b);
    assert!((a.contours[0].length - 1.2).abs() < 1e-12);
}

#[test]
fn branching_source_vertex_is_reported_and_not_arbitrarily_paired() {
    let m = Mesh {
        positions: vec![
            [0.0, 0.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, -1.0, 0.0],
            [-1.0, 1.0, 0.0],
            [0.0, -1.0, 1.0],
            [0.0, 1.0, 1.0],
        ],
        triangles: vec![[0, 1, 2], [0, 3, 4], [0, 5, 6]],
        vertex_ids: (10..17).collect(),
        face_ids: vec![20, 21, 22],
    };
    let s = section_mesh(&m, &plane(0.0), &profile()).unwrap();
    assert_eq!(s.contours.len(), 3);
    assert!(s.contours.iter().all(|c| !c.closed));
    assert!(s.diagnostics.iter().any(|d| d.code == "branched_section"));
}

#[test]
fn invalid_planes_and_exhausted_budget_return_errors() {
    let m = prism(0.4, 0.2, 0.0, 100);
    assert_eq!(
        section_mesh(
            &m,
            &Plane {
                origin: [0.0; 3],
                normal: [0.0; 3]
            },
            &profile()
        )
        .unwrap_err()
        .code,
        "invalid_plane"
    );
    let mut p = profile();
    p.max_work = 1;
    assert_eq!(
        section_mesh(&m, &plane(0.9), &p).unwrap_err().code,
        "work_limit"
    );
}

#[test]
fn scaling_a_plane_normal_never_changes_its_section() {
    let m = prism(0.4, 0.2, 0.0, 100);
    for normal in [[0.0, 1e-320, 0.0], [0.0, f64::MAX, 0.0]] {
        let s = section_mesh(
            &m,
            &Plane {
                origin: [0.0, 0.9, 0.0],
                normal,
            },
            &profile(),
        )
        .unwrap();
        assert_eq!(s.contours.len(), 1);
        assert!((s.contours[0].length - 1.2).abs() < 1e-12);
    }
}
