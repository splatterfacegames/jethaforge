use tools_frontend_geometry::boundary::{CurveLoop, DirectedCurve};
use tools_frontend_geometry::curve_ops::offset_span::{
    OffsetSpanInput, OriginalOffsetTopology, offset_composed_curve_chain,
};
use tools_frontend_geometry::curve_ops::{
    ComposedCurveSpan, ParameterInterval, composed_interval_length,
};
use tools_frontend_geometry::offset::{
    OffsetFinding, OffsetJoin, OffsetKnot, OffsetOptions, OffsetProfile, offset_curve_chain,
};
use tools_frontend_geometry::{Curve, GeometryError, Point2};
fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn range(start: f64, end: f64) -> ParameterInterval {
    ParameterInterval { start, end }
}
fn options(join: OffsetJoin) -> OffsetOptions {
    OffsetOptions {
        join,
        positional_m: 1e-8,
        length_m: 1e-8,
        max_depth: 24,
    }
}
fn input(source: ComposedCurveSpan, width: f64) -> OffsetSpanInput {
    let length = composed_interval_length(&source.curve, source.base, source.fractions, 1e-12, 32)
        .unwrap()
        .value;
    OffsetSpanInput {
        source,
        profile: OffsetProfile {
            knots: vec![
                OffsetKnot {
                    source_m: 0.,
                    distance_m: width,
                },
                OffsetKnot {
                    source_m: length,
                    distance_m: width,
                },
            ],
        },
        origin_error_m: 0.,
    }
}
fn rectangle() -> Vec<OffsetSpanInput> {
    let points = [p(0., 0.), p(0.5, 0.), p(0.5, 0.5), p(0., 0.5)];
    (0..4)
        .map(|i| {
            let a = points[i];
            let b = points[(i + 1) % 4];
            let direction = b - a;
            input(
                ComposedCurveSpan {
                    curve: Curve::line(a - direction * 1.5, a + direction * 2.5),
                    base: range(0.25, 0.75),
                    fractions: range(0.25, 0.75),
                },
                0.01,
            )
        })
        .collect()
}
fn measured_output(result: &tools_frontend_geometry::offset::OffsetResult) -> f64 {
    result
        .loops
        .iter()
        .flat_map(|l| &l.curves)
        .map(|c| match c.curve {
            Curve::Line { start, end } => start.distance_to(end),
            Curve::CircularArc {
                radius,
                sweep_angle,
                ..
            } => radius * sweep_angle.abs(),
            _ => panic!("unexpected exact cubic offset"),
        })
        .sum()
}

#[test]
fn composed_rectangle_all_join_styles_enclose_independent_perimeter_oracles() {
    for (join, expected) in [
        (OffsetJoin::Bevel, 2. + 4. * 2_f64.sqrt() * 0.01),
        (OffsetJoin::Miter { limit: 4. }, 2.08),
        (OffsetJoin::Round, 2. + std::f64::consts::TAU * 0.01),
    ] {
        let inputs = rectangle();
        let before = inputs.clone();
        let result = offset_composed_curve_chain(&inputs, options(join)).unwrap();
        assert!((measured_output(&result.offset) - expected).abs() <= result.offset.length_error_m);
        assert!(result.offset.positional_error_m <= 1e-8 && result.offset.length_error_m <= 1e-8);
        assert_eq!(result.original_topology, OriginalOffsetTopology::Unresolved);
        assert_eq!(result.inputs, inputs);
        assert_eq!(inputs, before);
        assert_eq!(result.restrictions.len(), 4);
        assert_eq!(
            result.correspondences.len(),
            result.offset.correspondences.len()
        );
        for map in &result.correspondences {
            assert_eq!(
                map.source_span,
                result.offset.correspondences[map.output_curve].source_curve
            );
            assert!(map.native_parameter_error.is_finite() && map.native_parameter_error >= 0.);
        }
    }
}

#[test]
fn exact_identity_preserves_existing_numeric_and_topology_results() {
    let mut inputs = rectangle();
    for item in &mut inputs {
        let restriction =
            tools_frontend_geometry::curve_ops::restrict_composed_curve(&item.source, 1e-10, 24)
                .unwrap();
        item.source = ComposedCurveSpan {
            curve: restriction.geometry,
            base: range(0., 1.),
            fractions: range(0., 1.),
        };
    }
    let chain = CurveLoop {
        curves: inputs
            .iter()
            .map(|i| DirectedCurve {
                curve: i.source.curve.clone(),
                reversed: false,
            })
            .collect(),
    };
    let profiles = inputs.iter().map(|i| i.profile.clone()).collect::<Vec<_>>();
    let expected =
        offset_curve_chain(&chain, &profiles, options(OffsetJoin::Miter { limit: 4. })).unwrap();
    let actual =
        offset_composed_curve_chain(&inputs, options(OffsetJoin::Miter { limit: 4. })).unwrap();
    assert_eq!(actual.offset, expected);
    assert_eq!(
        actual.original_topology,
        OriginalOffsetTopology::SameAsMaterialized
    );
}

#[test]
fn composed_circle_retains_analytic_radius_and_offset_length() {
    let tau = std::f64::consts::TAU;
    let inputs = (0..4)
        .map(|i| {
            input(
                ComposedCurveSpan {
                    curve: Curve::circular_arc(
                        p(0., 0.),
                        0.2,
                        i as f64 * tau / 4. - tau * 0.375,
                        tau,
                    )
                    .unwrap(),
                    base: range(0.25, 0.75),
                    fractions: range(0.25, 0.75),
                },
                0.01,
            )
        })
        .collect::<Vec<_>>();
    let result = offset_composed_curve_chain(&inputs, options(OffsetJoin::Round)).unwrap();
    assert!((measured_output(&result.offset) - 0.21 * tau).abs() <= result.offset.length_error_m);
    for curve in &result.offset.loops[0].curves {
        if let Curve::CircularArc { radius, .. } = curve.curve {
            assert!((radius - 0.21).abs() <= result.offset.positional_error_m);
        }
    }
    assert!(result.transports.iter().any(|t| t.normal_error > 0.));
}

#[test]
fn constant_origin_uncertainty_is_charged_to_variable_width_and_length() {
    let mut inputs = rectangle();
    inputs[0].origin_error_m = 1e-9;
    inputs[0].profile.knots = vec![
        OffsetKnot {
            source_m: 0.,
            distance_m: 0.01,
        },
        OffsetKnot {
            source_m: 0.25,
            distance_m: 0.02,
        },
        OffsetKnot {
            source_m: 0.5,
            distance_m: 0.01,
        },
    ];
    let result = offset_composed_curve_chain(&inputs, options(OffsetJoin::Bevel)).unwrap();
    assert!(result.transports[0].source_coordinate_error_m >= 1e-9);
    assert!(result.transports[0].width_error_m >= 4e-11);
    assert!(result.transports[0].length_error_m >= 1.6e-10);
    assert!(result.offset.positional_error_m <= 1e-8 && result.offset.length_error_m <= 1e-8);
    inputs[0].origin_error_m = 1e-3;
    assert!(matches!(
        offset_composed_curve_chain(&inputs, options(OffsetJoin::Bevel)),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn uncertain_miter_limit_and_round_width_side_refuse() {
    assert!(matches!(
        offset_composed_curve_chain(
            &rectangle(),
            options(OffsetJoin::Miter {
                limit: 2_f64.sqrt()
            })
        ),
        Err(GeometryError::NumericalLimit { .. })
    ));
    let mut inputs = rectangle();
    inputs[0].profile.knots[0].distance_m = 1e-12;
    inputs[0].origin_error_m = 1e-8;
    assert!(matches!(
        offset_composed_curve_chain(&inputs, options(OffsetJoin::Round)),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn collapsed_identity_remains_an_explicit_unknown_candidate() {
    let source = ComposedCurveSpan {
        curve: Curve::circular_arc(p(0., 0.), 0.2, 0., std::f64::consts::TAU).unwrap(),
        base: range(0., 1.),
        fractions: range(0., 1.),
    };
    let result =
        offset_composed_curve_chain(&[input(source, -0.2)], options(OffsetJoin::Round)).unwrap();
    assert!(result.offset.loops.is_empty());
    assert!(
        result
            .offset
            .findings
            .iter()
            .any(|f| matches!(f, OffsetFinding::Collapsed { .. }))
    );
}

#[test]
fn reversed_original_curves_and_bases_keep_directed_correspondence() {
    let mut inputs = rectangle();
    for item in &mut inputs {
        item.source.curve =
            tools_frontend_geometry::curve_ops::reversed(&item.source.curve).unwrap();
        item.source.base = range(0.75, 0.25);
    }
    let result =
        offset_composed_curve_chain(&inputs, options(OffsetJoin::Miter { limit: 4. })).unwrap();
    assert!((measured_output(&result.offset) - 2.08).abs() <= result.offset.length_error_m);
    assert!(
        result
            .correspondences
            .iter()
            .filter(|m| m.kind == tools_frontend_geometry::offset::OffsetMappingKind::Offset)
            .all(|m| m.native_interval.start > m.native_interval.end)
    );
    assert_eq!(result.inputs, inputs);
}

#[test]
fn ordinary_partial_cubic_variable_profile_fits_the_app_budget() {
    let original = ComposedCurveSpan {
        curve: Curve::cubic(p(0., 0.), p(0.1, -0.05), p(0.3, -0.05), p(0.4, 0.)),
        base: range(0.1, 0.9),
        fractions: range(0.2, 0.8),
    };
    let restriction =
        tools_frontend_geometry::curve_ops::restrict_composed_curve(&original, 1e-12, 24).unwrap();
    let a = restriction.geometry.evaluate(0.).unwrap();
    let b = restriction.geometry.evaluate(1.).unwrap();
    let mut inputs = vec![input(original, 0.01)];
    let length = inputs[0].profile.knots[1].source_m;
    inputs[0].profile.knots.insert(
        1,
        OffsetKnot {
            source_m: 0.4 * length,
            distance_m: 0.02,
        },
    );
    for (start, end) in [
        (b, p(b.x, 0.5)),
        (p(b.x, 0.5), p(a.x, 0.5)),
        (p(a.x, 0.5), a),
    ] {
        inputs.push(input(
            ComposedCurveSpan {
                curve: Curve::line(start, end),
                base: range(0., 1.),
                fractions: range(0., 1.),
            },
            0.01,
        ));
    }
    let result = offset_composed_curve_chain(&inputs, options(OffsetJoin::Bevel)).unwrap();
    assert!(result.offset.positional_error_m <= 1e-8 && result.offset.length_error_m <= 1e-8);
    assert!(result.transports[0].normal_error > 0.);
    assert!(result.transports[0].normal_derivative_error > 0.);
    assert_eq!(result.original_topology, OriginalOffsetTopology::Unresolved);
}

#[test]
fn original_fraction_length_and_map_are_not_replaced_by_the_materialized_trim() {
    let source = ComposedCurveSpan {
        curve: Curve::line(p(0., 0.), p(1., 0.)),
        base: range(0.2, 0.8),
        fractions: range(0.3, 0.3001),
    };
    let restriction =
        tools_frontend_geometry::curve_ops::restrict_composed_curve(&source, 1e-12, 24).unwrap();
    let a = restriction.geometry.evaluate(0.).unwrap();
    let b = restriction.geometry.evaluate(1.).unwrap();
    let mut inputs = vec![input(source.clone(), 0.)];
    for (start, end) in [
        (b, b + p(0., 0.5)),
        (b + p(0., 0.5), a + p(0., 0.5)),
        (a + p(0., 0.5), a),
    ] {
        inputs.push(input(
            ComposedCurveSpan {
                curve: Curve::line(start, end),
                base: range(0., 1.),
                fractions: range(0., 1.),
            },
            0.,
        ));
    }
    let result = offset_composed_curve_chain(&inputs, options(OffsetJoin::Bevel)).unwrap();
    let exact_length_nearest = 5.9999999999993395e-5;
    let length = result.restrictions[0].source_length;
    assert!((length.value - exact_length_nearest).abs() <= length.error_bound);
    assert_eq!(result.inputs[0].source, source);
    let map = result
        .correspondences
        .iter()
        .find(|m| {
            m.source_span == 0
                && m.kind == tools_frontend_geometry::offset::OffsetMappingKind::Offset
        })
        .unwrap();
    assert_eq!(map.local_interval, range(0., 1.));
    assert!(map.native_parameter_error > 0.);
    assert!(result.transports[0].source_coordinate_error_m >= length.error_bound);
}

#[test]
fn partial_arc_variable_width_encloses_an_independent_spiral_length() {
    let pi = std::f64::consts::PI;
    let arc = ComposedCurveSpan {
        curve: Curve::circular_arc(p(0., 0.), 0.2, -pi / 2., 2. * pi).unwrap(),
        base: range(0.25, 0.75),
        fractions: range(0., 1.),
    };
    let line = ComposedCurveSpan {
        curve: Curve::line(p(-0.4, 0.), p(0.4, 0.)),
        base: range(0.25, 0.75),
        fractions: range(0., 1.),
    };
    let mut inputs = vec![input(arc, 0.01), input(line, 0.01)];
    inputs[0].profile.knots[1].distance_m = 0.02;
    let result = offset_composed_curve_chain(&inputs, options(OffsetJoin::Round)).unwrap();
    // The upper semicircle offset is R(theta)=.21+b*theta. Its length
    // integral is sqrt(R^2+b^2)dtheta, independently evaluated in closed form.
    let b = 0.01 / pi;
    let antiderivative = |r: f64| 0.5 * (r * (r * r + b * b).sqrt() + b * b * (r / b).asinh());
    let spiral = (antiderivative(0.22) - antiderivative(0.21)) / b;
    let expected = spiral + 0.4 + 0.01 + 0.015 * pi;
    assert!(
        (measured_output(&result.offset) - expected).abs() <= result.offset.length_error_m + 1e-13
    );
    assert!(result.offset.positional_error_m <= 1e-8 && result.offset.length_error_m <= 1e-8);
    assert!(result.transports[0].normal_error > 0.);
}

#[test]
fn omitted_round_corner_cannot_hide_possible_concave_line_clipping() {
    let points = [
        p(0., 0.),
        p(0.25, 0.),
        p(0.5, -1e-13),
        p(0.5, 0.5),
        p(0., 0.5),
    ];
    let mut inputs = (0..points.len())
        .map(|i| {
            let a = points[i];
            let b = points[(i + 1) % points.len()];
            let v = b - a;
            input(
                ComposedCurveSpan {
                    curve: Curve::line(a - v * 0.5, b + v * 0.5),
                    base: range(0.25, 0.75),
                    fractions: range(0., 1.),
                },
                0.01,
            )
        })
        .collect::<Vec<_>>();
    inputs[0].profile.knots[0].distance_m = 0.001;
    inputs[1].profile.knots[1].distance_m = 0.001;
    inputs[0].origin_error_m = 1e-12;
    inputs[1].origin_error_m = 1e-12;
    assert!(matches!(
        offset_composed_curve_chain(&inputs, options(OffsetJoin::Round)),
        Err(GeometryError::NumericalLimit { .. })
    ));
}

#[test]
fn zero_width_original_spans_keep_full_source_length_evidence() {
    for join in [
        OffsetJoin::Bevel,
        OffsetJoin::Round,
        OffsetJoin::Miter { limit: 4. },
    ] {
        let mut inputs = rectangle();
        for item in &mut inputs {
            for knot in &mut item.profile.knots {
                knot.distance_m = 0.;
            }
        }
        let result = offset_composed_curve_chain(&inputs, options(join)).unwrap();
        assert!((measured_output(&result.offset) - 2.).abs() <= result.offset.length_error_m);
        assert_eq!(result.restrictions.len(), 4);
        assert!(
            result
                .restrictions
                .iter()
                .all(|r| r.source_length.error_bound > 0.)
        );
    }
}

#[test]
fn selected_span_can_adjoin_exact_zero_profiles() {
    let mut inputs = rectangle();
    for item in &mut inputs[1..] {
        for knot in &mut item.profile.knots {
            knot.distance_m = 0.;
        }
    }
    for join in [
        OffsetJoin::Bevel,
        OffsetJoin::Round,
        OffsetJoin::Miter { limit: 4. },
    ] {
        let result = offset_composed_curve_chain(&inputs, options(join)).unwrap();
        let expected = if join == OffsetJoin::Round {
            2.02 + std::f64::consts::PI * 0.01
        } else {
            2.02
        };
        assert!((measured_output(&result.offset) - expected).abs() <= result.offset.length_error_m);
    }
}

#[test]
fn nonfinite_origin_and_unresolvable_original_control_precision_reject() {
    let mut inputs = rectangle();
    inputs[0].origin_error_m = f64::NAN;
    assert!(matches!(
        offset_composed_curve_chain(&inputs, options(OffsetJoin::Bevel)),
        Err(GeometryError::NonFinite { .. })
    ));
    let big = 2_f64.powi(38);
    let original = ComposedCurveSpan {
        curve: Curve::cubic(
            p(3. * big + 1., 0.),
            p(-big + 1., 1.),
            p(-big + 1., 2.),
            p(3. * big + 1., 3.),
        ),
        base: range(0.49, 0.51),
        fractions: range(0.49999, 0.50001),
    };
    inputs = rectangle();
    inputs[0].source = original;
    assert!(matches!(
        offset_composed_curve_chain(&inputs, options(OffsetJoin::Bevel)),
        Err(GeometryError::NumericalLimit { .. })
    ));
}
