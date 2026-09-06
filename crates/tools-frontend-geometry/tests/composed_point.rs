use tools_frontend_geometry::curve_ops::{
    ComposedPointEstimate, LengthSearch, ParameterInterval, composed_point_at_length,
};
use tools_frontend_geometry::{Curve, GeometryError, Point2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn i(start: f64, end: f64) -> ParameterInterval {
    ParameterInterval { start, end }
}
fn search(error_m: f64) -> LengthSearch {
    LengthSearch {
        error_m,
        max_depth: 32,
        max_iterations: 128,
    }
}
fn finite(e: ComposedPointEstimate, error: f64) {
    assert!(e.parameter.is_finite() && (0.0..=1.0).contains(&e.parameter));
    assert!(e.point.x.is_finite() && e.point.y.is_finite());
    for bound in [e.arclength_error_m, e.position_error_m] {
        assert!(bound.is_finite() && bound >= 0. && bound <= error, "{e:?}");
    }
}

// Independent exact integer dyadic oracle for these [0,1] inputs. Every tested
// float is a multiple of 2^-56; nested affine products fit signed 128 bits.
const GRID: i128 = 1_i128 << 56;
fn grid(x: f64) -> i128 {
    (x * GRID as f64) as i128
}
fn exact_start(base: ParameterInterval, fraction: f64) -> i128 {
    grid(base.start) * GRID + (grid(base.end) - grid(base.start)) * grid(fraction)
}
fn oracle_distance(a: i128, b: i128) -> f64 {
    ((a - b).unsigned_abs() as f64) / (GRID as f64) / (GRID as f64)
}

#[test]
fn tiny_reversed_line_endpoints_keep_exact_declared_locations_even_when_native_endpoints_collapse()
{
    let curve = Curve::line(p(1., 0.), p(0., 0.));
    let a = 0.1_f64;
    for steps in [1, 5] {
        let b = f64::from_bits(a.to_bits() + steps);
        for fractions in [i(a, b), i(b, a)] {
            let e =
                composed_point_at_length(&curve, i(1., 0.), fractions, 0., search(1e-10)).unwrap();
            finite(e, 1e-10);
            // 1-parameter and its subtraction from .1 are exact by Sterbenz here.
            let native_residual = ((1. - e.parameter) - fractions.start).abs();
            assert!(
                native_residual <= e.arclength_error_m,
                "{e:?} excludes native residual {native_residual:e}"
            );
            assert!((e.point.x - fractions.start).abs() <= e.position_error_m);
            assert!(e.arclength_error_m > 0.);
        }
    }
}

#[test]
fn native_parameter_quantization_is_a_failure_even_if_a_point_could_be_more_accurate() {
    let a = 0.1_f64;
    let b = f64::from_bits(a.to_bits() + 5);
    let curve = Curve::line(p(1., 0.), p(0., 0.));
    assert!(matches!(
        composed_point_at_length(&curve, i(1., 0.), i(a, b), 0., search(1e-20)),
        Err(GeometryError::NumericalLimit { .. })
    ));
    let scale = 2_f64.powi(40);
    let curve = Curve::line(p(scale, 0.), p(0., 0.));
    assert!(matches!(
        composed_point_at_length(
            &curve,
            i(1., 1. - 2_f64.powi(-40)),
            i(0.1, 0.8),
            0.,
            search(1e-10)
        ),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn endpoints_and_interior_match_independent_exact_nested_dyadic_oracles() {
    let curve = Curve::line(p(0., 0.), p(1., 0.));
    for base in [i(0.2, 0.8), i(0.8, 0.2)] {
        for fractions in [i(0.3, 0.7), i(0.7, 0.3)] {
            for distance in [0., 0.125] {
                let e = composed_point_at_length(&curve, base, fractions, distance, search(1e-10))
                    .unwrap();
                finite(e, 1e-10);
                let sign = if (base.end > base.start) == (fractions.end > fractions.start) {
                    1
                } else {
                    -1
                };
                let target = exact_start(base, fractions.start) + sign * grid(distance) * GRID;
                let parameter_error = oracle_distance(grid(e.parameter) * GRID, target);
                let point_error = oracle_distance(grid(e.point.x) * GRID, target);
                assert!(
                    parameter_error <= e.arclength_error_m,
                    "{e:?}, native oracle {parameter_error:e}"
                );
                assert!(
                    point_error <= e.position_error_m,
                    "{e:?}, point oracle {point_error:e}"
                );
            }
        }
    }
}

#[test]
fn nonuniform_cubic_inverts_original_arclength_in_both_directions() {
    // C(t)=(t^3,0); requested x=1/8 and exact target native parameter=1/2.
    let curve = Curve::cubic(p(0., 0.), p(0., 0.), p(0., 0.), p(1., 0.));
    for base in [i(0.125, 0.875), i(0.875, 0.125)] {
        for fractions in [i(0.25, 0.75), i(0.75, 0.25)] {
            let start = if (base.end > base.start) == (fractions.end > fractions.start) {
                0.3125_f64
            } else {
                0.6875_f64
            };
            let distance = (start.powi(3) - 0.125).abs();
            let e =
                composed_point_at_length(&curve, base, fractions, distance, search(1e-9)).unwrap();
            finite(e, 1e-9);
            assert!((e.parameter.powi(3) - 0.125).abs() <= e.arclength_error_m);
            assert!((e.point.x - 0.125).abs() <= e.position_error_m);
        }
    }
}

#[test]
fn arc_position_includes_transcendental_and_world_coordinate_rounding() {
    let curve = Curve::circular_arc(p(0., 0.), 2., 0., 1.).unwrap();
    let e =
        composed_point_at_length(&curve, i(0., 1.), i(0.125, 0.875), 0.75, search(1e-9)).unwrap();
    finite(e, 1e-9);
    assert!((2. * e.parameter - 1.).abs() <= e.arclength_error_m);
    assert!(
        e.point
            .distance_to(p(1.7551651237807455, 0.958851077208406))
            <= e.position_error_m
    );
    let translated = Curve::circular_arc(p(2_f64.powi(40), 0.), 2., 0., 1.).unwrap();
    assert!(matches!(
        composed_point_at_length(&translated, i(0., 1.), i(0.125, 0.875), 0.75, search(1e-9)),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn translated_line_point_certificate_covers_coordinate_rounding_separately_from_native_parameter() {
    let curve = Curve::line(p(10000., 0.), p(10001., 0.));
    let base = i(0.2, 0.8);
    let fractions = i(0.3, 0.3001);
    let e = composed_point_at_length(&curve, base, fractions, 0., search(1e-10)).unwrap();
    finite(e, 1e-10);
    let native = exact_start(base, fractions.start);
    let world = 10000 * GRID * GRID + native;
    let native_error = oracle_distance(grid(e.parameter) * GRID, native);
    let world_error = oracle_distance(grid(e.point.x) * GRID, world);
    assert!(native_error <= e.arclength_error_m);
    assert!(world_error <= e.position_error_m);
    assert!(world_error > native_error * 100.);
    assert!(e.position_error_m > e.arclength_error_m);
}

#[test]
fn curved_cubic_interior_resolves_with_one_aggregate_refinement_budget() {
    // Exact stored dyadic controls give C(t)=(.75t,.75t²). The reference
    // antiderivative has a predeclared 2e-15 allowance for scalar libm rounding.
    let curve = Curve::cubic(p(0., 0.), p(0.25, 0.), p(0.5, 0.25), p(0.75, 0.75));
    let anti = |t: f64| 0.375 * (t * (1. + 4. * t * t).sqrt() + 0.5 * (2. * t).asinh());
    let distance = anti(0.5) - anti(0.3125);
    let e = composed_point_at_length(
        &curve,
        i(0.125, 0.875),
        i(0.25, 0.75),
        distance,
        search(1e-8),
    )
    .unwrap();
    finite(e, 1e-8);
    assert!((anti(e.parameter) - anti(0.5)).abs() <= e.arclength_error_m + 2e-15);
    assert!(e.point.distance_to(p(0.375, 0.1875)) <= e.position_error_m + 2e-15);
}

#[test]
fn exact_native_endpoints_do_not_need_a_coordinate_or_coefficient_cap() {
    let curve = Curve::line(p(f64::MAX, 0.), p(-f64::MAX, 0.));
    for fractions in [i(0., 1.), i(1., 0.)] {
        let e = composed_point_at_length(&curve, i(0., 1.), fractions, 0., search(1e-30)).unwrap();
        finite(e, 1e-30);
        assert_eq!(e.parameter, fractions.start);
        assert_eq!(
            e.point.x,
            if fractions.start == 0. {
                f64::MAX
            } else {
                -f64::MAX
            }
        );
        assert_eq!(e.arclength_error_m, 0.);
        assert_eq!(e.position_error_m, 0.);
    }
}

#[test]
fn invalid_domains_and_exhausted_iteration_depth_budgets_are_explicit() {
    let curve = Curve::cubic(p(0., 0.), p(0., 1.), p(1., 1.), p(1., 0.));
    for (base, fractions, distance, limits) in [
        (i(0., 1.), i(0., 1.), -1., search(1e-9)),
        (i(0., 1.), i(0., 1.), f64::NAN, search(1e-9)),
        (i(0., 1.), i(0., 1.), 3., search(1e-9)),
        (i(0., 1.), i(0.2, 0.2), 0., search(1e-9)),
        (i(-1., 1.), i(0., 1.), 0., search(1e-9)),
        (
            i(0., 1.),
            i(0., 1.),
            0.4,
            LengthSearch {
                max_iterations: 0,
                ..search(1e-9)
            },
        ),
        (
            i(0., 1.),
            i(0., 1.),
            0.4,
            LengthSearch {
                max_depth: 0,
                ..search(1e-9)
            },
        ),
    ] {
        assert!(composed_point_at_length(&curve, base, fractions, distance, limits).is_err());
    }
    let flat = Curve::line(p(1., 1.), p(1., 1.));
    assert!(matches!(
        composed_point_at_length(&flat, i(0., 1.), i(0., 1.), 0., search(1e-9)),
        Err(GeometryError::DegenerateCurve)
    ));
}
