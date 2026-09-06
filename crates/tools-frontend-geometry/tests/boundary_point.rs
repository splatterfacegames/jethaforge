use std::f64::consts::TAU;
use tools_frontend_geometry::boundary::{
    CurveLoop, CurveTopologyTolerance, DirectedCurve, PointLocation, classify_point_in_region,
};
use tools_frontend_geometry::{Curve, GeometryError, Point2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn directed(curve: Curve) -> DirectedCurve {
    DirectedCurve {
        curve,
        reversed: false,
    }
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
            .map(|(i, &(x, y))| {
                let (next_x, next_y) = points[(i + 1) % points.len()];
                directed(Curve::line(p(x, y), p(next_x, next_y)))
            })
            .collect(),
    }
}
fn square() -> CurveLoop {
    polygon(&[(0., 0.), (1., 0.), (1., 1.), (0., 1.)])
}
fn circle(center: Point2, radius: f64, clockwise: bool) -> CurveLoop {
    CurveLoop {
        curves: vec![directed(
            Curve::circular_arc(center, radius, 0., if clockwise { -TAU } else { TAU }).unwrap(),
        )],
    }
}
fn parabolic_region() -> CurveLoop {
    CurveLoop {
        curves: vec![
            directed(Curve::line(p(0., 0.), p(1., 0.))),
            directed(Curve::cubic(
                p(1., 0.),
                p(2. / 3., 1.),
                p(1. / 3., 1.),
                p(0., 0.),
            )),
        ],
    }
}

#[test]
fn line_region_distinguishes_inside_outside_edges_and_corners() {
    let region = square();
    for (point, expected) in [
        (p(0.5, 0.5), PointLocation::Inside),
        (p(-0.1, 0.5), PointLocation::Outside),
        (p(0.5, 0.), PointLocation::Boundary),
        (p(1., 1.), PointLocation::Boundary),
    ] {
        assert_eq!(
            classify_point_in_region(&region, &[], point, profile()).unwrap(),
            expected
        );
    }
}

#[test]
fn circular_region_uses_the_native_arc() {
    let region = circle(p(0., 0.), 1., false);
    for (point, expected) in [
        (p(0., 0.), PointLocation::Inside),
        (p(0.7, 0.7), PointLocation::Inside),
        (p(0.8, 0.8), PointLocation::Outside),
        (p(1., 0.), PointLocation::Boundary),
        (p(0.6, 0.8), PointLocation::Boundary),
    ] {
        assert_eq!(
            classify_point_in_region(&region, &[], point, profile()).unwrap(),
            expected
        );
    }
}

#[test]
fn cubic_region_cannot_be_replaced_by_its_endpoint_chord() {
    // x=t, y=3t(1-t): height at x=1/2 is exactly 3/4.
    let region = parabolic_region();
    assert_eq!(
        classify_point_in_region(&region, &[], p(0.5, 0.5), profile()).unwrap(),
        PointLocation::Inside
    );
    assert_eq!(
        classify_point_in_region(&region, &[], p(0.5, 0.8), profile()).unwrap(),
        PointLocation::Outside
    );
    assert_eq!(
        classify_point_in_region(&region, &[], p(0.5, 0.75), profile()).unwrap(),
        PointLocation::Boundary
    );
}

#[test]
fn a_hole_is_outside_and_its_curve_is_boundary() {
    let outer = circle(p(0., 0.), 1., false);
    let holes = [circle(p(0.3, 0.), 0.2, true)];
    assert_eq!(
        classify_point_in_region(&outer, &holes, p(0., 0.), profile()).unwrap(),
        PointLocation::Inside
    );
    assert_eq!(
        classify_point_in_region(&outer, &holes, p(0.3, 0.), profile()).unwrap(),
        PointLocation::Outside
    );
    assert_eq!(
        classify_point_in_region(&outer, &holes, p(0.5, 0.), profile()).unwrap(),
        PointLocation::Boundary
    );
}

#[test]
fn curved_hole_classification_is_independent_of_boundary_direction() {
    let outer = polygon(&[(-1., -1.), (2., -1.), (2., 2.), (-1., 2.)]);
    let mut hole = parabolic_region();
    hole.curves.reverse();
    for curve in &mut hole.curves {
        curve.reversed = true;
    }
    assert_eq!(
        classify_point_in_region(&outer, &[hole.clone()], p(0.5, 0.5), profile()).unwrap(),
        PointLocation::Outside
    );
    assert_eq!(
        classify_point_in_region(&outer, &[hole], p(0.5, 0.8), profile()).unwrap(),
        PointLocation::Inside
    );
}

#[test]
fn positional_contact_band_is_explicit_on_both_sides_of_a_line() {
    let eps = profile().positional_m;
    for point in [p(0.5, eps * 0.25), p(0.5, -eps * 0.25)] {
        assert_eq!(
            classify_point_in_region(&square(), &[], point, profile()).unwrap(),
            PointLocation::Boundary
        );
    }
    assert_eq!(
        classify_point_in_region(&square(), &[], p(0.5, eps * 4.), profile()).unwrap(),
        PointLocation::Inside
    );
    assert_eq!(
        classify_point_in_region(&square(), &[], p(0.5, -eps * 4.), profile()).unwrap(),
        PointLocation::Outside
    );
}

#[test]
fn uncertain_clearance_never_becomes_qualified_inside() {
    let limits = CurveTopologyTolerance {
        max_depth: 0,
        ..profile()
    };
    let result = classify_point_in_region(&square(), &[], p(0.5, limits.positional_m), limits);
    assert!(
        matches!(result, Err(GeometryError::NumericalLimit { .. })),
        "{result:?}"
    );
}

#[test]
fn a_known_hole_contact_can_resolve_an_uncertain_outer_band_threshold() {
    let eps = profile().positional_m;
    let hole = polygon(&[
        (0.25, 1.5 * eps),
        (0.25, 0.5),
        (0.75, 0.5),
        (0.75, 1.5 * eps),
    ]);
    // Outer distance is exactly the classification threshold; distance to the
    // hole's lower edge is only half the band width and certifies Boundary.
    let result = classify_point_in_region(
        &square(),
        &[hole],
        p(0.5, eps),
        CurveTopologyTolerance {
            max_depth: 0,
            ..profile()
        },
    )
    .unwrap();
    assert_eq!(result, PointLocation::Boundary);
}

#[test]
fn complete_topology_validation_precedes_apparently_obvious_classification() {
    let crossing = polygon(&[(0., 0.), (1., 1.), (0., 1.), (1., 0.)]);
    assert!(classify_point_in_region(&crossing, &[], p(10., 10.), profile()).is_err());
    let outside_hole = circle(p(3., 3.), 0.1, true);
    assert!(classify_point_in_region(&square(), &[outside_hole], p(0.5, 0.5), profile()).is_err());
    let wrong_winding = circle(p(0., 0.), 1., true);
    assert!(classify_point_in_region(&wrong_winding, &[], p(0., 0.), profile()).is_err());
}

#[test]
fn nonfinite_query_rejects_before_invalid_region_work() {
    let invalid = CurveLoop { curves: vec![] };
    for point in [
        Point2 { x: f64::NAN, y: 0. },
        Point2 {
            x: 0.,
            y: f64::INFINITY,
        },
    ] {
        assert!(matches!(
            classify_point_in_region(&invalid, &[], point, profile()),
            Err(GeometryError::NonFinite { .. })
        ));
    }
}

#[test]
fn query_precision_and_region_depth_limits_are_explicit() {
    assert!(matches!(
        classify_point_in_region(&square(), &[], p(1e300, 1e300), profile()),
        Err(GeometryError::NumericalLimit { .. }) | Err(GeometryError::NonFinite { .. })
    ));
    assert!(matches!(
        classify_point_in_region(
            &circle(p(0., 0.), 1., false),
            &[],
            p(0., 0.),
            CurveTopologyTolerance {
                max_depth: 0,
                ..profile()
            }
        ),
        Err(GeometryError::NumericalLimit { .. })
    ));
    assert!(
        classify_point_in_region(
            &square(),
            &[],
            p(0.5, 0.5),
            CurveTopologyTolerance {
                positional_m: 0.,
                ..profile()
            }
        )
        .is_err()
    );
}
