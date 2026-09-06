use tools_frontend_mesh::frames::{
    compose_affine_counted, frame_from_y_x_counted, segment_frame_counted,
};
use tools_frontend_mesh::{Mat4, MeshProfile};

const I: Mat4 = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];
fn profile() -> MeshProfile {
    MeshProfile {
        position_tolerance: 1e-10,
        relative_tolerance: 1e-12,
        max_vertices: 100,
        max_triangles: 100,
        max_work: 10000,
    }
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-12, "{a} != {b}");
}
fn axis(m: &Mat4, c: usize) -> [f64; 3] {
    [m[c * 4], m[c * 4 + 1], m[c * 4 + 2]]
}
fn vec_close(a: [f64; 3], b: [f64; 3]) {
    for (a, b) in a.into_iter().zip(b) {
        close(a, b);
    }
}
fn plane() -> [[f64; 3]; 3] {
    [[0., 0., 0.], [0., 1., 0.], [0., 0., 1.]]
}

#[test]
fn frame_has_literal_right_handed_columns_and_preserves_origin() {
    let f = frame_from_y_x_counted([2., 3., 4.], [0., 7., 0.], [9., 11., 0.], &profile())
        .unwrap()
        .value;
    vec_close(axis(&f.matrix, 0), [1., 0., 0.]);
    vec_close(axis(&f.matrix, 1), [0., 1., 0.]);
    vec_close(axis(&f.matrix, 2), [0., 0., 1.]);
    vec_close(axis(&f.matrix, 3), [2., 3., 4.]);
    close(f.transverse_sine, 9_f64 / 202_f64.sqrt());
    assert_eq!(
        [f.matrix[3], f.matrix[7], f.matrix[11], f.matrix[15]],
        [0., 0., 0., 1.]
    );
}

#[test]
fn direction_magnitudes_are_scale_free_even_at_subnormal_and_extreme_scales() {
    for scale in [f64::from_bits(1), 1e-200, 1., 1e200, f64::MAX] {
        let f = frame_from_y_x_counted([0.; 3], [0., scale, 0.], [scale, 0., 0.], &profile())
            .unwrap()
            .value;
        assert_eq!(f.matrix, I);
        close(f.transverse_sine, 1.);
        let f = frame_from_y_x_counted([0.; 3], [scale; 3], [scale, -scale, 0.], &profile())
            .unwrap()
            .value;
        vec_close(
            axis(&f.matrix, 0),
            [1. / 2_f64.sqrt(), -1. / 2_f64.sqrt(), 0.],
        );
        vec_close(axis(&f.matrix, 1), [1. / 3_f64.sqrt(); 3]);
        vec_close(
            axis(&f.matrix, 2),
            [-1. / 6_f64.sqrt(), -1. / 6_f64.sqrt(), 2. / 6_f64.sqrt()],
        );
    }
}

#[test]
fn segment_reports_length_minimum_plane_altitude_and_ordered_roll() {
    let f = segment_frame_counted([2., 3., 4.], [2., 5., 4.], plane(), &profile())
        .unwrap()
        .value;
    vec_close(axis(&f.matrix, 0), [1., 0., 0.]);
    vec_close(axis(&f.matrix, 1), [0., 1., 0.]);
    vec_close(axis(&f.matrix, 2), [0., 0., 1.]);
    vec_close(axis(&f.matrix, 3), [2., 3., 4.]);
    close(f.length, 2.);
    close(f.plane_altitude, 1. / 2_f64.sqrt());
    close(f.transverse_sine, 1.);
    let mut reversed = plane();
    reversed.swap(1, 2);
    let reversed = segment_frame_counted([2., 3., 4.], [2., 5., 4.], reversed, &profile())
        .unwrap()
        .value;
    vec_close(axis(&reversed.matrix, 0), [-1., 0., 0.]);
    vec_close(axis(&reversed.matrix, 1), [0., 1., 0.]);
    vec_close(axis(&reversed.matrix, 2), [0., 0., -1.]);
}

#[test]
fn reflected_points_preserve_ordered_plane_cross_sign_and_right_handed_frame() {
    // Reflect Z coordinates: ordered plane normal changes +X to -X.
    let reflected = plane().map(|p| [p[0], p[1], -p[2]]);
    let f = segment_frame_counted([0., 0., 0.], [0., 1., 0.], reflected, &profile())
        .unwrap()
        .value;
    vec_close(axis(&f.matrix, 0), [-1., 0., 0.]);
    vec_close(axis(&f.matrix, 1), [0., 1., 0.]);
    vec_close(axis(&f.matrix, 2), [0., 0., -1.]);
}

#[test]
fn oblique_plane_hint_is_orthogonalized_without_demanding_perpendicular_input() {
    let f = segment_frame_counted(
        [0., 0., 0.],
        [0., 2., 0.],
        [[0., 0., 0.], [0., 0., 1.], [3., -1., 0.]],
        &profile(),
    )
    .unwrap()
    .value;
    // The ordered normal is (1,3,0), with transverse sine 1/sqrt(10).
    vec_close(axis(&f.matrix, 0), [1., 0., 0.]);
    vec_close(axis(&f.matrix, 1), [0., 1., 0.]);
    vec_close(axis(&f.matrix, 2), [0., 0., 1.]);
    close(f.transverse_sine, 1. / 10_f64.sqrt());
}

#[test]
fn composition_uses_column_vector_order_and_admits_finite_singular_poses() {
    let mut translate = I;
    translate[12] = 3.;
    translate[13] = 4.;
    let rotate = [
        0., 1., 0., 0., -1., 0., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
    ];
    let a = compose_affine_counted(&translate, &rotate, &profile())
        .unwrap()
        .value;
    let b = compose_affine_counted(&rotate, &translate, &profile())
        .unwrap()
        .value;
    vec_close(axis(&a, 3), [3., 4., 0.]);
    vec_close(axis(&b, 3), [-4., 3., 0.]);
    vec_close(axis(&a, 0), [0., 1., 0.]);
    let mut collapse = I;
    collapse[0] = 0.;
    assert_eq!(
        compose_affine_counted(&I, &collapse, &profile())
            .unwrap()
            .value,
        collapse
    );
}

#[test]
fn invalid_zero_parallel_and_unresolved_inputs_refuse_without_fallback() {
    for (y, x) in [
        ([0.; 3], [1., 0., 0.]),
        ([0., 1., 0.], [0.; 3]),
        ([0., 1., 0.], [0., 2., 0.]),
        ([0., 1., 0.], [1e-14, 1., 0.]),
    ] {
        assert!(frame_from_y_x_counted([0.; 3], y, x, &profile()).is_err());
    }
    assert!(
        frame_from_y_x_counted([f64::NAN, 0., 0.], [0., 1., 0.], [1., 0., 0.], &profile()).is_err()
    );
    assert!(segment_frame_counted([0.; 3], [0.; 3], plane(), &profile()).is_err());
    assert!(
        segment_frame_counted(
            [0.; 3],
            [0., 1., 0.],
            [[0.; 3], [1., 0., 0.], [2., 0., 0.]],
            &profile()
        )
        .is_err()
    );
    assert!(
        segment_frame_counted(
            [0.; 3],
            [0., 1., 0.],
            [[0.; 3], [1., 0., 0.], [0., 0., 1.]],
            &profile()
        )
        .is_err()
    );
}

#[test]
fn physical_thresholds_use_extent_and_refuse_nonrepresentable_arithmetic() {
    let source = segment_frame_counted([0.; 3], [0., 1., 0.], plane(), &profile())
        .unwrap()
        .value;
    let shift = |p: [f64; 3]| p.map(|v| v + 1e8);
    let moved = segment_frame_counted(
        shift([0.; 3]),
        shift([0., 1., 0.]),
        plane().map(shift),
        &profile(),
    )
    .unwrap()
    .value;
    close(source.length, moved.length);
    close(source.plane_altitude, moved.plane_altitude);
    for c in 0..3 {
        vec_close(axis(&source.matrix, c), axis(&moved.matrix, c));
    }
    let tiny = 1e-12;
    assert!(segment_frame_counted([0.; 3], [0., tiny, 0.], plane(), &profile()).is_err());
    let mut permissive = profile();
    permissive.position_tolerance = 0.;
    permissive.relative_tolerance = 1e-12;
    let f = segment_frame_counted(
        [0.; 3],
        [0., tiny, 0.],
        plane().map(|p| p.map(|v| v * tiny)),
        &permissive,
    )
    .unwrap()
    .value;
    assert!(f.length > 0. && f.plane_altitude > 0.);
    // The raw plane cross product would underflow/overflow at these scales.
    for scale in [1e-200, 1e200] {
        let f = segment_frame_counted(
            [0.; 3],
            [0., scale, 0.],
            plane().map(|p| p.map(|v| v * scale)),
            &permissive,
        )
        .unwrap()
        .value;
        close(f.length / scale, 1.);
        close(f.plane_altitude / scale, 1. / 2_f64.sqrt());
    }
    assert!(
        segment_frame_counted([-f64::MAX, 0., 0.], [f64::MAX, 1., 0.], plane(), &profile())
            .is_err()
    );
    let mut huge = I;
    huge[0] = f64::MAX;
    let mut twice = I;
    twice[0] = 2.;
    assert!(compose_affine_counted(&huge, &twice, &profile()).is_err());
    let mut projective = I;
    projective[3] = 0.1;
    assert!(compose_affine_counted(&projective, &I, &profile()).is_err());
    let mut overflow_tolerance = profile();
    overflow_tolerance.position_tolerance = f64::MAX;
    overflow_tolerance.relative_tolerance = 0.5;
    assert_eq!(
        segment_frame_counted([0.; 3], [0., 1e308, 0.], plane(), &overflow_tolerance)
            .unwrap_err()
            .code,
        "numeric_range"
    );
}

#[test]
fn each_counted_operation_has_exact_and_one_less_total_budget_boundaries() {
    let p = profile();
    let count = frame_from_y_x_counted([0.; 3], [0., 1., 0.], [1., 0., 0.], &p)
        .unwrap()
        .work_used;
    // Independent stage counts: three input vectors + ten frame stages.
    assert_eq!(count, 13);
    for max_work in [0, count - 1] {
        let p = MeshProfile {
            max_work,
            ..p.clone()
        };
        assert_eq!(
            frame_from_y_x_counted([0.; 3], [0., 1., 0.], [1., 0., 0.], &p)
                .unwrap_err()
                .code,
            "work_limit"
        );
    }
    assert_eq!(
        frame_from_y_x_counted(
            [0.; 3],
            [0., 1., 0.],
            [1., 0., 0.],
            &MeshProfile {
                max_work: count,
                ..p.clone()
            }
        )
        .unwrap()
        .work_used,
        count
    );
    let count = segment_frame_counted([0.; 3], [0., 1., 0.], plane(), &p)
        .unwrap()
        .work_used;
    // Five inputs + sixteen geometric stages + the shared ten-stage frame.
    assert_eq!(count, 31);
    for max_work in [0, count - 1] {
        let p = MeshProfile {
            max_work,
            ..p.clone()
        };
        assert_eq!(
            segment_frame_counted([0.; 3], [0., 1., 0.], plane(), &p)
                .unwrap_err()
                .code,
            "work_limit"
        );
    }
    assert_eq!(
        segment_frame_counted(
            [0.; 3],
            [0., 1., 0.],
            plane(),
            &MeshProfile {
                max_work: count,
                ..p.clone()
            }
        )
        .unwrap()
        .work_used,
        count
    );
    let count = compose_affine_counted(&I, &I, &p).unwrap().work_used;
    assert_eq!(count, 3);
    for max_work in [0, count - 1] {
        let p = MeshProfile {
            max_work,
            ..p.clone()
        };
        assert_eq!(
            compose_affine_counted(&I, &I, &p).unwrap_err().code,
            "work_limit"
        );
    }
    assert_eq!(
        compose_affine_counted(
            &I,
            &I,
            &MeshProfile {
                max_work: count,
                ..p
            }
        )
        .unwrap()
        .work_used,
        count
    );
}
