use std::f64::consts::{PI, TAU};
use tools_frontend_geometry::boundary::{
    CurveLoop, CurveTopologyTolerance, DirectedCurve, tessellate_loop, validate_curve_loop,
    validate_curve_region,
};
use tools_frontend_geometry::{Curve, GeometryError, Point2, Winding};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn directed(curve: Curve) -> DirectedCurve {
    DirectedCurve {
        curve,
        reversed: false,
    }
}
fn tolerance() -> CurveTopologyTolerance {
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
                let (nx, ny) = points[(i + 1) % points.len()];
                directed(Curve::line(p(x, y), p(nx, ny)))
            })
            .collect(),
    }
}
fn semicircle() -> CurveLoop {
    CurveLoop {
        curves: vec![
            directed(Curve::circular_arc(p(0., 0.), 0.5, 0., PI).unwrap()),
            directed(Curve::line(p(-0.5, 0.), p(0.5, 0.))),
        ],
    }
}

#[test]
fn closed_arc_line_loop_has_analytic_area_and_length() {
    let report =
        validate_curve_loop(&semicircle(), Winding::CounterClockwise, tolerance()).unwrap();
    assert!((report.area_m2 - PI * 0.125).abs() < 1e-13);
    assert!((report.length.value - (PI * 0.5 + 1.)).abs() <= report.length.error_bound + 1e-14);
}

#[test]
fn a_single_full_circle_is_a_valid_loop() {
    let boundary = CurveLoop {
        curves: vec![directed(
            Curve::circular_arc(p(2., -3.), 0.4, 0.2, TAU).unwrap(),
        )],
    };
    let report = validate_curve_loop(&boundary, Winding::CounterClockwise, tolerance()).unwrap();
    assert!((report.area_m2 - PI * 0.16).abs() < 1e-13);
    assert!((report.length.value - TAU * 0.4).abs() < 1e-13);
}

#[test]
fn true_corners_are_valid_and_reversal_changes_winding() {
    let rectangle = polygon(&[(0., 0.), (0.4, 0.), (0.4, 0.2), (0., 0.2)]);
    assert!(
        (validate_curve_loop(&rectangle, Winding::CounterClockwise, tolerance())
            .unwrap()
            .area_m2
            - 0.08)
            .abs()
            < 1e-14
    );
    let reversed = CurveLoop {
        curves: rectangle
            .curves
            .into_iter()
            .rev()
            .map(|mut c| {
                c.reversed = true;
                c
            })
            .collect(),
    };
    let report = validate_curve_loop(&reversed, Winding::Clockwise, tolerance()).unwrap();
    assert!((report.area_m2 + 0.08).abs() < 1e-14);
    assert!(matches!(
        validate_curve_loop(&reversed, Winding::CounterClockwise, tolerance()),
        Err(GeometryError::WrongWinding { .. })
    ));
}

#[test]
fn open_gap_and_empty_or_degenerate_loop_reject() {
    let mut boundary = semicircle();
    boundary.curves[1].curve = Curve::line(p(-0.499, 0.), p(0.5, 0.));
    assert!(validate_curve_loop(&boundary, Winding::CounterClockwise, tolerance()).is_err());
    assert!(
        validate_curve_loop(
            &CurveLoop { curves: vec![] },
            Winding::CounterClockwise,
            tolerance()
        )
        .is_err()
    );
    assert!(
        validate_curve_loop(
            &polygon(&[(0., 0.), (0.1, 0.), (0.2, 0.)]),
            Winding::CounterClockwise,
            tolerance()
        )
        .is_err()
    );
}

#[test]
fn nonadjacent_near_contact_and_crossing_reject() {
    let crossing = polygon(&[(0., 0.), (1., 1.), (0., 1.), (1., 0.)]);
    assert!(matches!(
        validate_curve_loop(&crossing, Winding::CounterClockwise, tolerance()),
        Err(GeometryError::SelfIntersection { .. })
    ));
    let gap = tolerance().positional_m * 0.2;
    let near_contact = polygon(&[(0., 0.), (1., 0.), (1., 1.), (0.5, gap), (0., 1.)]);
    assert!(validate_curve_loop(&near_contact, Winding::CounterClockwise, tolerance()).is_err());
}

#[test]
fn cubic_excursion_hidden_by_its_coarse_chord_rejects() {
    // Its endpoint polygon is a square; its upper edge crosses the lower edge twice.
    let boundary = CurveLoop {
        curves: vec![
            directed(Curve::line(p(0., 0.), p(1., 0.))),
            directed(Curve::line(p(1., 0.), p(1., 1.))),
            directed(Curve::cubic(p(1., 1.), p(0.8, -1.), p(0.2, -1.), p(0., 1.))),
            directed(Curve::line(p(0., 1.), p(0., 0.))),
        ],
    };
    assert!(validate_curve_loop(&boundary, Winding::CounterClockwise, tolerance()).is_err());
}

#[test]
fn curved_area_is_integrated_independently_of_display_segments() {
    // x=t, y=3t(1-t) encloses exactly one half square metre above its closing chord.
    let boundary = CurveLoop {
        curves: vec![
            directed(Curve::line(p(0., 0.), p(1., 0.))),
            directed(Curve::cubic(
                p(1., 0.),
                p(2. / 3., 1.),
                p(1. / 3., 1.),
                p(0., 0.),
            )),
        ],
    };
    let coarse = tessellate_loop(&boundary, 0.05, 32).unwrap();
    let fine = tessellate_loop(&boundary, 0.00001, 32).unwrap();
    assert!(fine.len() > coarse.len());
    let report = validate_curve_loop(&boundary, Winding::CounterClockwise, tolerance()).unwrap();
    assert!((report.area_m2 - 0.5).abs() < 1e-13);
    // Integral sqrt(1+9(1-2t)^2) dt = sqrt(10)/2 + asinh(3)/6.
    let exact_length = 1. + 10_f64.sqrt() / 2. + 3_f64.asinh() / 6.;
    assert!((report.length.value - exact_length).abs() <= report.length.error_bound + 1e-13);
    assert!(report.length.error_bound <= tolerance().length_m);
}

#[test]
fn tessellation_is_open_vertex_list_with_bounded_circle_error() {
    let boundary = semicircle();
    let points = tessellate_loop(&boundary, 0.0001, 32).unwrap();
    assert!(points.first().unwrap().distance_to(*points.last().unwrap()) > 0.0001);
    for pair in points
        .windows(2)
        .filter(|pair| pair[0].y > 1e-12 || pair[1].y > 1e-12)
    {
        let midpoint = (pair[0] + pair[1]) * 0.5;
        assert!(0.5 - midpoint.norm() <= 0.0001 + 1e-14);
    }
}

#[test]
fn exhausted_bounds_are_explicit_instead_of_accepting_coarse_geometry() {
    let mut limits = tolerance();
    limits.max_depth = 0;
    let looped = CurveLoop {
        curves: vec![directed(Curve::cubic(
            p(0., 0.),
            p(1., 1.),
            p(-1., 1.),
            p(0., 0.),
        ))],
    };
    assert!(matches!(
        validate_curve_loop(&looped, Winding::CounterClockwise, limits),
        Err(GeometryError::NumericalLimit { .. })
    ));
    assert!(matches!(
        tessellate_loop(&semicircle(), 1e-10, 0),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn invalid_tolerances_and_nonfinite_geometry_reject() {
    for positional_m in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(
            validate_curve_loop(
                &semicircle(),
                Winding::CounterClockwise,
                CurveTopologyTolerance {
                    positional_m,
                    ..tolerance()
                }
            )
            .is_err()
        );
    }
    assert!(tessellate_loop(&semicircle(), 0., 32).is_err());
    let boundary = CurveLoop {
        curves: vec![directed(Curve::line(
            p(0., 0.),
            Point2 { x: f64::NAN, y: 0. },
        ))],
    };
    assert!(validate_curve_loop(&boundary, Winding::CounterClockwise, tolerance()).is_err());
}

fn circle(center: Point2, radius: f64, clockwise: bool) -> CurveLoop {
    CurveLoop {
        curves: vec![directed(
            Curve::circular_arc(center, radius, 0., if clockwise { -TAU } else { TAU }).unwrap(),
        )],
    }
}

#[test]
fn region_certifies_curved_hole_with_signed_reports() {
    let reports = validate_curve_region(
        &circle(p(0., 0.), 1., false),
        &[circle(p(0.2, 0.), 0.1, true)],
        tolerance(),
    )
    .unwrap();
    assert_eq!(reports.len(), 2);
    assert!((reports[0].area_m2 - PI).abs() < 1e-13);
    assert!((reports[1].area_m2 + PI * 0.01).abs() < 1e-13);
}

#[test]
fn curved_hole_outside_and_nested_holes_are_diagnosed() {
    let outer = circle(p(0., 0.), 1., false);
    assert!(matches!(
        validate_curve_region(&outer, &[circle(p(2., 0.), 0.1, true)], tolerance()),
        Err(GeometryError::HoleOutside { hole_index: 0 })
    ));
    assert!(matches!(
        validate_curve_region(
            &outer,
            &[circle(p(0., 0.), 0.4, true), circle(p(0., 0.), 0.1, true)],
            tolerance()
        ),
        Err(GeometryError::OverlappingHoles {
            first_hole: 0,
            second_hole: 1
        })
    ));
}

#[test]
fn nearly_tangent_arc_hole_needs_proved_clearance() {
    let outer = circle(p(0., 0.), 1., false);
    let clearance = tolerance().positional_m;
    assert!(
        validate_curve_region(
            &outer,
            &[circle(p(0.8 - clearance * 20., 0.), 0.2, true)],
            tolerance()
        )
        .is_ok()
    );
    assert!(
        validate_curve_region(
            &outer,
            &[circle(p(0.8 - clearance * 0.2, 0.), 0.2, true)],
            tolerance()
        )
        .is_err()
    );
    assert!(matches!(
        validate_curve_region(&outer, &[circle(p(0.81, 0.), 0.2, true)], tolerance()),
        Err(GeometryError::LoopIntersection { .. })
    ));
}

#[test]
fn overlapping_curved_holes_reject_even_when_centers_are_inside() {
    let outer = circle(p(0., 0.), 1., false);
    assert!(matches!(
        validate_curve_region(
            &outer,
            &[
                circle(p(-0.15, 0.), 0.2, true),
                circle(p(0.15, 0.), 0.2, true)
            ],
            tolerance()
        ),
        Err(GeometryError::OverlappingHoles {
            first_hole: 0,
            second_hole: 1
        })
    ));
}

#[test]
fn a_closed_cubic_remains_a_polygon_at_coarse_display_tolerance() {
    let boundary = CurveLoop {
        curves: vec![directed(Curve::cubic(
            p(0., 0.),
            p(1., 0.),
            p(0., 1.),
            p(0., 0.),
        ))],
    };
    let points = tessellate_loop(&boundary, 10., 32).unwrap();
    assert!(points.len() >= 3);
    assert!(points.windows(2).all(|pair| pair[0] != pair[1]));
}

#[test]
fn tiny_authored_gap_requires_explicit_repair_even_inside_topology_tolerance() {
    let mut boundary = semicircle();
    boundary.curves[1].curve = Curve::line(p(-0.5 + 1e-8, 0.), p(0.5, 0.));
    assert!(matches!(
        validate_curve_loop(&boundary, Winding::CounterClockwise, tolerance()),
        Err(GeometryError::NumericalLimit {
            operation: "curve loop endpoint gap",
            ..
        })
    ));
}

#[test]
fn inadequate_coordinate_precision_is_reported() {
    let boundary = polygon(&[
        (1e12, 1e12),
        (1e12 + 1., 1e12),
        (1e12 + 1., 1e12 + 1.),
        (1e12, 1e12 + 1.),
    ]);
    assert!(matches!(
        validate_curve_loop(&boundary, Winding::CounterClockwise, tolerance()),
        Err(GeometryError::NumericalLimit {
            operation: "curve loop coordinate precision",
            ..
        })
    ));
}

#[test]
fn tiny_endpoint_roundoff_cannot_hide_a_distant_shallow_crossing() {
    let boundary = CurveLoop {
        curves: vec![
            directed(Curve::line(p(-1000., -1e-5), p(0., 0.))),
            directed(Curve::line(p(0., -1e-12), p(-1000., 1e-5))),
            directed(Curve::line(p(-1000., 1e-5), p(-1000., 1000.))),
            directed(Curve::line(p(-1000., 1000.), p(-2000., 1000.))),
            directed(Curve::line(p(-2000., 1000.), p(-2000., -1000.))),
            directed(Curve::line(p(-2000., -1000.), p(-1000., -1e-5))),
        ],
    };
    // First two lines cross approximately 50 micrometres from the intended join.
    assert!(validate_curve_loop(&boundary, Winding::CounterClockwise, tolerance()).is_err());
}

#[test]
fn unrepresentable_intermediate_flatness_never_becomes_a_display_certificate() {
    let boundary = CurveLoop {
        curves: vec![
            directed(Curve::line(p(-1e200, 0.), p(1e200, 0.))),
            directed(Curve::cubic(
                p(1e200, 0.),
                p(1e200, 1e200),
                p(-1e200, 1e200),
                p(-1e200, 0.),
            )),
        ],
    };
    assert!(tessellate_loop(&boundary, 1e190, 32).is_err());
}

#[test]
fn total_length_bound_includes_accumulation_across_many_authored_spans() {
    let mut points = Vec::new();
    for i in 0..100 {
        points.push((i as f64 / 100., 0.));
    }
    for i in 0..100 {
        points.push((1., i as f64 / 100.));
    }
    for i in 0..100 {
        points.push((1. - i as f64 / 100., 1.));
    }
    for i in 0..100 {
        points.push((0., 1. - i as f64 / 100.));
    }
    let report =
        validate_curve_loop(&polygon(&points), Winding::CounterClockwise, tolerance()).unwrap();
    assert!(
        (report.length.value - 4.).abs() <= report.length.error_bound,
        "exact square perimeter escaped reported interval: {:?}",
        report.length
    );
}
