use tools_frontend_mesh::skin::*;
use tools_frontend_mesh::transform::{invert_affine, invert_affine_counted};
use tools_frontend_mesh::{Mat4, Mesh, MeshProfile};
const I: Mat4 = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];
fn translate(x: f64, y: f64, z: f64) -> Mat4 {
    let mut m = I;
    m[12] = x;
    m[13] = y;
    m[14] = z;
    m
}
fn profile() -> MeshProfile {
    MeshProfile {
        position_tolerance: 1e-10,
        relative_tolerance: 1e-12,
        max_vertices: 1000,
        max_triangles: 1000,
        max_work: 100000,
    }
}
fn fixture() -> (Mesh, Vec<Vec<[f64; 3]>>, Rig, Skin, Pose) {
    let mesh = Mesh {
        positions: vec![[1., 1., 0.]],
        triangles: vec![],
        vertex_ids: vec![101],
        face_ids: vec![],
    };
    let rig = Rig {
        joints: vec![
            Joint {
                id: "root".into(),
                parent: None,
                rest_local: I,
            },
            Joint {
                id: "child".into(),
                parent: Some(0),
                rest_local: translate(0., 1., 0.),
            },
        ],
        inverse_bind: vec![I, translate(0., -1., 0.)],
    };
    let pose = Pose {
        local: vec![
            I,
            [
                0., 1., 0., 0., -1., 0., 0., 0., 0., 0., 1., 0., 0., 1., 0., 1.,
            ],
        ],
        morph_weights: vec![1.],
    };
    (
        mesh,
        vec![vec![[0., 1., 0.]]],
        rig,
        Skin {
            influences: vec![vec![Influence {
                joint: 1,
                weight: 1.,
            }]],
        },
        pose,
    )
}
fn assert_point(actual: [f64; 3], expected: [f64; 3]) {
    for (a, e) in actual.into_iter().zip(expected) {
        assert!((a - e).abs() < 1e-12, "{actual:?} != {expected:?}");
    }
}
#[test]
fn original_two_joint_morph_before_skin_oracle() {
    let (m, d, r, s, p) = fixture();
    assert_point(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap()
            .positions[0],
        [-1., 2., 0.],
    );
}
#[test]
fn half_root_half_child_oracle() {
    let (m, d, r, mut s, p) = fixture();
    s.influences[0] = vec![
        Influence {
            joint: 0,
            weight: 0.5,
        },
        Influence {
            joint: 1,
            weight: 0.5,
        },
    ];
    assert_point(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap()
            .positions[0],
        [0., 2., 0.],
    );
}
#[test]
fn current_mesh_and_rig_spaces_apply_after_skin() {
    let (m, d, r, s, p) = fixture();
    let space = SkinSpace {
        rig_to_world: [
            0., 1., 0., 0., -1., 0., 0., 0., 0., 0., 1., 0., 10., 0., 0., 1.,
        ],
        mesh_to_world: translate(3., 4., 0.),
    };
    assert_point(
        evaluate_skin_in_space(&m, &d, &r, &s, &p, &space, &profile())
            .unwrap()
            .positions[0],
        [5., -5., 0.],
    );
}
#[test]
fn bind_mapping_contains_source_mesh_node_transform() {
    let (mut m, _, mut r, s, mut p) = fixture();
    m.positions[0] = [2., 0., 0.];
    r.inverse_bind[0] = [
        2., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 3., 0., 0., 1.,
    ];
    r.inverse_bind[1] = [
        2., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 3., -1., 0., 1.,
    ];
    p.morph_weights.clear();
    assert_point(
        evaluate_skin(&m, &[], &r, &s, &p, &profile())
            .unwrap()
            .positions[0],
        [1., 8., 0.],
    );
}
#[test]
fn hierarchy_does_not_depend_on_joint_array_order() {
    let (m, d, mut r, mut s, mut p) = fixture();
    r.joints.swap(0, 1);
    r.inverse_bind.swap(0, 1);
    r.joints[0].parent = Some(1);
    r.joints[1].parent = None;
    p.local.swap(0, 1);
    s.influences[0][0].joint = 0;
    assert_point(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap()
            .positions[0],
        [-1., 2., 0.],
    );
}
#[test]
fn preserves_all_source_ids_and_triangle_order() {
    let (mut m, _, r, _, mut p) = fixture();
    m.positions = vec![[1., 1., 0.], [2., 1., 0.], [1., 2., 0.]];
    m.vertex_ids = vec![99, 7, 42];
    m.triangles = vec![[2, 0, 1]];
    m.face_ids = vec![600];
    p.local = vec![I, translate(0., 1., 0.)];
    p.morph_weights.clear();
    let s = Skin {
        influences: vec![
            vec![Influence {
                joint: 1,
                weight: 1.
            }];
            3
        ],
    };
    let before = (m.clone(), r.clone(), s.clone(), p.clone());
    assert_eq!(evaluate_skin(&m, &[], &r, &s, &p, &profile()).unwrap(), m);
    assert_eq!(before, (m, r, s, p));
}
#[test]
fn rejects_partial_zero_negative_nonfinite_and_duplicate_weights() {
    for influences in [
        vec![],
        vec![Influence {
            joint: 1,
            weight: 0.,
        }],
        vec![Influence {
            joint: 1,
            weight: 0.9,
        }],
        vec![Influence {
            joint: 1,
            weight: -1.,
        }],
        vec![Influence {
            joint: 1,
            weight: f64::NAN,
        }],
        vec![
            Influence {
                joint: 1,
                weight: 1.,
            },
            Influence {
                joint: 1,
                weight: 0.,
            },
        ],
    ] {
        let (m, d, r, mut s, p) = fixture();
        s.influences[0] = influences;
        let err = evaluate_skin(&m, &d, &r, &s, &p, &profile()).unwrap_err();
        assert!(
            matches!(err.code, "invalid_skin_weights" | "duplicate_influence"),
            "{err:?}"
        );
        assert_eq!(err.target, Some(101));
    }
}
#[test]
fn validates_zero_weight_influence_index() {
    let (m, d, r, mut s, p) = fixture();
    s.influences[0].push(Influence {
        joint: 99,
        weight: 0.,
    });
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "invalid_joint_index"
    );
}
#[test]
fn rejects_cycles_and_parent_indices() {
    let (m, d, mut r, s, p) = fixture();
    r.joints[0].parent = Some(1);
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "joint_cycle"
    );
    r.joints[0].parent = Some(99);
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "invalid_parent_index"
    );
}
#[test]
fn rejects_duplicate_and_empty_joint_identity() {
    let (m, d, mut r, s, p) = fixture();
    r.joints[1].id = "root".into();
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "duplicate_joint_id"
    );
    r.joints[1].id.clear();
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "empty_joint_id"
    );
}
#[test]
fn rejects_all_shape_mismatches() {
    let (m, d, r, s, p) = fixture();
    let mut bad_r = r.clone();
    bad_r.inverse_bind.pop();
    assert_eq!(
        evaluate_skin(&m, &d, &bad_r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "bind_count"
    );
    let mut bad_p = p.clone();
    bad_p.local.pop();
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &bad_p, &profile())
            .unwrap_err()
            .code,
        "pose_count"
    );
    let mut bad_s = s.clone();
    bad_s.influences.clear();
    assert_eq!(
        evaluate_skin(&m, &d, &r, &bad_s, &p, &profile())
            .unwrap_err()
            .code,
        "skin_count"
    );
    bad_p = p.clone();
    bad_p.morph_weights.clear();
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &bad_p, &profile())
            .unwrap_err()
            .code,
        "morph_count"
    );
    assert_eq!(
        evaluate_skin(&m, &[vec![]], &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "morph_vertex_count"
    );
}
#[test]
fn validates_unused_morph_data_and_all_weights() {
    let (m, mut d, r, s, mut p) = fixture();
    p.morph_weights[0] = 0.;
    d[0][0][0] = f64::INFINITY;
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "nonfinite_morph"
    );
    d[0][0] = [0.; 3];
    p.morph_weights[0] = f64::NAN;
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "nonfinite_morph_weight"
    );
}
#[test]
fn rejects_singular_nonaffine_and_nonfinite_bind_data() {
    let (m, d, mut r, s, p) = fixture();
    r.inverse_bind[0][0] = 0.;
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "singular_transform"
    );
    r.inverse_bind[0] = I;
    r.inverse_bind[0][3] = 1e-30;
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "non_affine_transform"
    );
    r.inverse_bind[0] = I;
    r.inverse_bind[0][0] = f64::NAN;
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "nonfinite_transform"
    );
}
#[test]
fn rejects_invalid_pose_rest_and_mesh_space() {
    let (m, d, mut r, s, mut p) = fixture();
    p.local[1][12] = f64::INFINITY;
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "nonfinite_transform"
    );
    p.local[1] = I;
    r.joints[0].rest_local[0] = 0.;
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "singular_transform"
    );
    r.joints[0].rest_local = I;
    let mut space = SkinSpace::default();
    space.mesh_to_world[0] = 0.;
    assert_eq!(
        evaluate_skin_in_space(&m, &d, &r, &s, &p, &space, &profile())
            .unwrap_err()
            .code,
        "singular_transform"
    );
}
#[test]
fn rejects_nonfinite_intermediate_morph_result() {
    let (mut m, mut d, r, s, p) = fixture();
    m.positions[0] = [f64::MAX, 0., 0.];
    d[0][0] = [f64::MAX, 0., 0.];
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "numeric_range"
    );
}
#[test]
fn shared_admission_checks_stable_identity_and_indices() {
    let (mut m, d, r, s, p) = fixture();
    m.triangles = vec![[0, 0, 1]];
    m.face_ids = vec![22];
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "invalid_index"
    );
}
#[test]
fn counted_skin_enforces_whole_call_boundary() {
    let (m, d, r, s, p) = fixture();
    let first = evaluate_skin_counted(&m, &d, &r, &s, &p, &profile()).unwrap();
    let mut exact = profile();
    exact.max_work = first.work_used;
    assert_eq!(
        evaluate_skin_counted(&m, &d, &r, &s, &p, &exact).unwrap(),
        first
    );
    exact.max_work -= 1;
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &exact).unwrap_err().code,
        "work_limit"
    );
}
#[test]
fn zero_budget_never_returns_a_mesh() {
    let (m, d, r, s, p) = fixture();
    let mut limited = profile();
    limited.max_work = 0;
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &limited)
            .unwrap_err()
            .code,
        "work_limit"
    );
}
#[test]
fn counted_inverse_preserves_result_and_exact_budget() {
    let matrix = translate(3., -4., 5.);
    let first = invert_affine_counted(&matrix, &profile()).unwrap();
    assert_eq!(first.value, translate(-3., 4., -5.));
    assert_eq!(invert_affine(&matrix, &profile()).unwrap(), first.value);
    let mut exact = profile();
    exact.max_work = first.work_used;
    assert_eq!(invert_affine_counted(&matrix, &exact).unwrap(), first);
    exact.max_work -= 1;
    assert_eq!(
        invert_affine_counted(&matrix, &exact).unwrap_err().code,
        "work_limit"
    );
}

#[test]
fn rejects_inconsistent_bind_hierarchy() {
    let (m, d, mut r, s, p) = fixture();
    r.inverse_bind[1][12] = 0.01;
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "inconsistent_bind"
    );
}
#[test]
fn dimensionless_bind_disagreement_is_not_hidden_by_position_tolerance() {
    let (m, d, mut r, s, p) = fixture();
    r.inverse_bind[1][0] = 1.001;
    let mut limits = profile();
    limits.position_tolerance = 1000.;
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &limits).unwrap_err().code,
        "inconsistent_bind"
    );
}
#[test]
fn independently_derived_nonidentity_bind_and_world_oracle() {
    let (mut m, _, mut r, _, mut p) = fixture();
    m.positions[0] = [1., 2., 3.];
    r.joints.truncate(1);
    r.joints[0].rest_local = translate(0., 2., 0.);
    r.inverse_bind = vec![[
        0., 2., 0., 0., -1., 0., 0., 0., 0., 0., 1., 0., 3., -1., 0., 1.,
    ]];
    p.local = vec![translate(0., 3., 0.)];
    p.morph_weights.clear();
    let s = Skin {
        influences: vec![vec![Influence {
            joint: 0,
            weight: 1.,
        }]],
    };
    let space = SkinSpace {
        rig_to_world: translate(1., -1., 0.),
        mesh_to_world: [
            0., 2., 0., 0., -1., 0., 0., 0., 0., 0., 1., 0., 4., 0., 0., 1.,
        ],
    };
    assert_point(
        evaluate_skin_in_space(&m, &[], &r, &s, &p, &space, &profile())
            .unwrap()
            .positions[0],
        [1.5, 2., 3.],
    );
    p.local[0] = r.joints[0].rest_local;
    assert_point(
        evaluate_skin_in_space(&m, &[], &r, &s, &p, &space, &profile())
            .unwrap()
            .positions[0],
        [1., 2., 3.],
    );
}
#[test]
fn independent_noncommuting_child_before_parent_oracle() {
    let (mut m, _, mut r, mut s, mut p) = fixture();
    m.positions[0] = [2., 1., 0.];
    r.joints[0] = Joint {
        id: "child".into(),
        parent: Some(1),
        rest_local: translate(1., 0., 0.),
    };
    r.joints[1] = Joint {
        id: "root".into(),
        parent: None,
        rest_local: I,
    };
    r.inverse_bind = vec![translate(-1., 0., 0.), I];
    p.local = vec![
        [
            0., 1., 0., 0., -1., 0., 0., 0., 0., 0., 1., 0., 1., 0., 0., 1.,
        ],
        [
            0., 1., 0., 0., -1., 0., 0., 0., 0., 0., 1., 0., 0., 2., 0., 1.,
        ],
    ];
    p.morph_weights.clear();
    s.influences[0] = vec![
        Influence {
            joint: 0,
            weight: 0.75,
        },
        Influence {
            joint: 1,
            weight: 0.25,
        },
    ];
    assert_point(
        evaluate_skin(&m, &[], &r, &s, &p, &profile())
            .unwrap()
            .positions[0],
        [-1., 2.5, 0.],
    );
}

#[test]
fn rejects_bind_hierarchy_that_collapses_in_float64() {
    let (m, d, mut r, s, p) = fixture();
    for j in &mut r.joints {
        j.rest_local = I;
        j.rest_local[0] = 1e-200;
    }
    r.inverse_bind = vec![I, I];
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &profile())
            .unwrap_err()
            .code,
        "singular_transform"
    );
}
#[test]
fn uses_all_influences_without_top_four_truncation() {
    let (mut m, _, mut r, _, mut p) = fixture();
    m.positions[0] = [0.; 3];
    r.joints = (0..5)
        .map(|i| Joint {
            id: format!("joint-{i}"),
            parent: None,
            rest_local: I,
        })
        .collect();
    r.inverse_bind = vec![I; 5];
    p.local = vec![I, I, I, I, translate(8., 0., 0.)];
    p.morph_weights.clear();
    let s = Skin {
        influences: vec![vec![
            Influence {
                joint: 0,
                weight: 0.125,
            },
            Influence {
                joint: 1,
                weight: 0.125,
            },
            Influence {
                joint: 2,
                weight: 0.125,
            },
            Influence {
                joint: 3,
                weight: 0.125,
            },
            Influence {
                joint: 4,
                weight: 0.5,
            },
        ]],
    };
    assert_point(
        evaluate_skin(&m, &[], &r, &s, &p, &profile())
            .unwrap()
            .positions[0],
        [4., 0., 0.],
    );
}
#[test]
fn multiple_weighted_morphs_precede_nonuniform_skin() {
    let (mut m, _, mut r, _, mut p) = fixture();
    m.positions[0] = [2., 1., 0.];
    r.joints = vec![Joint {
        id: "joint".into(),
        parent: None,
        rest_local: translate(1., 0., 0.),
    }];
    r.inverse_bind = vec![translate(-1., 0., 0.)];
    p.local = vec![[
        0., 2., 0., 0., -1., 0., 0., 0., 0., 0., 1., 0., 5., -2., 0., 1.,
    ]];
    p.morph_weights = vec![0.5, 0.25];
    let s = Skin {
        influences: vec![vec![Influence {
            joint: 0,
            weight: 1.,
        }]],
    };
    assert_point(
        evaluate_skin(
            &m,
            &[vec![[2., 0., 0.]], vec![[0., 4., 0.]]],
            &r,
            &s,
            &p,
            &profile(),
        )
        .unwrap()
        .positions[0],
        [3., 2., 0.],
    );
}
#[test]
fn deep_hierarchy_is_iterative_and_bounded() {
    let (m, d, mut r, mut s, mut p) = fixture();
    r.joints = (0..2000)
        .map(|i| Joint {
            id: format!("joint-{i}"),
            parent: if i == 1999 { None } else { Some(i + 1) },
            rest_local: I,
        })
        .collect();
    r.inverse_bind = vec![I; 2000];
    p.local = vec![I; 2000];
    s.influences[0][0].joint = 0;
    let mut limits = profile();
    limits.max_work = 200000;
    assert_point(
        evaluate_skin(&m, &d, &r, &s, &p, &limits)
            .unwrap()
            .positions[0],
        [1., 2., 0.],
    );
    limits.max_work = 100;
    assert_eq!(
        evaluate_skin(&m, &d, &r, &s, &p, &limits).unwrap_err().code,
        "work_limit"
    );
}
#[test]
fn morph_work_is_included_even_for_zero_weight() {
    let (m, d, r, s, p) = fixture();
    let initial = evaluate_skin_counted(&m, &d, &r, &s, &p, &profile()).unwrap();
    let mut doubled = d.clone();
    doubled.push(vec![[0.; 3]]);
    let mut two = p.clone();
    two.morph_weights.push(0.);
    let next = evaluate_skin_counted(&m, &doubled, &r, &s, &two, &profile()).unwrap();
    assert_eq!(initial.value, next.value);
    assert!(next.work_used > initial.work_used);
    let mut limit = profile();
    limit.max_work = initial.work_used;
    assert_eq!(
        evaluate_skin(&m, &doubled, &r, &s, &two, &limit)
            .unwrap_err()
            .code,
        "work_limit"
    );
}
