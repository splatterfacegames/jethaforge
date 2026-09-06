use tools_frontend_geometry::curve_ops::{ParameterInterval, composed_overlap_length};
use tools_frontend_geometry::{Curve, GeometryError, LengthEstimate, Point2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn i(start: f64, end: f64) -> ParameterInterval {
    ParameterInterval { start, end }
}
fn reverse(interval: ParameterInterval) -> ParameterInterval {
    i(interval.end, interval.start)
}
fn line() -> Curve {
    Curve::line(p(0., 0.), p(1., 0.))
}
fn check(e: LengthEstimate, exact: f64, budget: f64) {
    assert!(e.value.is_finite() && e.value >= 0., "{e:?}");
    assert!(
        e.error_bound.is_finite() && e.error_bound >= 0. && e.error_bound <= budget,
        "{e:?}"
    );
    assert!(
        (e.value - exact).abs() <= e.error_bound,
        "{e:?} excludes {exact:.20e}"
    );
}

// Independent signed i128 oracle. These test inputs are multiples of 2^-56;
// their exact nested affine endpoint numerators fit on a 2^-112 grid.
const GRID: i128 = 1_i128 << 56;
fn endpoint(base: ParameterInterval, f: f64) -> i128 {
    let grid = |x: f64| (x * GRID as f64) as i128;
    grid(base.start) * GRID + (grid(base.end) - grid(base.start)) * grid(f)
}
fn overlap(
    a: ParameterInterval,
    fa: ParameterInterval,
    b: ParameterInterval,
    fb: ParameterInterval,
) -> f64 {
    let a0 = endpoint(a, fa.start);
    let a1 = endpoint(a, fa.end);
    let b0 = endpoint(b, fb.start);
    let b1 = endpoint(b, fb.end);
    let low = a0.min(a1).max(b0.min(b1));
    let high = a0.max(a1).min(b0.max(b1));
    (high - low).max(0) as f64 / GRID as f64 / GRID as f64
}

#[test]
fn tiny_same_base_overlap_survives_equal_rounded_native_boundaries() {
    let base = i(0.2, 0.8);
    let a = i(0., 0.10000000000000002);
    let b = i(0.1, 0.3);
    assert_eq!(
        base.start + (base.end - base.start) * a.end,
        base.start + (base.end - base.start) * b.start
    );
    let exact = overlap(base, a, base, b);
    assert!(exact > 1e-18);
    let e = composed_overlap_length(&line(), base, a, base, b, 1e-19, 32).unwrap();
    check(e, exact, 1e-19);
    assert!(e.value - e.error_bound > 1e-18);
}

#[test]
fn distinct_bases_preserve_exact_gap_touch_and_tiny_overlap_under_direction_changes() {
    let a = i(0.2, 0.8);
    let b = i(0.1, 0.9);
    let fb = i(0.2, 0.3);
    for end in [0.09999999999999999, 0.1, 0.10000000000000002] {
        let fa = i(0., end);
        let exact = overlap(a, fa, b, fb);
        for fa in [fa, reverse(fa)] {
            for fb in [fb, reverse(fb)] {
                for (a, fa, b, fb) in [(a, fa, b, fb), (b, fb, a, fa)] {
                    let e = composed_overlap_length(&line(), a, fa, b, fb, 1e-19, 32).unwrap();
                    check(e, exact, 1e-19);
                    if end <= 0.1 {
                        assert_eq!((e.value, e.error_bound), (0., 0.));
                    } else {
                        assert!(e.value - e.error_bound > 1e-18);
                    }
                }
            }
        }
    }
}

#[test]
fn ordinary_distinct_bases_and_base_reversals_have_exact_dyadic_overlap() {
    let a = i(0.125, 0.875);
    let fa = i(0.25, 0.75);
    let b = i(0., 1.);
    let fb = i(0.5, 0.875);
    for (a, fa) in [(a, fa), (reverse(a), i(0.75, 0.25))] {
        for (b, fb) in [(b, fb), (reverse(b), i(0.5, 0.125))] {
            check(
                composed_overlap_length(&line(), a, fa, b, fb, 1e-12, 32).unwrap(),
                0.1875,
                1e-12,
            );
        }
    }
}

#[test]
fn original_line_arc_and_cubic_have_independent_analytic_length_oracles() {
    let a = i(0.125, 0.875);
    let fa = i(0.25, 0.75);
    let b = i(0., 1.);
    let fb = i(0.5, 0.875);
    let curves = [
        (Curve::line(p(1., 2.), p(4., 6.)), 5. * 0.1875),
        (
            Curve::circular_arc(p(1e4, -1e4), 2., 0.25, -1.25).unwrap(),
            2.5 * 0.1875,
        ),
        // Exact cubic x=t^3, independent integral [t^3]_.5^.6875.
        (
            Curve::cubic(p(0., 0.), p(0., 0.), p(0., 0.), p(1., 0.)),
            0.6875_f64.powi(3) - 0.5_f64.powi(3),
        ),
    ];
    for (curve, exact) in curves {
        check(
            composed_overlap_length(&curve, a, fa, b, fb, 1e-12, 32).unwrap(),
            exact,
            1e-12,
        );
    }
}

#[test]
fn nonempty_subnormal_parameter_product_cannot_be_reported_as_exact_zero() {
    let tiny = f64::from_bits(1);
    let full = i(0., 1.);
    let result = composed_overlap_length(&line(), i(0., tiny), i(0., tiny), full, full, tiny, 32);
    match result {
        Ok(e) => {
            assert!(e.value.is_finite() && e.error_bound.is_finite());
            assert!(e.value > 0. || e.error_bound > 0.);
            assert!(e.error_bound <= tiny);
        }
        Err(GeometryError::NumericalLimit { .. }) => {}
        other => panic!("nonempty 2^-2148 interval lost: {other:?}"),
    }
}

#[test]
fn invalid_inputs_and_unattainable_precision_are_errors() {
    let full = i(0., 1.);
    for bad in [i(f64::NAN, 1.), i(-0.1, 1.), i(0., 1.1), i(0.5, 0.5)] {
        assert!(composed_overlap_length(&line(), bad, full, full, full, 1e-10, 32).is_err());
        assert!(composed_overlap_length(&line(), full, full, full, bad, 1e-10, 32).is_err());
    }
    for error in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(composed_overlap_length(&line(), full, full, full, full, error, 32).is_err());
    }
    assert!(matches!(
        composed_overlap_length(&line(), full, full, full, full, 1e-30, 32),
        Err(GeometryError::NumericalLimit { .. })
    ));
    let curved = Curve::cubic(p(0., 0.), p(0., 1.), p(1., 1.), p(1., 0.));
    assert!(matches!(
        composed_overlap_length(&curved, full, full, full, full, 1e-12, 0),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn curved_cubic_uses_arclength_over_exact_intersection() {
    // C(t)=(.75t,.75t^2), exactly represented by dyadic control points.
    // Its speed integrates analytically, independently of Bernstein subdivision.
    let curve = Curve::cubic(p(0., 0.), p(0.25, 0.), p(0.5, 0.25), p(0.75, 0.75));
    let antiderivative = |t: f64| 0.375 * (t * (1. + 4. * t * t).sqrt() + 0.5 * (2. * t).asinh());
    let exact = antiderivative(0.6875) - antiderivative(0.5);
    check(
        composed_overlap_length(
            &curve,
            i(0.125, 0.875),
            i(0.25, 0.75),
            i(0., 1.),
            i(0.5, 0.875),
            1e-10,
            32,
        )
        .unwrap(),
        exact,
        1e-10,
    );
}

#[test]
fn cubic_tiny_overlap_and_backtracking_preserve_original_curve_length() {
    let cubic = Curve::cubic(p(0., 0.), p(0., 0.), p(0., 0.), p(1., 0.));
    // Independent 220-digit Decimal.from_float oracle: u=.2+(.8-.2)*.1,
    // v=.2+(.8-.2)*.10000000000000002; integrate t^3 as v^3-u^3.
    // Decimal operands denote exact input floats, never their printed decimals.
    let exact = 1.688_649_220_454_863_4e-18;
    let base = i(0.2, 0.8);
    let e = composed_overlap_length(
        &cubic,
        base,
        i(0., 0.10000000000000002),
        i(0.1, 0.9),
        i(0.2, 0.3),
        1e-20,
        32,
    )
    .unwrap();
    check(e, exact, 1e-20);
    assert!(e.value - e.error_bound > 1e-18);

    // C(t)=3t(1-t), from .25 to .75: each endpoint is .5625,
    // the interior maximum is .75, and traversed length is .375, not zero.
    let backtracking = Curve::cubic(p(0., 0.), p(1., 0.), p(1., 0.), p(0., 0.));
    check(
        composed_overlap_length(
            &backtracking,
            i(0., 1.),
            i(0.25, 0.75),
            i(1., 0.),
            i(1., 0.),
            1e-12,
            32,
        )
        .unwrap(),
        0.375,
        1e-12,
    );
}

#[test]
fn exact_endpoint_comparison_handles_every_binary64_exponent_without_a_coordinate_cap() {
    let full = i(0., 1.);
    // Direct source parameter intervals with exact powers of two have known
    // length. Exercise normal/subnormal conversion and exponent boundaries.
    for exponent in 1_u64..=1023 {
        let end = f64::from_bits(exponent << 52);
        let e = composed_overlap_length(&line(), i(0., end), full, full, full, 1e-12, 32).unwrap();
        check(e, end, 1e-12);
    }
    let tiny = f64::from_bits(1);
    for end in [tiny, f64::from_bits((1_u64 << 52) - 1)] {
        check(
            composed_overlap_length(&line(), i(-0., end), full, full, full, 1e-12, 32).unwrap(),
            end,
            1e-12,
        );
    }
    let huge = Curve::line(p(-1e100, 0.), p(1e100, 0.));
    check(
        composed_overlap_length(&huge, full, i(0., 0.5), full, i(0.25, 0.75), 1e87, 32).unwrap(),
        5e99,
        1e87,
    );
}

#[test]
fn near_one_intervals_keep_low_product_bits_and_empty_results_validate_inputs_first() {
    let full = i(0., 1.);
    let near_one = f64::from_bits(1_f64.to_bits() - 1);
    let base = i(near_one, 1.);
    let fractions = i(near_one, 1.);
    // Width is exactly (2^-53)^2 despite both nested endpoints rounding to 1.
    check(
        composed_overlap_length(&line(), base, fractions, full, full, 1e-40, 32).unwrap(),
        2_f64.powi(-106),
        1e-40,
    );
    // Subtracting a subnormal fraction from one crosses every parameter limb.
    // These two exact endpoints lie strictly below one, even though both round
    // to one. They overlap the full interval and have positive exact width.
    let tiny = f64::from_bits(1);
    let e = composed_overlap_length(
        &line(),
        i(1., near_one),
        i(tiny, tiny * 2.),
        full,
        full,
        1e-12,
        32,
    )
    .unwrap();
    assert!(e.value > 0. || e.error_bound > 0.);
    let constant = Curve::line(p(1., 1.), p(1., 1.));
    assert!(matches!(
        composed_overlap_length(&constant, full, full, full, full, 1e-10, 32),
        Err(GeometryError::DegenerateCurve)
    ));
    let invalid = Curve::Line {
        start: Point2 { x: f64::NAN, y: 0. },
        end: p(1., 0.),
    };
    assert!(matches!(
        composed_overlap_length(&invalid, full, i(0., 0.25), full, i(0.75, 1.), 1e-10, 32),
        Err(GeometryError::NonFinite { .. })
    ));
}
