use tools_frontend_geometry::{
    Affine2, Curve, Easing, GeometryError, Point2, Polygon, SeamCorrespondence, SeamDirection,
    SegmentIntersection, Tolerance, Winding, segment_intersection,
};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}

fn point_polyline_distance(point: Point2, polyline: &[Point2]) -> f64 {
    polyline
        .windows(2)
        .map(|segment| {
            let direction = segment[1] - segment[0];
            let denominator = direction.dot(direction);
            let fraction = if denominator == 0.0 {
                0.0
            } else {
                ((point - segment[0]).dot(direction) / denominator).clamp(0.0, 1.0)
            };
            point.distance_to(segment[0] + direction * fraction)
        })
        .fold(f64::INFINITY, f64::min)
}

fn tolerance() -> Tolerance {
    Tolerance::new(1e-9, 1e-12, 32).unwrap()
}

#[test]
fn rejects_non_finite_coordinates_and_tolerances() {
    assert!(matches!(
        Point2::new(f64::NAN, 0.0),
        Err(GeometryError::NonFinite { .. })
    ));
    assert!(matches!(
        Tolerance::new(0.0, 1e-12, 8),
        Err(GeometryError::InvalidTolerance { .. })
    ));
}

#[test]
fn public_domain_operations_revalidate_manually_constructed_non_finite_values() {
    let raw_nan = Point2 {
        x: f64::NAN,
        y: 0.0,
    };
    let invalid_arc = Curve::CircularArc {
        center: p(0.0, 0.0),
        radius: f64::NAN,
        start_angle: 0.0,
        sweep_angle: 1.0,
    };
    assert!(matches!(
        invalid_arc.length(1e-6, 8),
        Err(GeometryError::NonFinite { .. })
    ));
    assert!(matches!(
        Polygon::new(vec![raw_nan, p(1.0, 0.0), p(0.0, 1.0)], vec![], tolerance()),
        Err(GeometryError::NonFinite { .. })
    ));
}

#[test]
fn unit_square_has_counterclockwise_winding_and_one_square_metre_area() {
    let square = Polygon::new(
        vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)],
        vec![],
        tolerance(),
    )
    .unwrap();
    assert_eq!(square.outer_winding(), Winding::CounterClockwise);
    assert!((square.area().unwrap() - 1.0).abs() < 1e-12);
}

#[test]
fn polygon_rejects_self_intersection_and_wrong_hole_winding() {
    let bow_tie = vec![p(0.0, 0.0), p(1.0, 1.0), p(0.0, 1.0), p(1.0, 0.0)];
    assert!(matches!(
        Polygon::new(bow_tie, vec![], tolerance()),
        Err(GeometryError::SelfIntersection { .. })
    ));

    let hole_ccw = vec![p(0.2, 0.2), p(0.8, 0.2), p(0.8, 0.8), p(0.2, 0.8)];
    assert!(matches!(
        Polygon::new(
            vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)],
            vec![hole_ccw],
            tolerance()
        ),
        Err(GeometryError::WrongWinding { .. })
    ));
}

#[test]
fn polygon_holes_subtract_area_and_segment_intersections_distinguish_crossings() {
    let clockwise_hole = vec![p(0.2, 0.2), p(0.2, 0.8), p(0.8, 0.8), p(0.8, 0.2)];
    let polygon = Polygon::new(
        vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)],
        vec![clockwise_hole],
        tolerance(),
    )
    .unwrap();
    assert!((polygon.area().unwrap() - 0.64).abs() < 1e-12);
    assert_eq!(
        segment_intersection(
            p(0.0, 0.0),
            p(1.0, 1.0),
            p(0.0, 1.0),
            p(1.0, 0.0),
            tolerance()
        )
        .unwrap(),
        Some(SegmentIntersection::Point(p(0.5, 0.5)))
    );
    assert_eq!(
        segment_intersection(
            p(0.0, 0.0),
            p(1.0, 0.0),
            p(0.0, 1.0),
            p(1.0, 1.0),
            tolerance()
        )
        .unwrap(),
        None
    );
}

#[test]
fn cubic_evaluates_endpoints_tangents_and_bounded_adaptive_length() {
    let cubic = Curve::cubic(p(0.0, 0.0), p(0.0, 1.0), p(1.0, 1.0), p(1.0, 0.0));
    assert_eq!(cubic.evaluate(0.0).unwrap(), p(0.0, 0.0));
    assert_eq!(cubic.evaluate(1.0).unwrap(), p(1.0, 0.0));
    assert_eq!(cubic.tangent(0.0, tolerance()).unwrap(), p(0.0, 1.0));
    assert_eq!(cubic.tangent(1.0, tolerance()).unwrap(), p(0.0, -1.0));
    let estimate = cubic.length(1e-8, 40).unwrap();
    assert!(estimate.value > 1.9 && estimate.value < 2.1);
    assert!(estimate.error_bound <= 1e-8);
}

#[test]
fn circular_arc_has_known_length_and_flattening_error_bound() {
    let arc = Curve::circular_arc(p(0.0, 0.0), 2.0, 0.0, std::f64::consts::FRAC_PI_2).unwrap();
    let length = arc.length(1e-12, 8).unwrap();
    assert!((length.value - std::f64::consts::PI).abs() < 1e-12);
    assert_eq!(length.error_bound, 0.0);
    let polyline = arc.flatten(0.01, 32).unwrap();
    assert_eq!(polyline.first(), Some(&p(2.0, 0.0)));
    assert!(polyline.last().unwrap().distance_to(p(0.0, 2.0)) < 1e-12);
}

#[test]
fn curve_bounds_include_cubic_extrema_and_arc_cardinal_points() {
    let cubic = Curve::cubic(p(0.0, 0.0), p(0.0, 2.0), p(1.0, 2.0), p(1.0, 0.0));
    let cubic_bounds = cubic.bounds().unwrap();
    assert!((cubic_bounds.max.y - 1.5).abs() < 1e-12);

    let arc = Curve::circular_arc(p(0.0, 0.0), 3.0, 0.0, std::f64::consts::PI).unwrap();
    let arc_bounds = arc.bounds().unwrap();
    assert!(arc_bounds.contains(p(0.0, 3.0), tolerance()).unwrap());
    assert!((arc_bounds.min.x + 3.0).abs() < 1e-12);
    assert!((arc_bounds.max.x - 3.0).abs() < 1e-12);
}

#[test]
fn transforms_keep_limb_length_and_width_changes_independent() {
    let horizontal_width = Curve::line(p(0.0, 0.0), p(0.4, 0.0));
    let vertical_limb = Curve::line(p(0.0, 0.0), p(0.0, 0.7));
    let lengthened_only = Affine2::scale(1.0, 1.5).unwrap();
    assert!(
        (horizontal_width
            .transform(&lengthened_only, tolerance())
            .unwrap()
            .length(1e-12, 1)
            .unwrap()
            .value
            - 0.4)
            .abs()
            < 1e-12
    );
    assert!(
        (vertical_limb
            .transform(&lengthened_only, tolerance())
            .unwrap()
            .length(1e-12, 1)
            .unwrap()
            .value
            - 1.05)
            .abs()
            < 1e-12
    );
}

#[test]
fn circular_arcs_reject_non_uniform_scaling_but_accept_uniform_scaling() {
    let arc = Curve::circular_arc(p(0.0, 0.0), 1.0, 0.0, std::f64::consts::PI).unwrap();
    assert!(matches!(
        arc.transform(&Affine2::scale(2.0, 1.0).unwrap(), tolerance()),
        Err(GeometryError::NonSimilarityTransform)
    ));
    let scaled = arc
        .transform(&Affine2::scale(2.0, 2.0).unwrap(), tolerance())
        .unwrap();
    assert!((scaled.length(1e-12, 1).unwrap().value - 2.0 * std::f64::consts::PI).abs() < 1e-12);
}

#[test]
fn seam_correspondence_preserves_direction_and_declared_easing() {
    let seam = SeamCorrespondence::new(
        1.0,
        1.5,
        SeamDirection::Reversed,
        Easing::Power { exponent: 2.0 },
    )
    .unwrap();
    let correspondence = seam.map_fraction(0.5).unwrap();
    assert!((correspondence.source_arclength - 0.5).abs() < 1e-12);
    assert!((correspondence.target_arclength - 1.125).abs() < 1e-12);
    assert!((seam.map_fraction(0.0).unwrap().target_arclength - 1.5).abs() < 1e-12);
    assert!((seam.map_fraction(1.0).unwrap().target_arclength - 0.0).abs() < 1e-12);
}

#[test]
fn degenerate_curves_and_impossible_flattening_are_explicit_errors() {
    let point_line = Curve::line(p(0.0, 0.0), p(0.0, 0.0));
    assert!(matches!(
        point_line.tangent(0.0, tolerance()),
        Err(GeometryError::DegenerateCurve)
    ));
    let cubic = Curve::cubic(p(0.0, 0.0), p(0.0, 100.0), p(1.0, -100.0), p(1.0, 0.0));
    assert!(matches!(
        cubic.flatten(1e-14, 0),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn flattening_collinear_backtracking_cubic_obeys_deviation_to_segments() {
    let cubic = Curve::cubic(p(0.0, 0.0), p(2.0, 0.0), p(2.0, 0.0), p(1.0, 0.0));
    let flattened = cubic.flatten(0.001, 32).unwrap();
    assert!(flattened.len() > 2);
    assert!(point_polyline_distance(cubic.evaluate(0.5).unwrap(), &flattened) <= 0.001);
}

#[test]
fn small_parallel_segments_farther_than_tolerance_do_not_overlap() {
    let small_tolerance = Tolerance::new(1e-6, 0.0, 32).unwrap();
    assert_eq!(
        segment_intersection(
            p(0.0, 0.0),
            p(0.001, 0.0),
            p(0.0, 0.0001),
            p(0.001, 0.0001),
            small_tolerance,
        )
        .unwrap(),
        None
    );
}

#[test]
fn small_polygon_area_uses_a_square_metre_tolerance() {
    let micrometre_tolerance = Tolerance::new(1e-6, 0.0, 32).unwrap();
    let square = Polygon::new(
        vec![p(0.0, 0.0), p(0.001, 0.0), p(0.001, 0.001), p(0.0, 0.001)],
        vec![],
        micrometre_tolerance,
    )
    .unwrap();
    assert!((square.area().unwrap() - 1e-6).abs() < 1e-15);
}
