use tools_frontend_geometry::curve_ops::{
    ParameterInterval, composed_interval_length, interval_length,
};
use tools_frontend_geometry::{Curve, GeometryError, LengthEstimate, Point2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn i(start: f64, end: f64) -> ParameterInterval {
    ParameterInterval { start, end }
}
fn encloses(e: LengthEstimate, expected: f64) {
    assert!(e.value.is_finite() && e.error_bound.is_finite() && e.error_bound >= 0.);
    assert!(
        (e.value - expected).abs() <= e.error_bound,
        "{e:?} excludes {expected:e}"
    );
}

#[test]
fn reversed_tiny_line_fraction_is_not_replaced_by_rounded_endpoint_distance() {
    let curve = Curve::line(p(0., 0.), p(0.3, 0.));
    let start = 0.1_f64;
    for steps in [1, 5, 9] {
        let end = f64::from_bits(start.to_bits() + steps);
        let estimate =
            composed_interval_length(&curve, i(1., 0.), i(start, end), 1e-25, 24).unwrap();
        encloses(estimate, (end - start) * 0.3);
        let rounded = ((1. - start) - (1. - end)) * 0.3;
        assert!((estimate.value - rounded).abs() > estimate.error_bound);
    }
}

#[test]
fn source_and_fraction_reversal_preserve_exact_nested_line_and_arc_lengths() {
    let curves = [
        Curve::line(p(2., 4.), p(5., 8.)),
        Curve::circular_arc(p(3., 4.), 2., 0.1, 1.25).unwrap(),
    ];
    for (curve, speed) in curves.into_iter().zip([5., 2.5]) {
        for base in [i(0.125, 0.875), i(0.875, 0.125)] {
            for fractions in [i(0.25, 0.75), i(0.75, 0.25)] {
                encloses(
                    composed_interval_length(&curve, base, fractions, 1e-12, 24).unwrap(),
                    speed * 0.75 * 0.5,
                );
            }
        }
    }
}

#[test]
fn tiny_cubic_fraction_uses_original_derivative_before_world_point_cancellation() {
    let curve = Curve::cubic(p(0., 0.), p(1., 0.), p(2., 0.), p(3., 0.));
    let start = 0.1_f64;
    let end = f64::from_bits(start.to_bits() + 5);
    for base in [i(0., 1.), i(1., 0.), i(0.875, 0.125)] {
        let estimate = composed_interval_length(&curve, base, i(start, end), 1e-25, 24).unwrap();
        encloses(estimate, (end - start) * (base.end - base.start).abs() * 3.);
    }
}

#[test]
fn nonlinear_cubic_matches_an_independent_exact_polynomial_integral() {
    // x(t)=t^3, y(t)=0: speed integral is v^3-u^3 on [0,1].
    let curve = Curve::cubic(p(0., 0.), p(0., 0.), p(0., 0.), p(1., 0.));
    let u = 0.3125_f64;
    let v = 0.6875_f64;
    for base in [i(0.125, 0.875), i(0.875, 0.125)] {
        for fractions in [i(0.25, 0.75), i(0.75, 0.25)] {
            encloses(
                composed_interval_length(&curve, base, fractions, 1e-12, 24).unwrap(),
                v * v * v - u * u * u,
            );
        }
    }
}

#[test]
fn curved_cubic_matches_closed_speed_integral_with_partial_reversed_use() {
    let curve = Curve::cubic(p(0.3, 0.5), p(0.2, 0.65), p(0.1, 0.65), p(0., 0.5));
    let a = 0.3_f64;
    let b = 0.45_f64;
    let antiderivative =
        |z: f64| 0.5 * (z * (a * a + b * b * z * z).sqrt() + a * a / b * (b * z / a).asinh());
    let expected = antiderivative(0.375);
    for base in [i(0.125, 0.875), i(0.875, 0.125)] {
        encloses(
            composed_interval_length(&curve, base, i(0.25, 0.75), 1e-10, 24).unwrap(),
            expected,
        );
    }
}

#[test]
fn exact_full_fraction_endpoints_retain_existing_original_interval_certificates() {
    let curves = [
        Curve::line(p(0., 0.), p(3., 4.)),
        Curve::cubic(p(0., 0.), p(0.2, 0.5), p(0.6, 0.4), p(1., 0.)),
        Curve::circular_arc(p(0., 0.), 2., 0., 1.).unwrap(),
    ];
    for curve in curves {
        let base = i(0.8, 0.2);
        let a = composed_interval_length(&curve, base, i(0., 1.), 1e-9, 24).unwrap();
        let b = interval_length(&curve, base, 1e-9, 24).unwrap();
        assert_eq!(a, b);
    }
}

#[test]
fn invalid_inputs_and_unattainable_precision_are_structured_failures() {
    let line = Curve::line(p(0., 0.), p(0.3, 0.));
    for (base, fractions, error) in [
        (i(-0.1, 1.), i(0., 1.), 1e-9),
        (i(0., 1.), i(0.2, 0.2), 1e-9),
        (i(0., 1.), i(0., 1.), 0.),
        (i(0., f64::NAN), i(0., 1.), 1e-9),
    ] {
        assert!(composed_interval_length(&line, base, fractions, error, 24).is_err());
    }
    assert!(matches!(
        composed_interval_length(&line, i(0.1, 0.9), i(0.2, 0.7), 1e-40, 24),
        Err(GeometryError::NumericalLimit { .. })
    ));
    let cubic = Curve::cubic(p(0., 0.), p(0., 1.), p(1., 1.), p(1., 0.));
    assert!(matches!(
        composed_interval_length(&cubic, i(0.1, 0.9), i(0.2, 0.7), 1e-12, 0),
        Err(GeometryError::NumericalLimit { .. })
    ));
}
