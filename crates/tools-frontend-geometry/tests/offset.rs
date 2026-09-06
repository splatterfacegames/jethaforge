use std::f64::consts::TAU;
use tools_frontend_geometry::boundary::{
    CurveLoop, CurveTopologyTolerance, DirectedCurve, validate_curve_loop,
};
use tools_frontend_geometry::offset::*;
use tools_frontend_geometry::{Curve, Point2, Winding};
fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn polygon(points: &[(f64, f64)]) -> CurveLoop {
    CurveLoop {
        curves: (0..points.len())
            .map(|i| DirectedCurve {
                curve: Curve::line(
                    p(points[i].0, points[i].1),
                    p(
                        points[(i + 1) % points.len()].0,
                        points[(i + 1) % points.len()].1,
                    ),
                ),
                reversed: false,
            })
            .collect(),
    }
}
fn options(join: OffsetJoin) -> OffsetOptions {
    OffsetOptions {
        join,
        positional_m: 1e-5,
        length_m: 1e-5,
        max_depth: 24,
    }
}
fn constant(chain: &CurveLoop, d: f64) -> Vec<OffsetProfile> {
    chain
        .curves
        .iter()
        .map(|c| OffsetProfile {
            knots: vec![
                OffsetKnot {
                    source_m: 0.,
                    distance_m: d,
                },
                OffsetKnot {
                    source_m: tools_frontend_geometry::curve_ops::interval_length(
                        &c.curve,
                        tools_frontend_geometry::curve_ops::ParameterInterval {
                            start: 0.,
                            end: 1.,
                        },
                        1e-8,
                        30,
                    )
                    .unwrap()
                    .value,
                    distance_m: d,
                },
            ],
        })
        .collect()
}
fn extent(chain: &CurveLoop) -> (f64, f64) {
    let bounds: Vec<_> = chain
        .curves
        .iter()
        .map(|c| c.curve.bounds().unwrap())
        .collect();
    let xmin = bounds.iter().map(|b| b.min.x).fold(f64::INFINITY, f64::min);
    let xmax = bounds
        .iter()
        .map(|b| b.max.x)
        .fold(f64::NEG_INFINITY, f64::max);
    let ymin = bounds.iter().map(|b| b.min.y).fold(f64::INFINITY, f64::min);
    let ymax = bounds
        .iter()
        .map(|b| b.max.y)
        .fold(f64::NEG_INFINITY, f64::max);
    (xmax - xmin, ymax - ymin)
}
#[test]
fn rectangle_400_by_600_mm_with_10_mm_miter_has_420_by_620_mm_extent() {
    let c = polygon(&[(0., 0.), (0.4, 0.), (0.4, 0.6), (0., 0.6)]);
    let r = offset_curve_chain(
        &c,
        &constant(&c, 0.01),
        options(OffsetJoin::Miter { limit: 4. }),
    )
    .unwrap();
    let (w, h) = extent(&r.loops[0]);
    assert!((w - 0.42).abs() < 1e-12);
    assert!((h - 0.62).abs() < 1e-12);
    assert!(r.findings.is_empty(), "{:?}", r.findings);
    assert!(
        r.correspondences
            .iter()
            .any(|m| m.kind == OffsetMappingKind::Join)
    );
}
#[test]
fn circle_keeps_analytic_radius_and_length() {
    let c = CurveLoop {
        curves: vec![DirectedCurve {
            curve: Curve::circular_arc(p(0., 0.), 0.2, 0., TAU).unwrap(),
            reversed: false,
        }],
    };
    let r = offset_curve_chain(&c, &constant(&c, 0.01), options(OffsetJoin::Round)).unwrap();
    assert_eq!(r.loops[0].curves.len(), 1);
    let Curve::CircularArc { radius, .. } = r.loops[0].curves[0].curve else {
        panic!("analytic arc lost")
    };
    assert!((radius - 0.21).abs() < 1e-14);
    assert!(
        (r.loops[0].curves[0].curve.length(1e-12, 24).unwrap().value - TAU * 0.21).abs() < 1e-12
    );
    assert!(r.findings.is_empty());
}
#[test]
fn round_and_bevel_joins_match_independent_perimeter_oracles() {
    let c = polygon(&[(0., 0.), (0.4, 0.), (0.4, 0.6), (0., 0.6)]);
    for (join, expected) in [
        (OffsetJoin::Round, 2. + TAU * 0.01),
        (OffsetJoin::Bevel, 2. + 4. * 2_f64.sqrt() * 0.01),
    ] {
        let r = offset_curve_chain(&c, &constant(&c, 0.01), options(join)).unwrap();
        let actual: f64 = r.loops[0]
            .curves
            .iter()
            .map(|c| c.curve.length(1e-9, 24).unwrap().value)
            .sum();
        assert!((actual - expected).abs() <= r.length_error_m);
        assert!(r.findings.is_empty(), "{:?}", r.findings);
    }
}
#[test]
fn variable_circle_is_bounded_against_an_archimedean_spiral_oracle() {
    let c = CurveLoop {
        curves: vec![DirectedCurve {
            curve: Curve::circular_arc(p(0., 0.), 0.2, 0., TAU).unwrap(),
            reversed: false,
        }],
    };
    let profile = OffsetProfile {
        knots: vec![
            OffsetKnot {
                source_m: 0.,
                distance_m: 0.01,
            },
            OffsetKnot {
                source_m: 0.2 * TAU / 2.,
                distance_m: 0.02,
            },
            OffsetKnot {
                source_m: 0.2 * TAU,
                distance_m: 0.01,
            },
        ],
    };
    let r = offset_curve_chain(&c, &[profile], options(OffsetJoin::Round)).unwrap();
    let k = 0.01 / std::f64::consts::PI;
    let primitive = |v: f64| 0.5 * (v * (v * v + k * k).sqrt() + k * k * (v / k).asinh());
    let expected = 2. * (primitive(0.22) - primitive(0.21)) / k;
    let actual: f64 = r.loops[0]
        .curves
        .iter()
        .map(|c| c.curve.length(1e-9, 24).unwrap().value)
        .sum();
    assert!(
        (actual - expected).abs() <= r.length_error_m,
        "actual {actual}, expected {expected}, bound {}",
        r.length_error_m
    );
    for mapping in &r.correspondences {
        if mapping.kind == OffsetMappingKind::Offset {
            let t = (mapping.source_interval.start + mapping.source_interval.end) / 2.;
            let radius = 0.21 + 0.02 * t.min(1. - t);
            let ideal = p(radius * (TAU * t).cos(), radius * (TAU * t).sin());
            let actual = r.loops[0].curves[mapping.output_curve]
                .curve
                .evaluate(0.5)
                .unwrap();
            assert!(ideal.distance_to(actual) <= r.positional_error_m);
        }
    }
}
#[test]
fn beyond_hole_collapse_retains_candidate_and_explicit_finding() {
    let c = CurveLoop {
        curves: vec![DirectedCurve {
            curve: Curve::circular_arc(p(0., 0.), 0.01, 0., -TAU).unwrap(),
            reversed: false,
        }],
    };
    let r = offset_curve_chain(&c, &constant(&c, 0.02), options(OffsetJoin::Round)).unwrap();
    assert_eq!(r.loops.len(), 1);
    assert!(
        r.findings
            .iter()
            .any(|f| matches!(f, OffsetFinding::Collapsed { source_curve: 0 }))
    );
}
#[test]
fn exhausted_curved_subdivision_is_explicit() {
    let c = CurveLoop {
        curves: vec![DirectedCurve {
            curve: Curve::circular_arc(p(0., 0.), 0.2, 0., TAU).unwrap(),
            reversed: false,
        }],
    };
    let profile = OffsetProfile {
        knots: vec![
            OffsetKnot {
                source_m: 0.,
                distance_m: 0.01,
            },
            OffsetKnot {
                source_m: 0.2 * TAU,
                distance_m: 0.02,
            },
        ],
    };
    let result = offset_curve_chain(
        &c,
        &[profile],
        OffsetOptions {
            max_depth: 0,
            ..options(OffsetJoin::Bevel)
        },
    );
    assert!(matches!(
        result,
        Err(tools_frontend_geometry::GeometryError::NumericalLimit { .. })
    ));
}
#[test]
fn concave_l_trims_overlapping_inner_corner_without_losing_region() {
    let c = polygon(&[
        (0., 0.),
        (0.4, 0.),
        (0.4, 0.2),
        (0.2, 0.2),
        (0.2, 0.6),
        (0., 0.6),
    ]);
    let r = offset_curve_chain(
        &c,
        &constant(&c, 0.01),
        options(OffsetJoin::Miter { limit: 4. }),
    )
    .unwrap();
    assert_eq!(r.loops.len(), 1);
    assert!(r.findings.is_empty(), "{:?}", r.findings);
    validate_curve_loop(
        &r.loops[0],
        Winding::CounterClockwise,
        CurveTopologyTolerance {
            positional_m: 1e-7,
            length_m: 1e-7,
            max_depth: 24,
        },
    )
    .unwrap();
}
#[test]
fn variable_width_straight_edge_preserves_measured_knot() {
    let c = polygon(&[(0., 0.), (0.4, 0.), (0.4, 0.6), (0., 0.6)]);
    let mut profiles = constant(&c, 0.01);
    profiles[0].knots = vec![
        OffsetKnot {
            source_m: 0.,
            distance_m: 0.01,
        },
        OffsetKnot {
            source_m: 0.2,
            distance_m: 0.03,
        },
        OffsetKnot {
            source_m: 0.4,
            distance_m: 0.01,
        },
    ];
    let r = offset_curve_chain(&c, &profiles, options(OffsetJoin::Bevel)).unwrap();
    assert!(
        r.loops[0]
            .curves
            .iter()
            .any(|v| v.curve.evaluate(0.).unwrap().distance_to(p(0.2, -0.03)) < 1e-12)
    );
    assert!(r.positional_error_m <= 1e-5 && r.length_error_m <= 1e-5);
}
#[test]
fn clockwise_hole_collapse_is_explicit() {
    let c = CurveLoop {
        curves: vec![DirectedCurve {
            curve: Curve::circular_arc(p(0., 0.), 0.01, 0., -TAU).unwrap(),
            reversed: false,
        }],
    };
    let r = offset_curve_chain(&c, &constant(&c, 0.01), options(OffsetJoin::Round)).unwrap();
    assert!(
        r.findings
            .iter()
            .any(|f| matches!(f, OffsetFinding::Collapsed { source_curve: 0 }))
    );
    assert!(r.loops.is_empty());
}
#[test]
fn cubic_variable_offset_reports_verified_approximation_not_an_exact_cubic() {
    let c = CurveLoop {
        curves: vec![
            DirectedCurve {
                curve: Curve::cubic(p(0., 0.), p(0.1, -0.05), p(0.3, -0.05), p(0.4, 0.)),
                reversed: false,
            },
            DirectedCurve {
                curve: Curve::line(p(0.4, 0.), p(0.4, 0.5)),
                reversed: false,
            },
            DirectedCurve {
                curve: Curve::line(p(0.4, 0.5), p(0., 0.5)),
                reversed: false,
            },
            DirectedCurve {
                curve: Curve::line(p(0., 0.5), p(0., 0.)),
                reversed: false,
            },
        ],
    };
    let mut profiles = constant(&c, 0.01);
    let end = profiles[0].knots[1].source_m;
    profiles[0].knots = vec![
        OffsetKnot {
            source_m: 0.,
            distance_m: 0.01,
        },
        OffsetKnot {
            source_m: end * 0.4,
            distance_m: 0.02,
        },
        OffsetKnot {
            source_m: end,
            distance_m: 0.01,
        },
    ];
    let mut precision = options(OffsetJoin::Bevel);
    precision.positional_m = 1e-8;
    precision.length_m = 1e-8;
    let r = offset_curve_chain(&c, &profiles, precision).unwrap();
    assert!(r.positional_error_m <= precision.positional_m);
    assert!(r.length_error_m <= precision.length_m);
    assert!(
        r.correspondences
            .iter()
            .filter(|m| m.source_curve == 0 && m.kind == OffsetMappingKind::Offset)
            .count()
            > 4
    );
    assert!(
        r.loops
            .iter()
            .flat_map(|l| &l.curves)
            .all(|c| !matches!(c.curve, Curve::Cubic { .. }))
    );
    // Independent polynomial and Simpson oracle: no production offset,
    // projection, arc map, tangent or length integration code is reused.
    let derivative = |t: f64| p(0.3 + 0.6 * t - 0.6 * t * t, -0.15 + 0.3 * t);
    let source_point = |t: f64| {
        p(
            0.3 * t + 0.3 * t * t - 0.2 * t * t * t,
            -0.15 * t + 0.15 * t * t,
        )
    };
    let normal_point = |t: f64, s: f64| {
        let distance = if s <= end * 0.4 {
            0.01 + 0.01 * s / (end * 0.4)
        } else {
            0.02 - 0.01 * (s - end * 0.4) / (end * 0.6)
        };
        let v = derivative(t);
        source_point(t) + p(v.y, -v.x) * (distance / v.norm())
    };
    for map in r
        .correspondences
        .iter()
        .filter(|m| m.source_curve == 0 && m.kind == OffsetMappingKind::Offset)
        .step_by(17)
    {
        let t = (map.source_interval.start + map.source_interval.end) / 2.;
        let intervals = 1024;
        let step = t / intervals as f64;
        let mut integral = derivative(0.).norm() + derivative(t).norm();
        for i in 1..intervals {
            integral += derivative(i as f64 * step).norm() * if i % 2 == 0 { 2. } else { 4. };
        }
        let ideal = normal_point(t, integral * step / 3.);
        let candidate = r.loops[0].curves[map.output_curve]
            .curve
            .evaluate(0.5)
            .unwrap();
        assert!(ideal.distance_to(candidate) <= r.positional_error_m);
    }
    let samples = 40_000;
    let step = 1. / samples as f64;
    let (mut source_s, mut reference_length) = (0., 0.);
    let mut previous = normal_point(0., 0.);
    for i in 1..=samples {
        let t = i as f64 * step;
        source_s += step / 6.
            * (derivative(t - step).norm()
                + 4. * derivative(t - step * 0.5).norm()
                + derivative(t).norm());
        let next = normal_point(t, source_s);
        reference_length += previous.distance_to(next);
        previous = next;
    }
    let candidate_length: f64 = r
        .correspondences
        .iter()
        .filter(|m| m.source_curve == 0 && m.kind == OffsetMappingKind::Offset)
        .map(|m| {
            r.loops[0].curves[m.output_curve]
                .curve
                .length(1e-9, 24)
                .unwrap()
                .value
        })
        .sum();
    assert!(
        (candidate_length - reference_length).abs() <= r.length_error_m + 2e-9,
        "candidate {candidate_length}, oracle {reference_length}, bound {}",
        r.length_error_m
    );
}

#[test]
fn variable_semicircle_at_default_precision_encloses_analytic_spiral_length() {
    let pi = std::f64::consts::PI;
    let c = CurveLoop {
        curves: vec![
            DirectedCurve {
                curve: Curve::circular_arc(p(0., 0.), 0.2, 0., pi).unwrap(),
                reversed: false,
            },
            DirectedCurve {
                curve: Curve::line(p(-0.2, 0.), p(0.2, 0.)),
                reversed: false,
            },
        ],
    };
    let mut profiles = constant(&c, 0.01);
    profiles[0].knots[1].distance_m = 0.02;
    let mut precision = options(OffsetJoin::Round);
    precision.positional_m = 5e-9;
    precision.length_m = 5e-9;
    let result = offset_curve_chain(&c, &profiles, precision).unwrap();
    assert!(result.positional_error_m <= precision.positional_m);
    assert!(result.length_error_m <= precision.length_m);
    // Independent antiderivative of sqrt(R(theta)^2 + R'(theta)^2),
    // R(theta)=.21+.01*theta/pi; add the diameter and explicit round joins.
    let slope = 0.01 / pi;
    let primitive = |radius: f64| {
        let hypotenuse = radius.hypot(slope);
        (radius * hypotenuse + slope * slope * (radius + hypotenuse).ln()) / (2. * slope)
    };
    let oracle = primitive(0.22) - primitive(0.21) + 0.4 + 0.01 + 0.015 * pi;
    let actual: f64 = result.loops[0]
        .curves
        .iter()
        .map(|c| c.curve.length(1e-12, 24).unwrap().value)
        .sum();
    assert!(
        (actual - oracle).abs() <= result.length_error_m + 2e-12,
        "candidate {actual}, analytic oracle {oracle}, bound {}",
        result.length_error_m
    );
}

#[test]
fn nonuniform_straight_cubic_width_map_encloses_exact_piecewise_line_perimeter() {
    let mut c = polygon(&[(0., 0.), (0.4, 0.), (0.4, 0.5), (0., 0.5)]);
    c.curves[0].curve = Curve::cubic(p(0., 0.), p(0.1, 0.), p(0.3, 0.), p(0.4, 0.));
    let mut profiles = constant(&c, 0.01);
    profiles[0].knots.insert(
        1,
        OffsetKnot {
            source_m: 0.16,
            distance_m: 0.02,
        },
    );
    let mut precision = options(OffsetJoin::Bevel);
    precision.positional_m = 1e-8;
    precision.length_m = 1e-8;
    let result = offset_curve_chain(&c, &profiles, precision).unwrap();
    let expected = 0.16_f64.hypot(0.01) + 0.24_f64.hypot(0.01) + 1.4 + 4. * 0.01 * 2_f64.sqrt();
    let actual: f64 = result.loops[0]
        .curves
        .iter()
        .map(|c| {
            let Curve::Line { start, end } = c.curve else {
                panic!("straight source generated nonline")
            };
            start.distance_to(end)
        })
        .sum();
    assert!((actual - expected).abs() <= result.length_error_m + 2e-13);
    assert!(result.length_error_m <= precision.length_m);
    assert!(result.positional_error_m <= precision.positional_m);
}

#[test]
fn mapped_cubic_refuses_unattainable_precision_with_the_same_finite_work_cap() {
    let mut c = polygon(&[(0., 0.), (0.4, 0.), (0.4, 0.5), (0., 0.5)]);
    c.curves[0].curve = Curve::cubic(p(0., 0.), p(0.1, 0.), p(0.3, 0.), p(0.4, 0.));
    let mut profiles = constant(&c, 0.01);
    profiles[0].knots[1].distance_m = 0.02;
    let mut precision = options(OffsetJoin::Bevel);
    precision.positional_m = 2e-11;
    precision.length_m = 2e-11;
    let error = offset_curve_chain(&c, &profiles, precision).unwrap_err();
    assert!(
        matches!(
            error,
            tools_frontend_geometry::GeometryError::NumericalLimit {
                operation: "offset arc-map work" | "offset work budget",
                requested: 131_072.,
                achievable: 131_073.
            }
        ),
        "unexpected refusal: {error:?}"
    );
}

#[test]
fn reversed_uses_map_to_decreasing_original_parameters() {
    let mut chain = polygon(&[(0., 0.), (0.4, 0.), (0.4, 0.6), (0., 0.6)]);
    for directed in &mut chain.curves {
        directed.curve = tools_frontend_geometry::curve_ops::reversed(&directed.curve).unwrap();
        directed.reversed = true;
    }
    let result = offset_curve_chain(
        &chain,
        &constant(&chain, 0.01),
        options(OffsetJoin::Miter { limit: 4. }),
    )
    .unwrap();
    assert!(
        result
            .correspondences
            .iter()
            .filter(|m| m.kind == OffsetMappingKind::Offset)
            .all(|m| m.source_interval.start > m.source_interval.end)
    );
    let (width, height) = extent(&result.loops[0]);
    assert!((width - 0.42).abs() < 1e-12 && (height - 0.62).abs() < 1e-12);
}

#[test]
fn narrow_miter_limit_retains_bevel_candidate_and_finding() {
    let chain = polygon(&[(0., 0.), (0.4, 0.), (0.4, 0.6), (0., 0.6)]);
    let result = offset_curve_chain(
        &chain,
        &constant(&chain, 0.01),
        options(OffsetJoin::Miter { limit: 1. }),
    )
    .unwrap();
    assert_eq!(result.loops.len(), 1);
    assert_eq!(
        result
            .findings
            .iter()
            .filter(|f| matches!(f, OffsetFinding::MiterLimit { .. }))
            .count(),
        4
    );
}

#[test]
fn collapsed_concave_inset_retains_the_raw_candidate_for_inspection() {
    let chain = polygon(&[
        (0., 0.),
        (0.4, 0.),
        (0.4, 0.2),
        (0.2, 0.2),
        (0.2, 0.6),
        (0., 0.6),
    ]);
    let result = offset_curve_chain(
        &chain,
        &constant(&chain, -0.15),
        options(OffsetJoin::Miter { limit: 4. }),
    )
    .unwrap();
    assert!(!result.loops.is_empty());
    assert!(
        result.findings.iter().any(|f| matches!(
            f,
            OffsetFinding::SelfIntersection { .. }
                | OffsetFinding::TopologyUnresolved { .. }
                | OffsetFinding::Collapsed { .. }
        )),
        "{:?}",
        result.findings
    );
}

#[test]
fn analytic_arc_miter_uses_endpoint_tangent_instead_of_whole_arc_chord() {
    let chain = CurveLoop {
        curves: vec![
            DirectedCurve {
                curve: Curve::circular_arc(p(0., 0.), 0.5, 0., std::f64::consts::PI).unwrap(),
                reversed: false,
            },
            DirectedCurve {
                curve: Curve::line(p(-0.5, 0.), p(0.5, 0.)),
                reversed: false,
            },
        ],
    };
    let result = offset_curve_chain(
        &chain,
        &constant(&chain, 0.01),
        options(OffsetJoin::Miter { limit: 4. }),
    )
    .unwrap();
    assert!(result.findings.is_empty(), "{:?}", result.findings);
    for expected in [p(-0.51, -0.01), p(0.51, -0.01)] {
        assert!(
            result.loops[0].curves.iter().any(|d| d
                .curve
                .evaluate(0.)
                .unwrap()
                .distance_to(expected)
                < 1e-12)
        );
    }
    assert!(matches!(
        result.loops[0].curves[0].curve,
        Curve::CircularArc { .. }
    ));
}

#[test]
fn approximated_cubic_miter_uses_true_offset_tangent_with_reported_error() {
    let chain = CurveLoop {
        curves: vec![
            DirectedCurve {
                curve: Curve::cubic(p(0., 0.), p(0.1, -0.05), p(0.3, -0.05), p(0.4, 0.)),
                reversed: false,
            },
            DirectedCurve {
                curve: Curve::line(p(0.4, 0.), p(0.4, 0.5)),
                reversed: false,
            },
            DirectedCurve {
                curve: Curve::line(p(0.4, 0.5), p(0., 0.5)),
                reversed: false,
            },
            DirectedCurve {
                curve: Curve::line(p(0., 0.5), p(0., 0.)),
                reversed: false,
            },
        ],
    };
    let result = offset_curve_chain(
        &chain,
        &constant(&chain, 0.01),
        options(OffsetJoin::Miter { limit: 4. }),
    )
    .unwrap();
    let endpoint = p(0.4, 0.) + p(0.15, -0.3) * (0.01 / (0.3_f64.hypot(0.15)));
    let ideal = p(0.41, endpoint.y + (0.41 - endpoint.x) * 0.5);
    let actual_error = result
        .correspondences
        .iter()
        .filter(|m| m.kind == OffsetMappingKind::Join && m.source_curve == 0)
        .map(|m| {
            result.loops[0].curves[m.output_curve]
                .curve
                .evaluate(1.)
                .unwrap()
                .distance_to(ideal)
        })
        .fold(f64::INFINITY, f64::min);
    assert!(
        actual_error <= result.positional_error_m,
        "miter error {actual_error}, bound {}",
        result.positional_error_m
    );
}

#[test]
fn large_analytic_offset_uses_output_scale_for_roundoff_and_exact_closure() {
    for angle in [0., 0.0159] {
        let chain = CurveLoop {
            curves: vec![DirectedCurve {
                curve: Curve::circular_arc(p(0., 0.), 0.2, angle, TAU).unwrap(),
                reversed: false,
            }],
        };
        let result = offset_curve_chain(
            &chain,
            &constant(&chain, 100_000.),
            options(OffsetJoin::Miter { limit: 4. }),
        )
        .unwrap();
        assert!(result.findings.is_empty(), "{:?}", result.findings);
        assert_eq!(result.loops[0].curves.len(), 1);
        // Knuth two-sum exposes the exact residual of adding the two input
        // f64 values; computing `(r+d)-(r+d)` would hide this regression.
        let sum = 100_000_f64 + 0.2;
        let back = sum - 100_000.;
        let residual = (100_000. - (sum - back)) + (0.2 - back);
        assert!(residual.abs() <= result.positional_error_m);
        assert!(TAU * residual.abs() <= result.length_error_m);
    }
}

#[test]
fn unequal_round_widths_use_source_normals_without_cancellation_amplification() {
    for width in [3e-10, 3e-8, 3e-6] {
        let chain = polygon(&[(0., 0.), (1., 2.), (-1., 3.), (-2., 1.)]);
        let mut profiles = constant(&chain, 1000.);
        profiles[0] = constant(&chain, width)[0].clone();
        let result = offset_curve_chain(
            &chain,
            &profiles,
            OffsetOptions {
                positional_m: 1e-3,
                length_m: 1e-3,
                ..options(OffsetJoin::Round)
            },
        )
        .unwrap();
        let expected = p(1., 2.) + p(2., -1.) * (1000. / 5_f64.sqrt());
        let error = result
            .correspondences
            .iter()
            .filter(|m| m.kind == OffsetMappingKind::Join && m.source_curve == 0)
            .map(|m| {
                result.loops[0].curves[m.output_curve]
                    .curve
                    .evaluate(1.)
                    .unwrap()
                    .distance_to(expected)
            })
            .fold(f64::INFINITY, f64::min);
        assert!(
            error <= result.positional_error_m,
            "round radial error {error}, bound {}",
            result.positional_error_m
        );
    }
}
