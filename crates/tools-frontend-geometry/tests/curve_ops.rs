use std::f64::consts::{FRAC_PI_2, PI, TAU};
use tools_frontend_geometry::curve_ops::*;
use tools_frontend_geometry::{Curve, GeometryError, Point2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn interval(start: f64, end: f64) -> ParameterInterval {
    ParameterInterval { start, end }
}
fn search(error_m: f64) -> LengthSearch {
    LengthSearch {
        error_m,
        max_depth: 40,
        max_iterations: 4096,
    }
}
fn close(a: f64, b: f64, error: f64) {
    assert!((a - b).abs() <= error, "{a} versus {b}, allowed {error}");
}

#[test]
fn line_and_arc_slicing_preserves_kind_and_directed_parameters() {
    let curves = [
        Curve::line(p(0., 0.), p(3., 4.)),
        Curve::circular_arc(p(1., 2.), 2., 0., FRAC_PI_2).unwrap(),
    ];
    for curve in curves {
        for range in [interval(0.2, 0.8), interval(0.8, 0.2)] {
            let trimmed = trim(&curve, range).unwrap();
            assert_eq!(
                std::mem::discriminant(&curve),
                std::mem::discriminant(&trimmed)
            );
            for n in 0..=20 {
                let u = n as f64 / 20.;
                assert!(
                    trimmed.evaluate(u).unwrap().distance_to(
                        curve
                            .evaluate(range.start + (range.end - range.start) * u)
                            .unwrap()
                    ) < 2e-14
                );
            }
        }
        let reverse = reversed(&curve).unwrap();
        assert!(
            reverse
                .evaluate(0.37)
                .unwrap()
                .distance_to(curve.evaluate(0.63).unwrap())
                < 1e-14
        );
    }
    close(
        interval_length(
            &Curve::line(p(0., 0.), p(3., 4.)),
            interval(0.8, 0.2),
            1e-10,
            0,
        )
        .unwrap()
        .value,
        3.,
        1e-13,
    );
    close(
        interval_length(
            &Curve::circular_arc(p(0., 0.), 2., 0., FRAC_PI_2).unwrap(),
            interval(0.25, 0.75),
            1e-10,
            0,
        )
        .unwrap()
        .value,
        FRAC_PI_2,
        1e-13,
    );
}

#[test]
fn cubic_split_maps_both_successors_and_bounds_length_sum() {
    let curve = Curve::cubic(p(0., 0.), p(0.01, 0.2), p(0.3, 0.2), p(0.4, 0.));
    let (a, b) = split(&curve, 0.3).unwrap();
    for n in 0..=100 {
        let u = n as f64 / 100.;
        assert!(
            a.evaluate(u)
                .unwrap()
                .distance_to(curve.evaluate(u * 0.3).unwrap())
                < 1e-12
        );
        assert!(
            b.evaluate(u)
                .unwrap()
                .distance_to(curve.evaluate(0.3 + u * 0.7).unwrap())
                < 1e-12
        );
    }
    let total = interval_length(&curve, interval(0., 1.), 1e-7, 24).unwrap();
    let left = interval_length(&curve, interval(0., 0.3), 1e-7, 24).unwrap();
    let right = interval_length(&curve, interval(0.3, 1.), 1e-7, 24).unwrap();
    close(
        total.value,
        left.value + right.value,
        total.error_bound + left.error_bound + right.error_bound,
    );
}

#[test]
fn independent_polynomial_length_oracle_and_stationary_speed_inversion() {
    // C(t)=(t,t²): integral sqrt(1+4t²) dt = sqrt(5)/2 + asinh(2)/4.
    let parabola = Curve::cubic(p(0., 0.), p(1. / 3., 0.), p(2. / 3., 1. / 3.), p(1., 1.));
    let length = interval_length(&parabola, interval(0., 1.), 1e-7, 24).unwrap();
    close(
        length.value,
        5_f64.sqrt() / 2. + 2_f64.asinh() / 4.,
        length.error_bound,
    );
    assert!(length.error_bound <= 1e-7);
    // C(t)=(t³,0) has zero derivative at the start, but invertible length.
    let stationary = Curve::cubic(p(0., 0.), p(0., 0.), p(0., 0.), p(1., 0.));
    let result = parameter_at_length(&stationary, interval(0., 1.), 0.125, search(1e-10)).unwrap();
    close(result.value, 0.5, 1e-9);
    assert!((result.value.powi(3) - 0.125).abs() <= result.arclength_error_m + 1e-15);
    let backwards =
        parameter_at_length(&stationary, interval(1., 0.), 0.875, search(1e-10)).unwrap();
    close(backwards.value, 0.5, 1e-9);
}

#[test]
fn cubic_length_global_budget_reaches_garment_intake_precision() {
    let curve = Curve::cubic(p(0.25, 0.5), p(0.24, 0.55), p(0.16, 0.55), p(0.15, 0.5));
    let requested = 1.5625e-10;
    // Independently integrated at 90 decimal digits using the exact input f64
    // values. Decimal-to-f64 rounding of the oracle is covered separately.
    let expected = 0.135_854_508_875_500_15;
    for range in [interval(0., 1.), interval(1., 0.)] {
        let measured = interval_length(&curve, range, requested, 24).unwrap();
        assert!(measured.error_bound <= requested);
        close(measured.value, expected, measured.error_bound + 3e-17);
    }
}

#[test]
fn cubic_length_global_budget_retains_analytic_trim_and_inversion_bounds() {
    // Exact polynomial C(t)=(3t,3t²), so the oracle is independent of subdivision.
    let curve = Curve::cubic(p(0., 0.), p(1., 0.), p(2., 1.), p(3., 3.));
    let primitive = |t: f64| 1.5 * t * (1. + 4. * t * t).sqrt() + 0.75 * (2. * t).asinh();
    for (start, end) in [(0., 1.), (0.125, 0.875), (0.875, 0.125)] {
        let measured = interval_length(&curve, interval(start, end), 1e-10, 24).unwrap();
        close(
            measured.value,
            (primitive(end) - primitive(start)).abs(),
            measured.error_bound + 2e-15,
        );
        assert!(measured.error_bound <= 1e-10);
    }
    for range in [interval(0.125, 0.875), interval(0.875, 0.125)] {
        let distance = (primitive(0.375) - primitive(range.start)).abs();
        let result = parameter_at_length(&curve, range, distance, search(1e-9)).unwrap();
        let actual = (primitive(result.value) - primitive(range.start)).abs();
        close(actual, distance, result.arclength_error_m + 2e-15);
        assert!(result.arclength_error_m <= 1e-9);
    }
}

#[test]
fn cubic_length_global_budget_certifies_backtracking_at_two_stationary_points() {
    // x(t)=3t³-4.5t²+1.5t, y=0 has extrema ±sqrt(3)/12 and coincident
    // endpoints. Its length is total variation, sqrt(3)/3, not endpoint distance.
    let curve = Curve::cubic(p(0., 0.), p(0.5, 0.), p(-0.5, 0.), p(0., 0.));
    let measured = interval_length(&curve, interval(0., 1.), 1e-11, 24).unwrap();
    close(
        measured.value,
        3.0_f64.sqrt() / 3.0,
        measured.error_bound + 2e-16,
    );
    assert!(measured.error_bound <= 1e-11);
    let midpoint = parameter_at_length(
        &curve,
        interval(0., 1.),
        3.0_f64.sqrt() / 6.0,
        search(1e-10),
    )
    .unwrap();
    close(midpoint.value, 0.5, 1e-9);
    assert!(midpoint.arclength_error_m <= 1e-10);
}

#[test]
fn endpoint_certificates_support_mixed_native_curves_and_exact_source_parameters() {
    let line = Curve::line(p(0., 0.), p(0.3, 0.));
    let arc = Curve::circular_arc(p(0.3, 0.05), 0.05, -FRAC_PI_2, PI).unwrap();
    let cubic = Curve::cubic(p(0.3, 0.), p(0.4, 0.), p(0.4, 0.1), p(0.3, 0.1));
    for (a, ta, b, tb) in [
        (&line, 1., &arc, 0.),
        (&arc, 0., &cubic, 0.),
        (&line, 1., &cubic, 0.),
    ] {
        let bound = endpoint_distance_bound(a, ta, b, tb, search(1e-10)).unwrap();
        assert!((0.0..=1e-10).contains(&bound));
    }
    let shifted = Curve::line(p(0.3, 0.01), p(0.4, 0.01));
    let bound = endpoint_distance_bound(&arc, 0., &shifted, 0., search(1e-10)).unwrap();
    assert!((0.01..=0.010_000_000_1).contains(&bound));
    for curve in [&line, &arc, &cubic] {
        assert_eq!(
            endpoint_distance_bound(curve, 0.375, curve, 0.375, search(1e-30)).unwrap(),
            0.
        );
    }
    // A shared rounded evaluation is not proof of shared original geometry.
    let large = Curve::line(p(1e4, 0.), p(1e4 + 1., 0.));
    assert!(
        endpoint_distance_bound(&large, 0.3, &large, 0.300_000_000_000_01, search(1e-16)).is_err()
    );
}

#[test]
fn endpoint_certificates_preserve_distance_bounds_and_explicit_limits() {
    // Exact polynomial C(t)=(3t,3t²), evaluated at exact dyadic parameters.
    let cubic = Curve::cubic(p(0., 0.), p(1., 0.), p(2., 1.), p(3., 3.));
    let line = Curve::line(p(0., 0.), p(1., 0.));
    let bound = endpoint_distance_bound(&cubic, 0.5, &line, 0.5, search(1e-12)).unwrap();
    assert!((1.25..=1.250_000_000_001).contains(&bound));
    for parameter in [-0.1, 1.1, f64::NAN] {
        assert!(endpoint_distance_bound(&cubic, parameter, &line, 0., search(1e-8)).is_err());
    }
    assert!(
        endpoint_distance_bound(
            &cubic,
            0.,
            &line,
            0.,
            LengthSearch {
                max_iterations: 0,
                ..search(1e-8)
            }
        )
        .is_err()
    );
    assert!(endpoint_distance_bound(&cubic, 0.5, &line, 0.5, search(1e-30)).is_err());
    let huge = Curve::circular_arc(p(0., 0.), 1., 1e16, FRAC_PI_2).unwrap();
    assert!(endpoint_distance_bound(&huge, 0.5, &line, 0.5, search(1e-12)).is_err());
}

#[test]
fn inversion_line_circle_endpoints_and_out_of_domain() {
    let line = Curve::line(p(0., 0.), p(3., 4.));
    close(
        parameter_at_length(&line, interval(0.2, 0.8), 1., search(1e-10))
            .unwrap()
            .value,
        0.4,
        1e-11,
    );
    for distance in [0., 5.] {
        close(
            parameter_at_length(&line, interval(0., 1.), distance, search(1e-10))
                .unwrap()
                .value,
            distance / 5.,
            1e-12,
        );
    }
    let arc = Curve::circular_arc(p(0., 0.), 2., 0., FRAC_PI_2).unwrap();
    close(
        parameter_at_length(&arc, interval(0., 1.), PI / 4., search(1e-10))
            .unwrap()
            .value,
        0.25,
        1e-11,
    );
    for distance in [-0.01, 5.01, f64::NAN] {
        assert!(parameter_at_length(&line, interval(0., 1.), distance, search(1e-9)).is_err());
    }
}

#[test]
fn analytical_projection_obeys_global_distance_and_reversal() {
    let line = Curve::line(p(0., 0.), p(3., 4.));
    let result = project(&line, p(1.5, 4.5), search(1e-9)).unwrap();
    close(result.candidates[0].parameter, 0.9, 1e-12);
    close(result.candidates[0].distance_m, 1.5, 1e-12);
    let arc = Curve::circular_arc(p(0., 0.), 2., 0., FRAC_PI_2).unwrap();
    for (curve, expected) in [(arc.clone(), 0.5), (reversed(&arc).unwrap(), 0.5)] {
        let result = project(&curve, p(3., 3.), search(1e-9)).unwrap();
        close(result.candidates[0].parameter, expected, 1e-12);
        close(
            result.candidates[0].distance_m,
            18_f64.sqrt() - 2.,
            result.error_m + 1e-14,
        );
    }
    let endpoints = project(&arc, p(-1., -1.), search(1e-9)).unwrap();
    assert_eq!(endpoints.candidates.len(), 2);
    close(endpoints.candidates[0].parameter, 0., 1e-12);
    close(endpoints.candidates[1].parameter, 1., 1e-12);
}

#[test]
fn cubic_projection_retains_three_separated_equal_minima() {
    // x(t) = (t-.2)(t-.5)(t-.8), y(t)=0; all three roots are global minima.
    let curve = Curve::cubic(p(-0.08, 0.), p(0.14, 0.), p(-0.14, 0.), p(0.08, 0.));
    let result = project(&curve, p(0., 0.), search(1e-8)).unwrap();
    assert_eq!(result.candidates.len(), 3, "{result:?}");
    for (candidate, expected) in result.candidates.iter().zip([0.2, 0.5, 0.8]) {
        close(candidate.parameter, expected, 2e-6);
        assert!(candidate.distance_m <= result.error_m);
    }
    assert!(result.error_m <= 1e-8);
}

#[test]
fn cubic_projection_uses_interior_minimum_with_positive_distance() {
    // C(t)=(2t-1,(2t-1)²); distance to (0,-1) has unique min at t=.5, d=1.
    let curve = Curve::cubic(
        p(-1., 1.),
        p(-1. / 3., -1. / 3.),
        p(1. / 3., -1. / 3.),
        p(1., 1.),
    );
    let result = project(&curve, p(0., -1.), search(1e-8)).unwrap();
    assert_eq!(result.candidates.len(), 1, "{result:?}");
    close(result.candidates[0].parameter, 0.5, 1e-6);
    close(result.candidates[0].distance_m, 1., result.error_m + 1e-14);
}

#[test]
fn invalid_degenerate_unrepresentable_and_exhausted_searches_are_explicit() {
    let line = Curve::line(p(0., 0.), p(1., 0.));
    for t in [0., 1., -0.1, 1.1, f64::NAN] {
        assert!(split(&line, t).is_err());
    }
    for range in [
        interval(0.5, 0.5),
        interval(-0.1, 0.5),
        interval(0., f64::INFINITY),
    ] {
        assert!(trim(&line, range).is_err());
    }
    let constant = Curve::cubic(p(1., 1.), p(1., 1.), p(1., 1.), p(1., 1.));
    assert!(matches!(
        parameter_at_length(&constant, interval(0., 1.), 0., search(1e-8)),
        Err(GeometryError::DegenerateCurve)
    ));
    assert!(matches!(
        project(&constant, p(0., 0.), search(1e-8)),
        Err(GeometryError::DegenerateCurve)
    ));
    let circle = Curve::circular_arc(p(0., 0.), 1., 0., TAU).unwrap();
    assert!(matches!(
        project(&circle, p(0., 0.), search(1e-8)),
        Err(GeometryError::NumericalLimit { .. })
    ));
    let curve = Curve::cubic(
        p(-1., 1.),
        p(-1. / 3., -1. / 3.),
        p(1. / 3., -1. / 3.),
        p(1., 1.),
    );
    let no_depth = LengthSearch {
        max_depth: 0,
        ..search(1e-12)
    };
    assert!(matches!(
        project(&curve, p(0., -1.), no_depth),
        Err(GeometryError::NumericalLimit { .. })
    ));
    assert!(matches!(
        interval_length(&curve, interval(0., 1.), 1e-12, 0),
        Err(GeometryError::NumericalLimit { .. })
    ));
    assert!(matches!(
        parameter_at_length(
            &curve,
            interval(0., 1.),
            0.37,
            LengthSearch {
                max_iterations: 1,
                ..search(1e-12)
            }
        ),
        Err(GeometryError::NumericalLimit { .. })
    ));
    assert!(project(&line, Point2 { x: f64::NAN, y: 0. }, search(1e-8)).is_err());
    assert!(project(&line, p(0., 0.), search(0.)).is_err());
}

#[test]
fn cubic_projection_certifies_flat_stationary_minimum_without_a_newton_seed() {
    // C(t)=((t-.5)^3,0), q=(0,2). The squared-distance derivative
    // has a multiplicity-five root, so a sign-change sample/Newton seed is insufficient.
    let curve = Curve::cubic(p(-0.125, 0.), p(0.125, 0.), p(-0.125, 0.), p(0.125, 0.));
    let result = project(&curve, p(0., 2.), search(1e-7)).unwrap();
    assert_eq!(result.candidates.len(), 1, "{result:?}");
    close(result.candidates[0].distance_m, 2., result.error_m);
    assert!(result.error_m <= 1e-7);
}

#[test]
fn full_circle_retains_both_endpoint_parameters_and_negative_sweep() {
    for sweep in [TAU, -TAU] {
        let curve = Curve::circular_arc(p(0., 0.), 1., 0., sweep).unwrap();
        let result = project(&curve, p(2., 0.), search(1e-9)).unwrap();
        assert_eq!(result.candidates.len(), 2, "{result:?}");
        close(result.candidates[0].parameter, 0., 1e-15);
        close(result.candidates[1].parameter, 1., 1e-15);
        for candidate in result.candidates {
            close(candidate.distance_m, 1., result.error_m);
        }
    }
}

#[test]
fn rounding_limits_and_iteration_limits_are_not_reported_as_certificates() {
    let translated = Curve::cubic(
        p(1e12, 1e12),
        p(1e12 + 1., 1e12),
        p(1e12 + 2., 1e12 + 1.),
        p(1e12 + 3., 1e12),
    );
    assert!(matches!(
        project(&translated, p(1e12 + 1.5, 1e12 + 2.), search(1e-12)),
        Err(GeometryError::NumericalLimit { .. })
    ));
    assert!(matches!(
        interval_length(&translated, interval(0.1, 0.9), 1e-12, 12),
        Err(GeometryError::NumericalLimit { .. })
    ));
    let huge_angle = Curve::circular_arc(p(0., 0.), 1., 1e16, FRAC_PI_2).unwrap();
    assert!(matches!(
        project(&huge_angle, p(2., 0.), search(1e-9)),
        Err(GeometryError::NumericalLimit { .. })
    ));
    let curve = Curve::cubic(
        p(-1., 1.),
        p(-1. / 3., -1. / 3.),
        p(1. / 3., -1. / 3.),
        p(1., 1.),
    );
    assert!(matches!(
        project(
            &curve,
            p(0., -1.),
            LengthSearch {
                max_iterations: 1,
                ..search(1e-9)
            }
        ),
        Err(GeometryError::NumericalLimit { .. })
    ));
    assert!(matches!(
        project(
            &curve,
            p(0., -1.),
            LengthSearch {
                max_iterations: 0,
                ..search(1e-9)
            }
        ),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn asymmetrical_endpoint_projection_has_independent_global_oracle() {
    // C=(t,t²), q=(-1.5,2): derivative of d² is 4t³-6t+3.
    // This is positive on [0,1], so the unique global min is the start,
    // even though interior stationary roots exist outside this interval.
    let curve = Curve::cubic(p(0., 0.), p(1. / 3., 0.), p(2. / 3., 1. / 3.), p(1., 1.));
    let result = project(&curve, p(-1.5, 2.), search(1e-8)).unwrap();
    assert_eq!(result.candidates.len(), 1, "{result:?}");
    close(result.candidates[0].parameter, 0., 1e-10);
    close(result.candidates[0].distance_m, 2.5, result.error_m);
}

#[test]
fn arc_reparameterization_rejects_unresolved_angle_shifts() {
    let curve = Curve::circular_arc(p(0., 0.), 1., 1e16, FRAC_PI_2).unwrap();
    assert!(matches!(
        reversed(&curve),
        Err(GeometryError::NumericalLimit { .. })
    ));
    assert!(matches!(
        split(&curve, 0.3),
        Err(GeometryError::NumericalLimit { .. })
    ));
    assert!(matches!(
        trim(&curve, interval(0.2, 0.8)),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn cubic_projection_iteration_budget_includes_already_certified_visits() {
    let curve = Curve::cubic(p(0., 0.), p(1. / 3., 0.), p(2. / 3., 1. / 3.), p(1., 1.));
    let result = project(
        &curve,
        p(-1.5, 2.),
        LengthSearch {
            max_iterations: 2,
            ..search(1e-8)
        },
    );
    assert!(
        matches!(result, Err(GeometryError::NumericalLimit { .. })),
        "{result:?}"
    );
}

#[test]
fn correspondence_bound_preserves_original_split_and_directed_parameters() {
    let curve = Curve::cubic(p(0., 0.), p(0.01, 0.2), p(0.3, 0.2), p(0.4, 0.));
    assert_eq!(
        parameterized_distance_bound(
            &curve,
            interval(0., 1.),
            &curve,
            interval(0., 1.),
            search(1e-12)
        )
        .unwrap(),
        0.
    );
    let (left, right) = split(&curve, 0.3).unwrap();
    for (part, original) in [(left, interval(0., 0.3)), (right, interval(0.3, 1.))] {
        assert!(
            parameterized_distance_bound(&curve, original, &part, interval(0., 1.), search(1e-12))
                .unwrap()
                < 1e-11
        );
        assert!(
            parameterized_distance_bound(
                &curve,
                interval(original.end, original.start),
                &part,
                interval(1., 0.),
                search(1e-12)
            )
            .unwrap()
                < 1e-11
        );
    }
    let reverse = reversed(&curve).unwrap();
    let distance = parameterized_distance_bound(
        &curve,
        interval(0., 1.),
        &reverse,
        interval(0., 1.),
        search(1e-9),
    )
    .unwrap();
    assert!((0.4..=0.4 + 1e-9).contains(&distance));
}

#[test]
fn correspondence_bound_finds_changed_interior_without_relying_on_endpoints() {
    let a = Curve::cubic(p(0., 0.), p(1. / 3., 0.), p(2. / 3., 0.), p(1., 0.));
    let b = Curve::cubic(p(0., 0.), p(1. / 3., 0.2), p(2. / 3., 0.2), p(1., 0.));
    // Difference is (0, .6*t*(1-t)), whose maximum norm is exactly .15.
    let distance =
        parameterized_distance_bound(&a, interval(0., 1.), &b, interval(0., 1.), search(1e-9))
            .unwrap();
    assert!(
        (0.15 - 1e-15..=0.15 + 1e-9).contains(&distance),
        "{distance}"
    );
    assert!(matches!(
        parameterized_distance_bound(
            &a,
            interval(0., 1.),
            &b,
            interval(0., 1.),
            LengthSearch {
                max_depth: 0,
                ..search(1e-9)
            }
        ),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn correspondence_bound_accounts_for_large_coordinate_materialization_roundoff() {
    let original = Curve::line(p(1e8, 0.), p(1e8 + 1., 0.));
    let successor = split(&original, 0.3).unwrap().0;
    let distance = parameterized_distance_bound(
        &original,
        interval(0., 0.3),
        &successor,
        interval(0., 1.),
        search(1e-5),
    )
    .unwrap();
    let endpoint_difference = (0.3 - (successor.evaluate(1.).unwrap().x - 1e8)).abs();
    assert!(
        distance >= endpoint_difference && distance <= 1e-5,
        "{distance} versus {endpoint_difference}"
    );
    assert!(matches!(
        parameterized_distance_bound(
            &original,
            interval(0., 0.3),
            &successor,
            interval(0., 1.),
            LengthSearch {
                max_depth: 8,
                ..search(1e-12)
            }
        ),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn correspondence_bound_certifies_arc_split_and_detects_phase_shift() {
    let original = Curve::circular_arc(p(0., 0.), 1., 0.2, 1.3).unwrap();
    let left = split(&original, 0.3).unwrap().0;
    assert!(
        parameterized_distance_bound(
            &original,
            interval(0., 0.3),
            &left,
            interval(0., 1.),
            search(1e-10)
        )
        .unwrap()
            < 1e-9
    );
    let shifted = Curve::circular_arc(p(0., 0.), 1., 0.3, 1.3).unwrap();
    let bound = parameterized_distance_bound(
        &original,
        interval(0., 1.),
        &shifted,
        interval(0., 1.),
        search(1e-10),
    )
    .unwrap();
    let oracle = 2. * 0.05_f64.sin();
    assert!(
        bound >= oracle - 1e-15 && bound <= oracle + 1e-10,
        "{bound} versus {oracle}"
    );
    let huge = Curve::circular_arc(p(0., 0.), 1., 1e16, FRAC_PI_2).unwrap();
    let shifted_huge = Curve::circular_arc(p(0., 0.), 1., 1e16 + 2., FRAC_PI_2).unwrap();
    let outcome = parameterized_distance_bound(
        &huge,
        interval(0., 1.),
        &shifted_huge,
        interval(0., 1.),
        LengthSearch {
            max_depth: 8,
            ..search(1e-10)
        },
    );
    assert!(matches!(outcome, Err(GeometryError::NumericalLimit { .. })) || outcome.unwrap() > 1.);
}

#[test]
fn bounded_length_sum_includes_addition_roundoff_and_checks_inputs() {
    use tools_frontend_geometry::LengthEstimate;
    let values = vec![
        LengthEstimate {
            value: 0.01,
            error_bound: 0.
        };
        400
    ];
    let total = sum_length_estimates(&values).unwrap();
    assert!(
        (total.value - 4.).abs() + 1e-16 <= total.error_bound,
        "{total:?}"
    );
    assert_eq!(
        sum_length_estimates(&[]).unwrap(),
        LengthEstimate {
            value: 0.,
            error_bound: 0.
        }
    );
    for bad in [
        LengthEstimate {
            value: -1.,
            error_bound: 0.,
        },
        LengthEstimate {
            value: 1.,
            error_bound: -0.1,
        },
        LengthEstimate {
            value: f64::INFINITY,
            error_bound: 0.,
        },
        LengthEstimate {
            value: 1.,
            error_bound: f64::NAN,
        },
    ] {
        assert!(sum_length_estimates(&[bad]).is_err());
    }
    assert!(
        sum_length_estimates(
            &[LengthEstimate {
                value: f64::MAX,
                error_bound: 0.
            }; 2]
        )
        .is_err()
    );
    let uncertain = sum_length_estimates(&[
        LengthEstimate {
            value: 0.5,
            error_bound: 0.1,
        },
        LengthEstimate {
            value: 0.3,
            error_bound: 0.05,
        },
    ])
    .unwrap();
    assert!(
        uncertain.value - uncertain.error_bound <= 0.65
            && uncertain.value + uncertain.error_bound >= 0.95
    );
}

#[test]
fn correspondence_arc_bound_handles_distinct_centers_radii_and_orientation() {
    let a = Curve::circular_arc(p(0., 0.), 1., 0., FRAC_PI_2).unwrap();
    let b = Curve::circular_arc(p(1., 0.), 2., 0., FRAC_PI_2).unwrap();
    // Pointwise separation squared is 2+2*cos(theta); maximum is2 at theta0.
    let bound =
        parameterized_distance_bound(&a, interval(0., 1.), &b, interval(0., 1.), search(1e-7))
            .unwrap();
    assert!((2.0..=2.0 + 1e-7).contains(&bound), "{bound}");
    let backwards =
        parameterized_distance_bound(&a, interval(0., 1.), &a, interval(1., 0.), search(1e-7))
            .unwrap();
    assert!(
        backwards >= 2_f64.sqrt() - 1e-15 && backwards <= 2_f64.sqrt() + 1e-7,
        "{backwards}"
    );
}

#[test]
fn correspondence_bound_rejects_invalid_domains_and_exhausted_work() {
    let a = Curve::cubic(p(0., 0.), p(1. / 3., 0.), p(2. / 3., 0.), p(1., 0.));
    let b = Curve::cubic(p(0., 0.), p(1. / 3., 0.2), p(2. / 3., 0.2), p(1., 0.));
    assert!(matches!(
        parameterized_distance_bound(
            &a,
            interval(0., 1.),
            &b,
            interval(0., 1.),
            LengthSearch {
                max_iterations: 1,
                ..search(1e-9)
            }
        ),
        Err(GeometryError::NumericalLimit { .. })
    ));
    assert!(
        parameterized_distance_bound(&a, interval(0., 0.), &b, interval(0., 1.), search(1e-9))
            .is_err()
    );
    assert!(
        parameterized_distance_bound(
            &a,
            interval(0., f64::NAN),
            &b,
            interval(0., 1.),
            search(1e-9)
        )
        .is_err()
    );
    assert!(
        parameterized_distance_bound(&a, interval(0., 1.), &b, interval(0., 1.), search(0.))
            .is_err()
    );
    assert!(
        parameterized_distance_bound(
            &a,
            interval(0., 1.),
            &Curve::line(p(0., 0.), p(1., 0.)),
            interval(0., 1.),
            search(1e-9)
        )
        .is_err()
    );
}
