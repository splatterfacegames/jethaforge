use std::f64::consts::TAU;
use tools_frontend_geometry::boundary::{
    CurveLoop, CurveTopologyTolerance, DirectedCurve, validate_curve_chain_in_region,
};
use tools_frontend_geometry::{Curve, GeometryError, Point2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn d(curve: Curve) -> DirectedCurve {
    DirectedCurve {
        curve,
        reversed: false,
    }
}
fn line(a: (f64, f64), b: (f64, f64)) -> DirectedCurve {
    d(Curve::line(p(a.0, a.1), p(b.0, b.1)))
}
fn profile() -> CurveTopologyTolerance {
    CurveTopologyTolerance {
        positional_m: 1e-7,
        length_m: 1e-8,
        max_depth: 32,
    }
}
fn polygon(points: &[(f64, f64)]) -> CurveLoop {
    CurveLoop {
        curves: points
            .iter()
            .enumerate()
            .map(|(i, &a)| line(a, points[(i + 1) % points.len()]))
            .collect(),
    }
}
fn square() -> CurveLoop {
    polygon(&[(0., 0.), (1., 0.), (1., 1.), (0., 1.)])
}
fn circle(radius: f64, clockwise: bool) -> CurveLoop {
    CurveLoop {
        curves: vec![d(Curve::circular_arc(
            p(0., 0.),
            radius,
            0.,
            if clockwise { -TAU } else { TAU },
        )
        .unwrap())],
    }
}
fn check(
    region: &CurveLoop,
    holes: &[CurveLoop],
    chain: &[DirectedCurve],
) -> Result<(), GeometryError> {
    validate_curve_chain_in_region(region, holes, chain, profile())
}

#[test]
fn ordinary_v_legs_attach_in_the_middle_of_a_physical_edge() {
    let region = polygon(&[(0., 0.), (0.4, 0.), (0.4, 0.6), (0., 0.6)]);
    for mouth_x in [0.15, 0.25] {
        check(&region, &[], &[line((0.2, 0.2), (mouth_x, 0.6))]).unwrap();
    }
}

#[test]
fn cubic_legs_and_reversed_source_attach_to_a_line_edge() {
    let curve = Curve::cubic(p(0.5, 0.2), p(0.4, 0.4), p(0.7, 0.8), p(0.65, 1.));
    check(&square(), &[], &[d(curve.clone())]).unwrap();
    check(
        &square(),
        &[],
        &[DirectedCurve {
            curve,
            reversed: true,
        }],
    )
    .unwrap();
}

#[test]
fn congruent_rotated_cubic_dart_legs_attach_without_moving_source() {
    let region = polygon(&[(0., 0.), (0.4, 0.), (0.4, 0.6), (0., 0.6)]);
    let apex = p(0.2, 0.2);
    let angle = 0.2_f64;
    for sign in [-1., 1.] {
        let rotate = |point: Point2| {
            let local = point - apex;
            let (sine, cosine) = (sign * angle).sin_cos();
            p(
                apex.x + cosine * local.x - sine * local.y,
                apex.y + sine * local.x + cosine * local.y,
            )
        };
        let curve = Curve::cubic(
            apex,
            rotate(p(0.2, 0.32)),
            rotate(p(0.22, 0.49)),
            rotate(p(0.2, 0.2 + 0.4 / angle.cos())),
        );
        let source = [d(curve)];
        let before = source.clone();
        check(&region, &[], &source).unwrap();
        assert_eq!(source, before);
    }
}

#[test]
fn line_incidence_remains_valid_under_finite_translation_and_scale() {
    for (origin, scale) in [(p(0., 0.), 1e-3), (p(100., -100.), 10.)] {
        let point = |x, y| (origin.x + scale * x, origin.y + scale * y);
        let region = polygon(&[point(0., 0.), point(1., 0.), point(1., 1.), point(0., 1.)]);
        check(&region, &[], &[line(point(0.5, 0.5), point(0.3, 1.))]).unwrap();
    }
}

#[test]
fn a_chain_gap_inside_positional_tolerance_is_not_silently_bridged() {
    let chain = [
        line((0.2, 0.2), (0.5, 0.5)),
        line((0.5 + 1e-9, 0.5), (0.8, 0.8)),
    ];
    assert!(matches!(
        check(&square(), &[], &chain),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn an_unrelated_invalid_hole_still_prevents_containment_qualification() {
    let hole = polygon(&[(2., 2.), (2., 3.), (3., 3.), (3., 2.)]);
    assert!(matches!(
        check(&square(), &[hole], &[line((0.2, 0.2), (0.8, 0.8))]),
        Err(GeometryError::HoleOutside { .. })
    ));
}

#[test]
fn both_endpoints_and_corner_attachments_are_allowed() {
    check(&square(), &[], &[line((0., 0.), (1., 1.))]).unwrap();
    check(
        &square(),
        &[],
        &[line((0.2, 1.), (0.5, 0.5)), line((0.5, 0.5), (0.8, 1.))],
    )
    .unwrap();
}

#[test]
fn radial_line_attaches_to_the_native_circular_boundary() {
    check(&circle(1., false), &[], &[line((0., 0.), (0.6, 0.8))]).unwrap();
}

#[test]
fn native_arc_chain_can_end_on_a_straight_boundary() {
    let chain = [d(Curve::circular_arc(
        p(0.5, 0.5),
        0.6,
        (5.0_f64 / 6.).acos(),
        0.15,
    )
    .unwrap())];
    check(&square(), &[], &chain).unwrap();
}

#[test]
fn tangent_attachment_without_a_separating_cone_is_an_honest_refusal() {
    let chain = [d(Curve::circular_arc(p(0.5, 0.5), 0.5, 0., 0.8).unwrap())];
    assert!(matches!(
        check(&square(), &[], &chain),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn cubic_boundary_incidence_is_found_without_a_display_polygon() {
    // x(t)=1-t and y(t)=3t(1-t); at t=0.3 the top is (0.7,0.63).
    let top = Curve::cubic(p(1., 0.), p(2. / 3., 1.), p(1. / 3., 1.), p(0., 0.));
    let region = CurveLoop {
        curves: vec![line((0., 0.), (1., 0.)), d(top.clone())],
    };
    check(
        &region,
        &[],
        &[d(Curve::line(p(0.7, 0.2), top.evaluate(0.3).unwrap()))],
    )
    .unwrap();
}

#[test]
fn holes_are_excluded_and_their_physical_edges_accept_endpoints() {
    let outer = circle(2., false);
    let holes = [circle(0.5, true)];
    check(&outer, &holes, &[line((1., 0.), (0.5, 0.))]).unwrap();
    assert!(check(&outer, &holes, &[line((-1., 0.), (1., 0.))]).is_err());
    assert!(check(&outer, &holes, &[line((0., 0.), (0.1, 0.))]).is_err());
}

#[test]
fn outside_chain_is_rejected_even_when_both_endpoints_attach() {
    let curve = Curve::cubic(p(0.2, 1.), p(0.3, 1.5), p(0.7, 1.5), p(0.8, 1.));
    assert!(check(&square(), &[], &[d(curve)]).is_err());
    assert!(check(&square(), &[], &[line((2., 2.), (3., 3.))]).is_err());
}

#[test]
fn boundary_overlap_and_internal_join_contact_are_rejected() {
    assert!(check(&square(), &[], &[line((0.2, 1.), (0.8, 1.))]).is_err());
    assert!(
        check(
            &square(),
            &[],
            &[line((0.2, 0.5), (0.5, 1.)), line((0.5, 1.), (0.8, 0.5))]
        )
        .is_err()
    );
}

#[test]
fn a_cubic_excursion_is_not_certified_from_its_inside_endpoints() {
    let curve = Curve::cubic(p(0.2, 0.5), p(0.3, 2.), p(0.7, 2.), p(0.8, 0.5));
    assert!(check(&square(), &[], &[d(curve)]).is_err());
}

#[test]
fn positional_band_does_not_grant_an_endpoint_exception() {
    for y in [1. + 1e-8, 1. - 1e-8] {
        assert!(check(&square(), &[], &[line((0.5, 0.5), (0.5, y))]).is_err());
    }
}

#[test]
fn material_self_crossings_do_not_change_the_containment_contract() {
    let chain = [
        line((0.2, 0.2), (0.8, 0.8)),
        line((0.8, 0.8), (0.2, 0.8)),
        line((0.2, 0.8), (0.8, 0.2)),
    ];
    check(&square(), &[], &chain).unwrap();
}

#[test]
fn disconnected_empty_closed_and_degenerate_chains_reject() {
    for chain in [
        vec![],
        vec![line((0.2, 0.2), (0.2, 0.2))],
        vec![line((0.2, 0.2), (0.5, 0.5)), line((0.5, 0.6), (0.8, 0.8))],
        vec![line((0.2, 0.2), (0.5, 0.5)), line((0.5, 0.5), (0.2, 0.2))],
    ] {
        assert!(check(&square(), &[], &chain).is_err());
    }
}

#[test]
fn invalid_region_and_nonfinite_source_cannot_receive_a_certificate() {
    let clockwise = polygon(&[(0., 0.), (0., 1.), (1., 1.), (1., 0.)]);
    assert!(check(&clockwise, &[], &[line((0.2, 0.2), (0.8, 0.8))]).is_err());
    let malformed = d(Curve::Line {
        start: Point2 { x: f64::NAN, y: 0. },
        end: p(0., 0.),
    });
    assert!(matches!(
        check(&CurveLoop { curves: vec![] }, &[], &[malformed]),
        Err(GeometryError::NonFinite { .. })
    ));
}

#[test]
fn depth_precision_and_size_limits_refuse_without_a_false_certificate() {
    let mut tolerance = profile();
    tolerance.max_depth = 0;
    assert!(matches!(
        validate_curve_chain_in_region(
            &circle(1., false),
            &[],
            &[line((0., 0.), (0.6, 0.8))],
            tolerance
        ),
        Err(GeometryError::NumericalLimit { .. })
    ));
    tolerance = profile();
    tolerance.positional_m = 1e-16;
    assert!(matches!(
        validate_curve_chain_in_region(&square(), &[], &[line((0.2, 0.2), (0.8, 0.8))], tolerance),
        Err(GeometryError::NumericalLimit { .. })
    ));
    let excessive = vec![line((0.2, 0.2), (0.8, 0.8)); 262_145];
    assert!(matches!(
        check(&square(), &[], &excessive),
        Err(GeometryError::NumericalLimit { .. })
    ));
}
