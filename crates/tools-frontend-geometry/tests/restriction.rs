use tools_frontend_geometry::curve_ops::{
    ComposedCurveSpan, ParameterInterval, restrict_composed_curve,
};
use tools_frontend_geometry::{Curve, GeometryError, Point2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn range(start: f64, end: f64) -> ParameterInterval {
    ParameterInterval { start, end }
}
fn span(curve: Curve, base: ParameterInterval, fractions: ParameterInterval) -> ComposedCurveSpan {
    ComposedCurveSpan {
        curve,
        base,
        fractions,
    }
}

#[test]
fn nested_line_preserves_the_declared_width_instead_of_subtracting_rounded_endpoints() {
    let source = span(
        Curve::line(p(0., 0.), p(1., 0.)),
        range(0.2, 0.8),
        range(0.3, 0.3001),
    );
    let result = restrict_composed_curve(&source, 1e-12, 24).unwrap();
    // Independent exact-binary rational oracle, rounded down/up to f64.
    let lower = 5.999999999999339e-5;
    let upper = 5.99999999999934e-5;
    assert!(result.source_length.value - result.source_length.error_bound <= lower);
    assert!(result.source_length.value + result.source_length.error_bound >= upper);
    assert_eq!(result.source, source);
    let materialized = match result.geometry {
        Curve::Line { start, end } => end.x - start.x,
        _ => panic!("line kind changed"),
    };
    assert!(
        (materialized - result.source_length.value).abs()
            <= result.first_derivative_error_m + result.source_length.error_bound
    );
    assert!(result.first_derivative_error_m > 0.);
}

#[test]
fn original_fraction_map_is_retained_when_its_native_endpoints_round_together() {
    let source = span(
        Curve::line(p(0., 0.), p(1., 0.)),
        range(0.5, 0.75),
        range(0.5, 0.5000000000000001),
    );
    let result = restrict_composed_curve(&source, 1e-12, 24).unwrap();
    assert!(result.source_length.value > 0.);
    assert_eq!(result.source, source);
    assert!(
        result.first_derivative_error_m
            >= result.source_length.value - result.source_length.error_bound
    );
}

#[test]
fn full_identity_has_no_materialization_error_for_each_native_kind() {
    for curve in [
        Curve::line(p(0., 0.), p(1., 2.)),
        Curve::cubic(p(0., 0.), p(0.3, 0.5), p(0.6, 0.8), p(1., 1.)),
        Curve::circular_arc(p(0.5, 0.5), 0.4, 0.2, 0.9).unwrap(),
    ] {
        for (base, fractions) in [
            (range(0., 1.), range(0., 1.)),
            (range(1., 0.), range(1., 0.)),
        ] {
            let source = span(curve.clone(), base, fractions);
            let result = restrict_composed_curve(&source, 1e-8, 32).unwrap();
            assert_eq!(result.geometry, curve);
            assert_eq!(result.position_error_m, 0.);
            assert_eq!(result.first_derivative_error_m, 0.);
            assert_eq!(result.second_derivative_error_m, 0.);
        }
    }
}

#[test]
fn dyadic_quadratic_cubic_has_analytical_position_and_derivative_controls() {
    // C(t)=(3t,3t²) is represented exactly by these dyadic controls.
    let source = span(
        Curve::cubic(p(0., 0.), p(1., 0.), p(2., 1.), p(3., 3.)),
        range(0.25, 0.75),
        range(0.25, 0.75),
    );
    let result = restrict_composed_curve(&source, 1e-10, 32).unwrap();
    // t=3/8+u/4. The following restricted controls are exact dyadics.
    let expected = [
        p(1.125, 0.421875),
        p(1.375, 0.609375),
        p(1.625, 0.859375),
        p(1.875, 1.171875),
    ];
    let actual = match result.geometry {
        Curve::Cubic {
            start,
            control1,
            control2,
            end,
        } => [start, control1, control2, end],
        _ => panic!("cubic kind changed"),
    };
    for i in 0..4 {
        assert!(actual[i].distance_to(expected[i]) <= result.position_error_m);
    }
    for i in 0..3 {
        assert!(
            ((actual[i + 1] - actual[i]) - (expected[i + 1] - expected[i])).norm() * 3.
                <= result.first_derivative_error_m
        );
    }
    for i in 0..2 {
        assert!(
            ((actual[i + 2] - actual[i + 1] * 2. + actual[i])
                - (expected[i + 2] - expected[i + 1] * 2. + expected[i]))
                .norm()
                * 6.
                <= result.second_derivative_error_m
        );
    }
}

#[test]
fn arc_direction_and_fraction_chain_rule_are_preserved() {
    let curve = Curve::circular_arc(p(0.2, 0.4), 0.3, 0.125, 2.).unwrap();
    for (base, fractions, expected_start, expected_sweep) in [
        (range(0.25, 0.75), range(0.25, 0.75), 0.875, 0.5),
        (range(0.75, 0.25), range(0.25, 0.75), 1.375, -0.5),
        (range(0.25, 0.75), range(0.75, 0.25), 1.375, -0.5),
    ] {
        let result =
            restrict_composed_curve(&span(curve.clone(), base, fractions), 1e-10, 24).unwrap();
        let (start, sweep) = match result.geometry {
            Curve::CircularArc {
                start_angle,
                sweep_angle,
                ..
            } => (start_angle, sweep_angle),
            _ => panic!("arc kind changed"),
        };
        assert!((start - expected_start).abs() * 0.3 <= result.position_error_m);
        assert!((sweep - expected_sweep).abs() * 0.3 <= result.first_derivative_error_m);
        assert!((result.source_length.value - 0.15).abs() <= result.source_length.error_bound);
    }
}

#[test]
fn full_circle_reversal_keeps_a_valid_native_sweep_and_its_certificate() {
    let tau = std::f64::consts::TAU;
    for (base, fractions) in [
        (range(1., 0.), range(0., 1.)),
        (range(0., 1.), range(1., 0.)),
    ] {
        let source = span(
            Curve::circular_arc(p(0., 0.), 1., 0., tau).unwrap(),
            base,
            fractions,
        );
        let result = restrict_composed_curve(&source, 1e-5, 32).unwrap();
        let Curve::CircularArc {
            start_angle,
            sweep_angle,
            ..
        } = result.geometry
        else {
            panic!("native arc lost")
        };
        assert_eq!(sweep_angle, -tau);
        assert!((start_angle - tau).abs() <= result.position_error_m);
        assert!(result.first_derivative_error_m <= 1e-5);
        assert!(result.second_derivative_error_m <= 1e-5);
    }
}

#[test]
fn large_original_control_cancellation_cannot_receive_a_small_trim_only_bound() {
    let big = 2_f64.powi(38);
    let source = span(
        Curve::cubic(
            p(3. * big + 1., 0.),
            p(-big + 1., 1.),
            p(-big + 1., 2.),
            p(3. * big + 1., 3.),
        ),
        range(0.49, 0.51),
        range(0.49999, 0.50001),
    );
    assert!(matches!(
        restrict_composed_curve(&source, 1e-8, 32),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn normal_garment_partial_cubic_restriction_fits_the_original_profile_budget() {
    let source = span(
        Curve::cubic(p(0.1, 0.1), p(0.2, 0.4), p(0.35, 0.5), p(0.4, 0.6)),
        range(0.1, 0.9),
        range(0.2, 0.8),
    );
    let result = restrict_composed_curve(&source, 1e-10, 24).unwrap();
    for error in [
        result.position_error_m,
        result.first_derivative_error_m,
        result.second_derivative_error_m,
        result.source_length.error_bound,
    ] {
        assert!(error.is_finite() && error <= 1e-10);
    }
    assert!(result.source_length.value > 0.2);
}

#[test]
fn invalid_nonfinite_and_unattainable_budgets_reject_explicitly() {
    let source = span(
        Curve::line(p(0., 0.), p(1., 0.)),
        range(0.2, 0.8),
        range(0.3, 0.7),
    );
    for error in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(restrict_composed_curve(&source, error, 24).is_err());
    }
    assert!(matches!(
        restrict_composed_curve(&source, 1e-30, 24),
        Err(GeometryError::NumericalLimit { .. })
    ));
    let mut invalid = source.clone();
    invalid.base.start = f64::NAN;
    assert!(matches!(
        restrict_composed_curve(&invalid, 1e-8, 24),
        Err(GeometryError::NonFinite { .. })
    ));
    invalid = source;
    invalid.fractions.end = invalid.fractions.start;
    assert!(matches!(
        restrict_composed_curve(&invalid, 1e-8, 24),
        Err(GeometryError::DegenerateCurve)
    ));
}
