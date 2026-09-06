//! Curve-native loop measurement and bounded topology checks.
//!
//! Validation never certifies a loop from an unqualified display polygon. Native
//! curves are subdivided into injective spans. Nonincident spans must have a
//! proved clearance beyond `positional_m`; incident spans need a separating
//! control-hull plane through their common endpoint. Unresolved cases fail with
//! `NumericalLimit`. These are conservative f64 predicates, not exact arithmetic.

use crate::curve_ops::{ParameterInterval, interval_length, reversed, split, sum_length_estimates};
use crate::{Curve, GeometryError, LengthEstimate, Point2, Result, Tolerance, Winding};
use std::f64::consts::FRAC_PI_2;

mod containment;
pub use containment::validate_curve_chain_in_region;

const WORK_LIMIT: usize = 262_144;

#[derive(Debug, Clone, PartialEq)]
pub struct DirectedCurve {
    pub curve: Curve,
    pub reversed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveLoop {
    pub curves: Vec<DirectedCurve>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopReport {
    /// Signed Green integral: positive for CCW and negative for CW.
    pub area_m2: f64,
    pub length: LengthEstimate,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveTopologyTolerance {
    pub positional_m: f64,
    /// Total loop arclength interval half-width, not a per-curve allowance.
    pub length_m: f64,
    pub max_depth: u32,
}

/// Classification relative to a valid region and its explicit positional band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointLocation {
    /// Inside the outer loop, outside every hole, and clear of all boundary bands.
    Inside,
    /// Outside the outer loop or inside a hole, clear of all boundary bands.
    Outside,
    /// Certified within `positional_m` of at least one authored boundary curve.
    Boundary,
}

#[derive(Clone)]
struct Span {
    curve: Curve,
    depth: u32,
}

struct Budget {
    remaining: usize,
}
impl Budget {
    fn spend(&mut self, operation: &'static str, requested: f64, achievable: f64) -> Result<()> {
        if self.remaining == 0 {
            return Err(limit(operation, requested, achievable));
        }
        self.remaining -= 1;
        Ok(())
    }
}

fn limit(operation: &'static str, requested: f64, achievable: f64) -> GeometryError {
    GeometryError::NumericalLimit {
        operation,
        requested,
        achievable,
    }
}

fn validate_limits(positional_m: f64, length_m: f64, max_depth: u32) -> Result<()> {
    if !positional_m.is_finite()
        || positional_m <= 0.0
        || !length_m.is_finite()
        || length_m <= 0.0
        || max_depth > 64
    {
        return Err(GeometryError::InvalidTolerance {
            context: "curve topology needs positive finite metre tolerances and depth at most 64",
        });
    }
    Ok(())
}

fn directed_curves(boundary: &CurveLoop) -> Result<Vec<Curve>> {
    if boundary.curves.is_empty() {
        return Err(GeometryError::DegenerateLoop { loop_index: 0 });
    }
    if boundary.curves.len() > WORK_LIMIT {
        return Err(limit(
            "curve loop size",
            WORK_LIMIT as f64,
            boundary.curves.len() as f64,
        ));
    }
    boundary
        .curves
        .iter()
        .map(|directed| {
            directed.curve.validate()?;
            if directed.reversed {
                reversed(&directed.curve)
            } else {
                Ok(directed.curve.clone())
            }
        })
        .collect()
}

fn coordinate_guard(curves: &[Curve]) -> Result<f64> {
    let mut scale: f64 = 1.0;
    for curve in curves {
        match curve {
            Curve::Line { start, end } => {
                for p in [start, end] {
                    scale = scale.max(p.x.abs()).max(p.y.abs());
                }
            }
            Curve::Cubic {
                start,
                control1,
                control2,
                end,
            } => {
                for p in [start, control1, control2, end] {
                    scale = scale.max(p.x.abs()).max(p.y.abs());
                }
            }
            Curve::CircularArc {
                center,
                radius,
                start_angle,
                ..
            } => {
                // Trigonometric argument reduction also contributes positional uncertainty.
                scale = scale
                    .max(center.x.abs() + radius)
                    .max(center.y.abs() + radius)
                    .max(radius * start_angle.abs());
            }
        }
    }
    let guard = 64.0 * f64::EPSILON * scale;
    if !guard.is_finite() {
        return Err(GeometryError::NonFinite {
            context: "curve loop coordinate scale",
        });
    }
    Ok(guard)
}

fn check_closure(curves: &[Curve], positional_m: f64, guard: f64) -> Result<()> {
    for (i, curve) in curves.iter().enumerate() {
        let gap = curve
            .evaluate(1.0)?
            .distance_to(curves[(i + 1) % curves.len()].evaluate(0.0)?);
        if gap > positional_m {
            return Err(GeometryError::DegenerateLoop { loop_index: 0 });
        }
        // A user-sized gap needs an authored connector or source repair. Only
        // endpoint differences consistent with f64 evaluation are coincident.
        if gap > guard {
            return Err(limit("curve loop endpoint gap", guard, gap));
        }
    }
    Ok(())
}

pub fn validate_curve_loop(
    boundary: &CurveLoop,
    expected: Winding,
    tolerance: CurveTopologyTolerance,
) -> Result<LoopReport> {
    validate_limits(
        tolerance.positional_m,
        tolerance.length_m,
        tolerance.max_depth,
    )?;
    let curves = directed_curves(boundary)?;
    let guard = coordinate_guard(&curves)?;
    if guard > tolerance.positional_m / 16.0 {
        return Err(limit(
            "curve loop coordinate precision",
            tolerance.positional_m / 16.0,
            guard,
        ));
    }
    check_closure(&curves, tolerance.positional_m, guard)?;
    let mut budget = Budget {
        remaining: WORK_LIMIT,
    };
    let mut spans = Vec::new();
    for curve in &curves {
        injective_spans(
            Span {
                curve: curve.clone(),
                depth: 0,
            },
            tolerance,
            guard,
            &mut budget,
            &mut spans,
        )?;
    }
    // A two-curve loop has two common endpoints. Give every pair at most one
    // incident endpoint, so the separation proof has an unambiguous exception.
    while spans.len() < 3 {
        let index = spans
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| chord_length(&a.curve).total_cmp(&chord_length(&b.curve)))
            .unwrap()
            .0;
        let span = spans.remove(index);
        let (a, b) = split_span(&span, tolerance, chord_length(&span.curve))?;
        spans.insert(index, b);
        spans.insert(index, a);
    }
    for i in 0..spans.len() {
        for j in i + 1..spans.len() {
            if i == 0 && j == spans.len() - 1 {
                prove_pair(&spans[j], &spans[i], true, tolerance, guard, &mut budget)?;
            } else {
                prove_pair(
                    &spans[i],
                    &spans[j],
                    j == i + 1,
                    tolerance,
                    guard,
                    &mut budget,
                )?;
            }
        }
    }
    let origin = curves[0].evaluate(0.0)?;
    let mut area = 0.0;
    let mut area_magnitude = 0.0;
    let mut lengths = Vec::with_capacity(curves.len());
    // The aggregate is checked again after outward-rounded addition. An
    // exhausted rounding budget rejects instead of returning a wider certificate.
    let per_curve_error = tolerance.length_m / curves.len() as f64;
    for (i, curve) in curves.iter().enumerate() {
        let contribution = signed_curve_area(curve, origin)?;
        area += contribution;
        area_magnitude += contribution.abs();
        // Closes only evaluation-roundoff differences; authored gaps rejected above.
        area += (curve.evaluate(1.0)? - origin)
            .cross(curves[(i + 1) % curves.len()].evaluate(0.0)? - origin)
            * 0.5;
        let estimate = interval_length(
            curve,
            ParameterInterval {
                start: 0.0,
                end: 1.0,
            },
            per_curve_error,
            tolerance.max_depth,
        )?;
        lengths.push(estimate);
    }
    let length = sum_length_estimates(&lengths)?;
    if !area.is_finite() || !length.value.is_finite() || !length.error_bound.is_finite() {
        return Err(GeometryError::NonFinite {
            context: "curve loop measure",
        });
    }
    if length.error_bound > tolerance.length_m {
        return Err(limit(
            "curve loop length accumulation",
            tolerance.length_m,
            length.error_bound,
        ));
    }
    let area_guard = tolerance.positional_m * length.value + 64.0 * f64::EPSILON * area_magnitude;
    if area.abs() <= area_guard {
        return Err(GeometryError::DegenerateLoop { loop_index: 0 });
    }
    let actual = if area > 0.0 {
        Winding::CounterClockwise
    } else {
        Winding::Clockwise
    };
    if actual != expected {
        return Err(GeometryError::WrongWinding {
            loop_index: 0,
            expected,
            actual,
        });
    }
    Ok(LoopReport {
        area_m2: area,
        length,
    })
}

/// Validates a CCW outer boundary and CW holes. Returns the outer report first.
/// Curved inter-loop separation and containment are certified independently of
/// display tessellation. Hole indices in errors are zero-based within `holes`.
pub fn validate_curve_region(
    outer: &CurveLoop,
    holes: &[CurveLoop],
    tolerance: CurveTopologyTolerance,
) -> Result<Vec<LoopReport>> {
    validate_limits(
        tolerance.positional_m,
        tolerance.length_m,
        tolerance.max_depth,
    )?;
    let count = holes.iter().try_fold(outer.curves.len(), |sum, hole| {
        sum.checked_add(hole.curves.len())
    });
    if count.is_none_or(|count| count > WORK_LIMIT) {
        return Err(limit(
            "curve region size",
            WORK_LIMIT as f64,
            count.unwrap_or(usize::MAX) as f64,
        ));
    }
    let boundaries: Vec<_> = std::iter::once(outer).chain(holes.iter()).collect();
    let mut reports = Vec::with_capacity(boundaries.len());
    let mut source = Vec::with_capacity(boundaries.len());
    for (index, boundary) in boundaries.iter().enumerate() {
        let expected = if index == 0 {
            Winding::CounterClockwise
        } else {
            Winding::Clockwise
        };
        reports.push(validate_curve_loop(boundary, expected, tolerance).map_err(
            |error| match error {
                GeometryError::DegenerateLoop { .. } => {
                    GeometryError::DegenerateLoop { loop_index: index }
                }
                GeometryError::SelfIntersection { .. } => {
                    GeometryError::SelfIntersection { loop_index: index }
                }
                GeometryError::WrongWinding {
                    expected, actual, ..
                } => GeometryError::WrongWinding {
                    loop_index: index,
                    expected,
                    actual,
                },
                other => other,
            },
        )?);
        source.push(directed_curves(boundary)?);
    }
    let guard = source
        .iter()
        .map(|curves| coordinate_guard(curves))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .fold(0.0, f64::max);
    let mut budget = Budget {
        remaining: WORK_LIMIT,
    };
    let mut loops = Vec::with_capacity(source.len());
    for curves in &source {
        let mut spans = Vec::new();
        for curve in curves {
            injective_spans(
                Span {
                    curve: curve.clone(),
                    depth: 0,
                },
                tolerance,
                guard,
                &mut budget,
                &mut spans,
            )?;
        }
        loops.push(spans);
    }
    for i in 0..loops.len() {
        for j in i + 1..loops.len() {
            for a in &loops[i] {
                for b in &loops[j] {
                    prove_pair(a, b, false, tolerance, guard, &mut budget).map_err(|error| {
                        if matches!(error, GeometryError::SelfIntersection { .. }) {
                            if i == 0 {
                                GeometryError::LoopIntersection {
                                    first_loop: 0,
                                    second_loop: j,
                                }
                            } else {
                                GeometryError::OverlappingHoles {
                                    first_hole: i - 1,
                                    second_hole: j - 1,
                                }
                            }
                        } else {
                            error
                        }
                    })?;
                }
            }
        }
    }
    for i in 1..source.len() {
        let point = source[i][0].evaluate(0.0)?;
        if !contains_point(&loops[0], point, tolerance, guard, &mut budget)? {
            return Err(GeometryError::HoleOutside { hole_index: i - 1 });
        }
        for j in 1..i {
            if contains_point(&loops[j], point, tolerance, guard, &mut budget)?
                || contains_point(
                    &loops[i],
                    source[j][0].evaluate(0.0)?,
                    tolerance,
                    guard,
                    &mut budget,
                )?
            {
                return Err(GeometryError::OverlappingHoles {
                    first_hole: j - 1,
                    second_hole: i - 1,
                });
            }
        }
    }
    Ok(reports)
}

/// Classifies a finite point against the complete validated curve region.
///
/// `Boundary` certifies contact with the caller's positional band; it never means
/// "possibly on a boundary". An unresolved band threshold, work/depth exhaustion,
/// or inadequate coordinate precision returns an error. Inside/outside use the
/// same refined winding proof as region containment, after certifying clearance
/// from every outer and hole curve. No display polygon or probe loop is created.
pub fn classify_point_in_region(
    outer: &CurveLoop,
    holes: &[CurveLoop],
    point: Point2,
    tolerance: CurveTopologyTolerance,
) -> Result<PointLocation> {
    point.validate()?;
    validate_curve_region(outer, holes, tolerance)?;
    let source = std::iter::once(outer)
        .chain(holes.iter())
        .map(directed_curves)
        .collect::<Result<Vec<_>>>()?;
    let mut guard = 64.0 * f64::EPSILON * point.x.abs().max(point.y.abs()).max(1.0);
    for curves in &source {
        guard = guard.max(coordinate_guard(curves)?);
    }
    if guard > tolerance.positional_m / 16.0 {
        return Err(limit(
            "point classification coordinate precision",
            tolerance.positional_m / 16.0,
            guard,
        ));
    }
    let mut budget = Budget {
        remaining: WORK_LIMIT,
    };
    let mut loops = Vec::with_capacity(source.len());
    for curves in source {
        let mut spans = Vec::new();
        for curve in curves {
            injective_spans(
                Span { curve, depth: 0 },
                tolerance,
                guard,
                &mut budget,
                &mut spans,
            )?;
        }
        loops.push(spans);
    }
    let mut unresolved = None;
    for span in loops.iter().flatten() {
        match point_in_boundary_band(span, point, tolerance, guard, &mut budget) {
            Ok(true) => return Ok(PointLocation::Boundary),
            Ok(false) => {}
            Err(error) => {
                // A later curve may still supply a contact certificate. Without
                // one, every earlier uncertainty must prevent Inside/Outside.
                if unresolved.is_none() {
                    unresolved = Some(error);
                }
            }
        }
    }
    if let Some(error) = unresolved {
        return Err(error);
    }
    if !contains_point(&loops[0], point, tolerance, guard, &mut budget)? {
        return Ok(PointLocation::Outside);
    }
    for hole in loops.iter().skip(1) {
        if contains_point(hole, point, tolerance, guard, &mut budget)? {
            return Ok(PointLocation::Outside);
        }
    }
    Ok(PointLocation::Inside)
}

fn point_in_boundary_band(
    span: &Span,
    point: Point2,
    tolerance: CurveTopologyTolerance,
    guard: f64,
    budget: &mut Budget,
) -> Result<bool> {
    budget.spend(
        "point classification work",
        tolerance.positional_m,
        chord_length(&span.curve),
    )?;
    let (start, end, error) = envelope(&span.curve, guard)?;
    let endpoint_distance = point.distance_to(start).min(point.distance_to(end));
    if !endpoint_distance.is_finite() {
        return Err(GeometryError::NonFinite {
            context: "point classification endpoint distance",
        });
    }
    if endpoint_distance + guard <= tolerance.positional_m {
        return Ok(true);
    }
    let direction = end - start;
    // Do not let a finite projection overflow, clamp to an endpoint and then
    // accidentally certify an overestimated clearance from the whole curve.
    if !direction.dot(direction).is_finite() || !(point - start).dot(direction).is_finite() {
        return Err(GeometryError::NonFinite {
            context: "point classification projection intermediate",
        });
    }
    let distance = point_segment_distance(point, start, end);
    if !distance.is_finite() {
        return Err(GeometryError::NonFinite {
            context: "point classification chord distance",
        });
    }
    let uncertainty = error + guard;
    if distance + uncertainty <= tolerance.positional_m {
        return Ok(true);
    }
    if distance - uncertainty > tolerance.positional_m {
        return Ok(false);
    }
    if span.depth >= tolerance.max_depth {
        return Err(limit(
            "point classification at clearance threshold",
            (distance - tolerance.positional_m).abs(),
            uncertainty,
        ));
    }
    let (a, b) = split_span(span, tolerance, uncertainty)?;
    let left = point_in_boundary_band(&a, point, tolerance, guard, budget);
    if matches!(left, Ok(true)) {
        return Ok(true);
    }
    let right = point_in_boundary_band(&b, point, tolerance, guard, budget);
    if matches!(right, Ok(true)) {
        return Ok(true);
    }
    left?;
    right
}

fn contains_point(
    spans: &[Span],
    point: Point2,
    tolerance: CurveTopologyTolerance,
    guard: f64,
    budget: &mut Budget,
) -> Result<bool> {
    let mut angle = 0.0;
    for span in spans {
        angle += point_angle(span, point, tolerance, guard, budget)?;
    }
    // The homotopy excludes the query from every swept curve/chord capsule, so
    // this winding number is shared by the authored loop and the approximation.
    let turns = angle / std::f64::consts::TAU;
    let nearest = turns.round();
    if (turns - nearest).abs() > 1e-8 {
        return Err(limit(
            "curve region winding precision",
            1e-8,
            (turns - nearest).abs(),
        ));
    }
    Ok(nearest.abs() >= 1.0)
}

fn point_angle(
    span: &Span,
    point: Point2,
    tolerance: CurveTopologyTolerance,
    guard: f64,
    budget: &mut Budget,
) -> Result<f64> {
    budget.spend(
        "curve region containment work",
        tolerance.positional_m,
        chord_length(&span.curve),
    )?;
    let (start, end, error) = envelope(&span.curve, guard)?;
    if point_segment_distance(point, start, end) - guard > error {
        let a = start - point;
        let b = end - point;
        let angle = a.cross(b).atan2(a.dot(b));
        if !angle.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "curve region winding",
            });
        }
        return Ok(angle);
    }
    let (a, b) = split_span(span, tolerance, error)?;
    Ok(point_angle(&a, point, tolerance, guard, budget)?
        + point_angle(&b, point, tolerance, guard, budget)?)
}

fn split_span(
    span: &Span,
    tolerance: CurveTopologyTolerance,
    achievable: f64,
) -> Result<(Span, Span)> {
    if span.depth >= tolerance.max_depth {
        return Err(limit(
            "curve loop topology",
            tolerance.positional_m,
            achievable,
        ));
    }
    let (left, right) = split(&span.curve, 0.5)?;
    Ok((
        Span {
            curve: left,
            depth: span.depth + 1,
        },
        Span {
            curve: right,
            depth: span.depth + 1,
        },
    ))
}

fn injective_spans(
    span: Span,
    tolerance: CurveTopologyTolerance,
    guard: f64,
    budget: &mut Budget,
    output: &mut Vec<Span>,
) -> Result<()> {
    budget.spend(
        "curve loop subdivision work",
        tolerance.positional_m,
        chord_length(&span.curve),
    )?;
    if monotone_projection(&span.curve, guard)? {
        output.push(span);
        return Ok(());
    }
    let (a, b) = split_span(&span, tolerance, chord_length(&span.curve))?;
    injective_spans(a, tolerance, guard, budget, output)?;
    injective_spans(b, tolerance, guard, budget, output)
}

fn monotone_projection(curve: &Curve, guard: f64) -> Result<bool> {
    Ok(match curve {
        Curve::Line { start, end } => {
            if start.distance_to(*end) <= guard {
                return Err(GeometryError::DegenerateCurve);
            }
            true
        }
        Curve::CircularArc { sweep_angle, .. } => sweep_angle.abs() <= FRAC_PI_2,
        Curve::Cubic {
            start,
            control1,
            control2,
            end,
        } => {
            let direction = *end - *start;
            if direction.norm() <= guard {
                return Ok(false);
            }
            let edges = [*control1 - *start, *control2 - *control1, *end - *control2];
            // Derivative Bernstein coefficients nonnegative on one projection
            // imply strict monotonicity inside (0,1), unless all are zero.
            edges.into_iter().all(|edge| {
                let x = edge.x * direction.x;
                let y = edge.y * direction.y;
                let round = 8.0 * f64::EPSILON * (x.abs() + y.abs());
                x + y >= round
            })
        }
    })
}

fn chord_length(curve: &Curve) -> f64 {
    // Callers have already validated source curves.
    curve
        .evaluate(0.0)
        .unwrap()
        .distance_to(curve.evaluate(1.0).unwrap())
}

/// Positive-weight rational quadratic hull for an arc of at most a quarter turn.
fn hull(curve: &Curve) -> Result<Vec<Point2>> {
    Ok(match *curve {
        Curve::Line { start, end } => vec![start, end],
        Curve::Cubic {
            start,
            control1,
            control2,
            end,
        } => vec![start, control1, control2, end],
        Curve::CircularArc {
            center,
            radius,
            start_angle,
            sweep_angle,
        } => {
            let middle = start_angle + sweep_angle * 0.5;
            let distance = radius / (sweep_angle * 0.5).cos();
            vec![
                curve.evaluate(0.0)?,
                Point2::new(
                    center.x + distance * middle.cos(),
                    center.y + distance * middle.sin(),
                )?,
                curve.evaluate(1.0)?,
            ]
        }
    })
}

fn point_segment_distance(point: Point2, start: Point2, end: Point2) -> f64 {
    let direction = end - start;
    let denominator = direction.dot(direction);
    if denominator == 0.0 {
        return point.distance_to(start);
    }
    let t = ((point - start).dot(direction) / denominator).clamp(0.0, 1.0);
    point.distance_to(start + direction * t)
}

fn envelope(curve: &Curve, guard: f64) -> Result<(Point2, Point2, f64)> {
    let points = hull(curve)?;
    let start = points[0];
    let end = *points.last().unwrap();
    let mut deviation: f64 = 0.0;
    for point in points {
        let distance = point_segment_distance(point, start, end);
        if !distance.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "curve hull distance intermediate",
            });
        }
        deviation = deviation.max(distance);
    }
    Ok((start, end, deviation + guard))
}

fn segment_distance(a: Point2, b: Point2, c: Point2, d: Point2, guard: f64) -> Result<f64> {
    let distances = [
        point_segment_distance(a, c, d),
        point_segment_distance(b, c, d),
        point_segment_distance(c, a, b),
        point_segment_distance(d, a, b),
    ];
    if distances.iter().any(|distance| !distance.is_finite()) {
        return Err(GeometryError::NonFinite {
            context: "curve pair distance intermediate",
        });
    }
    if crate::segment_intersection(a, b, c, d, Tolerance::new(guard, 0.0, 0)?)?.is_some() {
        return Ok(0.0);
    }
    Ok(distances.into_iter().fold(f64::INFINITY, f64::min))
}

fn incident_hulls_separate(a: &Curve, b: &Curve, positional_m: f64, guard: f64) -> Result<bool> {
    let left = hull(a)?;
    let right = hull(b)?;
    let join_a = *left.last().unwrap();
    let join_b = right[0];
    let away_a = left[0] - join_a;
    let away_b = *right.last().unwrap() - join_b;
    if away_a.norm() <= guard || away_b.norm() <= guard {
        return Ok(false);
    }
    let normal = away_b * (1.0 / away_b.norm()) - away_a * (1.0 / away_a.norm());
    if normal.norm() <= 64.0 * f64::EPSILON {
        return Ok(false);
    }
    let normal = normal * (1.0 / normal.norm());
    // With slightly different floating endpoints, parallel separating planes
    // alone can hide a distant shallow crossing. Cones confine their possible
    // overlap to the declared junction neighborhood: gap / cone_slope < pos/8.
    let cone_slope = 8.0 * guard / positional_m;
    let left_separates = left[..left.len() - 1].iter().all(|point| {
        let vector = *point - join_a;
        *point == join_a || vector.dot(normal) < -guard.max(cone_slope * vector.norm())
    });
    let right_separates = right[1..].iter().all(|point| {
        let vector = *point - join_b;
        *point == join_b || vector.dot(normal) > guard.max(cone_slope * vector.norm())
    });
    Ok(left_separates && right_separates)
}

fn prove_pair(
    a: &Span,
    b: &Span,
    incident: bool,
    tolerance: CurveTopologyTolerance,
    guard: f64,
    budget: &mut Budget,
) -> Result<()> {
    budget.spend(
        "curve loop pair work",
        tolerance.positional_m,
        chord_length(&a.curve).max(chord_length(&b.curve)),
    )?;
    if incident && incident_hulls_separate(&a.curve, &b.curve, tolerance.positional_m, guard)? {
        return Ok(());
    }
    let (a0, a1, error_a) = envelope(&a.curve, guard)?;
    let (b0, b1, error_b) = envelope(&b.curve, guard)?;
    let distance = segment_distance(a0, a1, b0, b1, guard)?;
    if !incident {
        let endpoint_distance = a0
            .distance_to(b0)
            .min(a0.distance_to(b1))
            .min(a1.distance_to(b0))
            .min(a1.distance_to(b1));
        if endpoint_distance + guard <= tolerance.positional_m
            || distance + error_a + error_b + guard <= tolerance.positional_m
        {
            return Err(GeometryError::SelfIntersection { loop_index: 0 });
        }
        if distance - error_a - error_b - guard > tolerance.positional_m {
            return Ok(());
        }
    }
    let score_a = error_a.max(if incident { a0.distance_to(a1) } else { 0.0 });
    let score_b = error_b.max(if incident { b0.distance_to(b1) } else { 0.0 });
    if score_a >= score_b {
        let (left, right) = split_span(a, tolerance, score_a)?;
        prove_pair(&left, b, false, tolerance, guard, budget)?;
        prove_pair(&right, b, incident, tolerance, guard, budget)
    } else {
        let (left, right) = split_span(b, tolerance, score_b)?;
        prove_pair(a, &left, incident, tolerance, guard, budget)?;
        prove_pair(a, &right, false, tolerance, guard, budget)
    }
}

fn signed_curve_area(curve: &Curve, origin: Point2) -> Result<f64> {
    Ok(match *curve {
        Curve::Line { start, end } => (start - origin).cross(end - origin) * 0.5,
        Curve::CircularArc {
            center,
            radius,
            sweep_angle,
            ..
        } => {
            ((center - origin).cross(curve.evaluate(1.0)? - curve.evaluate(0.0)?)
                + radius * radius * sweep_angle)
                * 0.5
        }
        Curve::Cubic {
            start,
            control1,
            control2,
            end,
        } => {
            let p0 = start - origin;
            let p1 = control1 - origin;
            let p2 = control2 - origin;
            let p3 = end - origin;
            let coefficients = [
                p0,
                (p1 - p0) * 3.0,
                (p0 - p1 * 2.0 + p2) * 3.0,
                p3 - p0 + (p1 - p2) * 3.0,
            ];
            let mut integral = 0.0;
            for (i, a) in coefficients.iter().enumerate() {
                for (j, b) in coefficients.iter().enumerate().skip(1) {
                    integral += a.cross(*b) * j as f64 / (i + j) as f64;
                }
            }
            integral * 0.5
        }
    })
}

/// Returns an open vertex list (the first vertex is not repeated at the end).
/// This is a display approximation, not a topology or manufacturing certificate.
pub fn tessellate_loop(
    boundary: &CurveLoop,
    deviation_m: f64,
    max_depth: u32,
) -> Result<Vec<Point2>> {
    validate_limits(deviation_m, deviation_m, max_depth)?;
    let curves = directed_curves(boundary)?;
    let guard = coordinate_guard(&curves)?;
    if guard > deviation_m / 16.0 {
        return Err(limit(
            "curve loop display precision",
            deviation_m / 16.0,
            guard,
        ));
    }
    check_closure(&curves, deviation_m, guard)?;
    let mut output = vec![curves[0].evaluate(0.0)?];
    let mut budget = Budget {
        remaining: WORK_LIMIT,
    };
    let minimum_depth = match curves.len() {
        1 => 2,
        2 => 1,
        _ => 0,
    };
    for curve in curves {
        flatten_span(
            Span { curve, depth: 0 },
            deviation_m,
            minimum_depth,
            max_depth,
            guard,
            &mut budget,
            &mut output,
        )?;
    }
    output.pop();
    Ok(output)
}

fn flatten_span(
    span: Span,
    deviation_m: f64,
    minimum_depth: u32,
    max_depth: u32,
    guard: f64,
    budget: &mut Budget,
    output: &mut Vec<Point2>,
) -> Result<()> {
    budget.spend(
        "curve loop tessellation work",
        deviation_m,
        chord_length(&span.curve),
    )?;
    let small_arc = !matches!(span.curve, Curve::CircularArc { sweep_angle, .. } if sweep_angle.abs() > FRAC_PI_2);
    let error = if small_arc {
        envelope(&span.curve, guard)?.2
    } else {
        f64::MAX
    };
    if span.depth >= minimum_depth && small_arc && error + guard <= deviation_m {
        output.push(span.curve.evaluate(1.0)?);
        return Ok(());
    }
    if span.depth >= max_depth {
        return Err(limit("curve loop tessellation", deviation_m, error));
    }
    let (a, b) = split(&span.curve, 0.5)?;
    flatten_span(
        Span {
            curve: a,
            depth: span.depth + 1,
        },
        deviation_m,
        minimum_depth,
        max_depth,
        guard,
        budget,
        output,
    )?;
    flatten_span(
        Span {
            curve: b,
            depth: span.depth + 1,
        },
        deviation_m,
        minimum_depth,
        max_depth,
        guard,
        budget,
        output,
    )
}
