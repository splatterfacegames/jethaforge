//! Bounded right-normal offsets of directed, metre-based curve loops.
//!
//! Candidate loops are never silently repaired or culled. In particular, an
//! offset of a cubic is represented by certified line spans, not an exact cubic.
use crate::boundary::{
    CurveLoop, CurveTopologyTolerance, DirectedCurve, tessellate_loop, validate_curve_loop,
};
use crate::curve_ops::{
    LengthSearch, ParameterInterval, interval_length, parameter_at_length, reversed, trim,
};
use crate::{Curve, GeometryError, Point2, Result, Winding};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffsetKnot {
    pub source_m: f64,
    pub distance_m: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct OffsetProfile {
    pub knots: Vec<OffsetKnot>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OffsetJoin {
    Miter { limit: f64 },
    Bevel,
    Round,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffsetOptions {
    pub join: OffsetJoin,
    pub positional_m: f64,
    pub length_m: f64,
    pub max_depth: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetMappingKind {
    Offset,
    Join,
}
#[derive(Debug, Clone, PartialEq)]
pub struct OffsetCorrespondence {
    pub source_curve: usize,
    /// Parameter interval on the original input curve; reversed uses decrease.
    pub source_interval: ParameterInterval,
    pub output_loop: usize,
    pub output_curve: usize,
    pub kind: OffsetMappingKind,
}
#[derive(Debug, Clone, PartialEq)]
pub enum OffsetFinding {
    Collapsed {
        source_curve: usize,
    },
    SelfIntersection {
        output_loop: usize,
    },
    TopologyUnresolved {
        output_loop: usize,
        error: GeometryError,
    },
    MiterLimit {
        source_curve: usize,
    },
}
#[derive(Debug, Clone, PartialEq)]
pub struct OffsetResult {
    pub loops: Vec<CurveLoop>,
    pub correspondences: Vec<OffsetCorrespondence>,
    pub positional_error_m: f64,
    pub length_error_m: f64,
    pub findings: Vec<OffsetFinding>,
}
const WORK_LIMIT: usize = 131_072;
fn limit(operation: &'static str, requested: f64, achievable: f64) -> GeometryError {
    GeometryError::NumericalLimit {
        operation,
        requested,
        achievable,
    }
}
fn right(v: Point2) -> Point2 {
    Point2 { x: v.y, y: -v.x }
}
fn inflate(v: f64) -> f64 {
    v * (1. + 2048. * f64::EPSILON) + f64::MIN_POSITIVE
}
fn scale(curve: &Curve) -> Result<f64> {
    let b = curve.bounds()?;
    Ok(b.min.norm().max(b.max.norm()).max(1.))
}
pub(crate) fn arithmetic(curve: &Curve) -> Result<f64> {
    let mut bound = scale(curve)?;
    if let Curve::CircularArc {
        radius,
        start_angle,
        sweep_angle,
        ..
    } = *curve
    {
        bound += radius * (start_angle.abs() + sweep_angle.abs());
    }
    Ok(2048. * f64::EPSILON * bound)
}
fn interval(a: f64, b: f64) -> ParameterInterval {
    ParameterInterval { start: a, end: b }
}
pub(crate) fn derivatives(curve: &Curve, t: f64) -> (Point2, Point2) {
    match *curve {
        Curve::Line { start, end } => (end - start, Point2::origin()),
        Curve::CircularArc {
            radius,
            start_angle,
            sweep_angle,
            ..
        } => {
            let a = start_angle + t * sweep_angle;
            (
                Point2 {
                    x: -radius * a.sin() * sweep_angle,
                    y: radius * a.cos() * sweep_angle,
                },
                Point2 {
                    x: -radius * a.cos() * sweep_angle * sweep_angle,
                    y: -radius * a.sin() * sweep_angle * sweep_angle,
                },
            )
        }
        Curve::Cubic {
            start,
            control1,
            control2,
            end,
        } => {
            let u = 1. - t;
            (
                (control1 - start) * (3. * u * u)
                    + (control2 - control1) * (6. * u * t)
                    + (end - control2) * (3. * t * t),
                (control2 - control1 * 2. + start) * (6. * u)
                    + (end - control2 * 2. + control1) * (6. * t),
            )
        }
    }
}
fn normal(curve: &Curve, t: f64) -> Result<Point2> {
    let (v, _) = derivatives(curve, t);
    let speed = v.norm();
    if speed == 0. || !speed.is_finite() {
        return Err(GeometryError::DegenerateCurve);
    }
    Ok(right(v) * (1. / speed))
}
fn curvature_bound(curve: &Curve) -> Result<f64> {
    match *curve {
        Curve::Line { .. } => Ok(0.),
        Curve::CircularArc { radius, .. } => Ok(inflate(1. / radius)),
        Curve::Cubic {
            start,
            control1,
            control2,
            end,
        } => {
            let controls = [
                (control1 - start) * 3.,
                (control2 - control1) * 3.,
                (end - control2) * 3.,
            ];
            let (mid, _) = derivatives(curve, 0.5);
            let speed = mid.norm();
            if speed == 0. {
                return Err(limit("offset curvature certificate", 0., f64::INFINITY));
            }
            let axis = mid * (1. / speed);
            let round = arithmetic(curve)?;
            let low = controls
                .iter()
                .map(|p| p.dot(axis))
                .fold(f64::INFINITY, f64::min)
                - round;
            if low <= 0. {
                return Err(limit("offset curvature certificate", 0., f64::INFINITY));
            }
            let acceleration = inflate(
                ((controls[1] - controls[0]) * 2.)
                    .norm()
                    .max(((controls[2] - controls[1]) * 2.).norm())
                    + round,
            );
            Ok(inflate(acceleration / (low * low)))
        }
    }
}
fn length(curve: &Curve, error: f64, depth: u32) -> Result<crate::LengthEstimate> {
    interval_length(curve, interval(0., 1.), error, depth)
}
fn prefix(curve: &Curve, t: f64, error: f64, depth: u32) -> Result<crate::LengthEstimate> {
    if t == 0. {
        Ok(crate::LengthEstimate {
            value: 0.,
            error_bound: 0.,
        })
    } else {
        interval_length(curve, interval(0., t), error, depth)
    }
}

#[derive(Clone)]
struct Span {
    curve: Curve,
    source: usize,
    range: ParameterInterval,
    kind: OffsetMappingKind,
    endpoint_error: f64,
}
struct Certificate {
    maximum_position: f64,
    total_length: f64,
    work: usize,
}
struct CubicJet {
    first: [Point2; 3],
    second: [Point2; 2],
    third: Point2,
    first_error: f64,
    second_error: f64,
    third_error: f64,
}
impl CubicJet {
    fn new(curve: &Curve, a: f64, b: f64) -> Option<Self> {
        let Curve::Cubic {
            start: p0,
            control1: p1,
            control2: p2,
            end: p3,
        } = *curve
        else {
            return None;
        };
        let width = b - a;
        let q = [(p1 - p0) * 3., (p2 - p1) * 3., (p3 - p2) * 3.];
        let blossom = |u: f64, v: f64| {
            q[0] * ((1. - u) * (1. - v)) + q[1] * (u * (1. - v) + v * (1. - u)) + q[2] * (u * v)
        };
        let acceleration = [(q[1] - q[0]) * 2., (q[2] - q[1]) * 2.];
        let scale = [p0, p1, p2, p3].iter().map(|p| p.norm()).fold(1., f64::max);
        let guard = 2048. * f64::EPSILON * scale;
        Some(Self {
            first: [blossom(a, a), blossom(a, b), blossom(b, b)].map(|d| d * width),
            second: [a, b]
                .map(|t| (acceleration[0] * (1. - t) + acceleration[1] * t) * (width * width)),
            third: (q[2] - q[1] * 2. + q[0]) * (2. * width * width * width),
            first_error: inflate(guard * width),
            second_error: inflate(guard * width * width),
            third_error: inflate(guard * width * width * width),
        })
    }
    fn midpoint(&self) -> (Point2, Point2) {
        (
            (self.first[0] + self.first[1] * 2. + self.first[2]) * 0.25,
            (self.second[0] + self.second[1]) * 0.5,
        )
    }
}
struct ArcCell {
    start: f64,
    end: f64,
    source_m: f64,
    derivative: [Point2; 3],
    axis: Point2,
    chord: f64,
}
impl ArcCell {
    fn evaluate(&self, _curve: &Curve, t: f64) -> Result<f64> {
        let u = (t - self.start) / (self.end - self.start);
        let [a, b, c] = self.derivative;
        // Integrate the local quadratic hodograph. Every intermediate scales
        // with the cell width; subtracting world-space C(t)-C(start) would
        // introduce a fixed absolute uncertainty in every smaller cell.
        let displacement = a * u + (b - a) * (u * u) + (a - b * 2. + c) * (u * u * u / 3.);
        Ok(self.source_m + displacement.dot(self.axis))
    }
    fn parameter(&self, curve: &Curve, distance: f64) -> Result<f64> {
        let (mut a, mut b) = (self.start, self.end);
        for _ in 0..64 {
            let m = (a + b) * 0.5;
            if m == a || m == b {
                break;
            }
            if self.evaluate(curve, m)? < distance {
                a = m
            } else {
                b = m
            }
        }
        Ok((a + b) * 0.5)
    }
}
// The projected chord coordinate has derivative C'·axis <= |C'|. Its
// accumulated distance therefore underestimates true arclength monotonically;
// the summed control-polygon/chord deficits bound the error for EVERY prefix.
#[derive(Default)]
struct ArcMap {
    cells: Vec<ArcCell>,
    position: f64,
    error: f64,
    turn: f64,
    work: usize,
}
fn arc_cells(
    curve: &Curve,
    a: f64,
    b: f64,
    depth: u32,
    budget: f64,
    options: OffsetOptions,
    map: &mut ArcMap,
) -> Result<()> {
    map.work += 1;
    if map.work > WORK_LIMIT {
        return Err(limit(
            "offset arc-map work",
            WORK_LIMIT as f64,
            map.work as f64,
        ));
    }
    if let Some(jet) = CubicJet::new(curve, a, b) {
        let derivative = jet.first;
        let guard = jet.first_error;
        let displacement = (derivative[0] + derivative[1] + derivative[2]) * (1. / 3.);
        let chord_norm = displacement.norm();
        let upper = inflate(
            (derivative[0].norm() + derivative[1].norm() + derivative[2].norm()) / 3. + guard,
        );
        // Strictly contractive projection preserves the monotone arclength
        // deficit despite normalization rounding.
        let axis = displacement * (1. / (chord_norm + 4. * guard));
        let chord = displacement.dot(axis);
        let deficit = inflate((upper - chord).max(0.) + 4. * guard);
        if chord > guard {
            let low = derivative
                .iter()
                .map(|d| d.dot(axis))
                .fold(f64::INFINITY, f64::min)
                - guard;
            if low > 0. && deficit <= budget * (b - a) {
                map.cells.push(ArcCell {
                    start: a,
                    end: b,
                    source_m: map.position,
                    derivative,
                    axis,
                    chord,
                });
                map.position += chord;
                map.error = inflate(map.error + deficit + 2. * f64::EPSILON * map.position.abs());
                let acceleration =
                    jet.second[0].norm().max(jet.second[1].norm()) + jet.second_error;
                map.turn += inflate(acceleration / (low * low) * upper);
                return Ok(());
            }
        }
    }
    if depth >= options.max_depth {
        return Err(limit("offset arc-map subdivision", budget, f64::INFINITY));
    }
    let mid = (a + b) * 0.5;
    arc_cells(curve, a, mid, depth + 1, budget, options, map)?;
    arc_cells(curve, mid, b, depth + 1, budget, options, map)
}
struct Approximation<'a> {
    curve: &'a Curve,
    source: usize,
    knot: OffsetKnot,
    slope: f64,
    options: OffsetOptions,
    integration_error: f64,
    source_count: usize,
    arc_cell: Option<&'a ArcCell>,
}

// For a continuous polyline with endpoint perturbations bounded by E, the
// first variation of its length telescopes to the two endpoints and adjacent
// unit-tangent differences. The norm Hessian contributes at most
// (2E)^2/(2*(edge_length-2E)) per edge. Charging 2E independently to every
// increasingly short edge discards this correlation and prevents refinement.
fn polyline_rounding(spans: &[Span]) -> Result<f64> {
    if spans.is_empty() {
        return Ok(0.);
    }
    let error = spans.iter().map(|s| s.endpoint_error).fold(0., f64::max);
    let mut bound = 2. * error;
    let mut previous: Option<(Point2, Point2, f64)> = None;
    for span in spans {
        let Curve::Line { start, end } = span.curve else {
            return Err(GeometryError::DegenerateCurve);
        };
        let edge = end - start;
        let length = edge.norm();
        let guard = arithmetic(&span.curve)?;
        let margin = length - guard - 2. * error;
        if margin <= 0. {
            // Isolated short edges retain the direct endpoint bound.
            bound = inflate(bound + 4. * error);
            previous = None;
            continue;
        }
        let tangent = edge * (1. / length);
        let tangent_error = inflate(4. * guard / (length - guard));
        if let Some((last_end, last_tangent, last_error)) = previous {
            if last_end != start {
                return Err(limit(
                    "offset rounding chain continuity",
                    0.,
                    last_end.distance_to(start),
                ));
            }
            bound = inflate(
                bound + error * (tangent.distance_to(last_tangent) + tangent_error + last_error),
            );
        }
        bound = inflate(bound + 2. * error * error / margin);
        previous = Some((end, tangent, tangent_error));
    }
    if !bound.is_finite() {
        return Err(limit("offset rounding finite bound", 0., bound));
    }
    Ok(bound)
}

impl Approximation<'_> {
    fn point(&self, t: f64) -> Result<(Point2, f64, f64)> {
        let s = if self.slope == 0. {
            crate::LengthEstimate {
                value: 0.,
                error_bound: 0.,
            }
        } else if let Some(cell) = self.arc_cell {
            crate::LengthEstimate {
                value: cell.evaluate(self.curve, t)?,
                error_bound: 0.,
            }
        } else {
            prefix(
                self.curve,
                t,
                self.integration_error,
                self.options.max_depth,
            )?
        };
        let d = self.knot.distance_m + self.slope * (s.value - self.knot.source_m);
        let p = self.curve.evaluate(t)? + normal(self.curve, t)? * d;
        p.validate()?;
        let speed = derivatives(self.curve, t).0.norm();
        Ok((
            p,
            inflate(
                self.slope.abs() * s.error_bound
                    + arithmetic(self.curve)? * (1. + d.abs() / speed + self.slope.abs()),
            ),
            d,
        ))
    }
    // Bounds on the second derivative of Q(u)=C(u)+d(s(u))*N(u), u in [0,1].
    // Cubic derivative controls enclose C'; a positive projection certifies its
    // speed lower bound. No sampled flatness or sampled length is used as proof.
    fn second_bound(
        &self,
        curve: &Curve,
        dmax: f64,
        jet: Option<&CubicJet>,
    ) -> Result<Option<f64>> {
        let k = self.slope.abs();
        match *curve {
            Curve::Line { .. } => Ok(Some(0.)),
            Curve::CircularArc {
                radius,
                sweep_angle,
                ..
            } => Ok(Some(inflate(
                (radius + dmax + 2. * k * radius) * sweep_angle * sweep_angle,
            ))),
            Curve::Cubic { .. } => {
                let jet = jet.unwrap();
                let controls = jet.first;
                let (mid, _) = jet.midpoint();
                let speed = mid.norm();
                if speed == 0. {
                    return Ok(None);
                }
                let axis = mid * (1. / speed);
                let round = 4. * jet.first_error;
                let low = controls
                    .iter()
                    .map(|p| p.dot(axis))
                    .fold(f64::INFINITY, f64::min)
                    - round;
                if low <= 0. {
                    return Ok(None);
                }
                let high = inflate(controls.iter().map(|p| p.norm()).fold(0., f64::max) + round);
                let acceleration =
                    inflate(jet.second[0].norm().max(jet.second[1].norm()) + 4. * jet.second_error);
                let jerk = inflate(jet.third.norm() + 4. * jet.third_error);
                let first_normal = 2. * acceleration / low;
                let second_normal =
                    2. * jerk / low + 6. * acceleration * acceleration / (low * low);
                Ok(Some(inflate(
                    acceleration * (1. + k) + 2. * k * high * first_normal + dmax * second_normal,
                )))
            }
        }
    }
    fn generate(
        &self,
        a: f64,
        b: f64,
        depth: u32,
        out: &mut Vec<Span>,
        certificate: &mut Certificate,
    ) -> Result<()> {
        let start = out.len();
        self.subdivide(a, b, depth, out, certificate)?;
        certificate.total_length += polyline_rounding(&out[start..])?;
        Ok(())
    }
    fn subdivide(
        &self,
        a: f64,
        b: f64,
        depth: u32,
        out: &mut Vec<Span>,
        certificate: &mut Certificate,
    ) -> Result<()> {
        certificate.work += 1;
        if certificate.work > WORK_LIMIT {
            return Err(limit(
                "offset work budget",
                WORK_LIMIT as f64,
                certificate.work as f64,
            ));
        }
        let piece = trim(self.curve, interval(a, b))?;
        let jet = CubicJet::new(self.curve, a, b);
        let (pa, ea, da) = self.point(a)?;
        let (pb, eb, db) = self.point(b)?;
        let dmax = da.abs().max(db.abs()) + ea + eb;
        let round = arithmetic(self.curve)?;
        let second_bound = self.second_bound(&piece, dmax, jet.as_ref())?;
        if let Some(second) = second_bound {
            let mid = (a + b) * 0.5;
            let (_, _, dm) = self.point(mid)?;
            let (v, acceleration) = jet
                .as_ref()
                .map_or_else(|| derivatives(&piece, 0.5), CubicJet::midpoint);
            let speed = v.norm();
            if speed > 0. {
                let tangent = v * (1. / speed);
                let tangent_prime =
                    (acceleration - tangent * tangent.dot(acceleration)) * (1. / speed);
                let source_speed = if let Some(cell) = self.arc_cell {
                    v.dot(cell.axis)
                } else {
                    speed
                };
                let qprime =
                    v + right(tangent) * (self.slope * source_speed) + right(tangent_prime) * dm;
                let speed_lower = qprime.norm() - second * 0.5 - round;
                let position = inflate(second / 8. + ea.max(eb) + round);
                // L-chord <= integral |Q' - projection_on_mid_tangent|. With
                // positive mid-tangent projection this is <= M2^2/(24*speed_lower).
                let length_error = if second == 0. {
                    0.
                } else if speed_lower > 0. {
                    inflate(second * second / (24. * speed_lower))
                } else {
                    f64::INFINITY
                };
                let budget = self.options.length_m * 0.45 * (b - a) / self.source_count as f64;
                if position <= self.options.positional_m * 0.45 && length_error <= budget {
                    out.push(Span {
                        curve: Curve::line(pa, pb),
                        source: self.source,
                        range: interval(a, b),
                        kind: OffsetMappingKind::Offset,
                        endpoint_error: ea.max(eb),
                    });
                    certificate.maximum_position = certificate.maximum_position.max(position);
                    certificate.total_length += length_error;
                    return Ok(());
                }
            }
        }
        if depth >= self.options.max_depth {
            return Err(limit(
                "offset derivative/subdivision certificate",
                self.options.positional_m,
                f64::INFINITY,
            ));
        }
        let mid = (a + b) * 0.5;
        if mid == a || mid == b {
            return Err(limit(
                "offset parameter roundoff",
                self.options.positional_m,
                f64::INFINITY,
            ));
        }
        self.subdivide(a, mid, depth + 1, out, certificate)?;
        self.subdivide(mid, b, depth + 1, out, certificate)
    }
}

fn join_span(curve: Curve, source: usize) -> Span {
    Span {
        curve,
        source,
        range: interval(1., 1.),
        kind: OffsetMappingKind::Join,
        endpoint_error: 0.,
    }
}
fn intersect_lines(a: Point2, va: Point2, b: Point2, vb: Point2) -> Option<(Point2, f64, f64)> {
    let determinant = va.cross(vb);
    if determinant.abs() <= 1024. * f64::EPSILON * va.norm() * vb.norm() {
        return None;
    }
    let alpha = (b - a).cross(vb) / determinant;
    let beta = (b - a).cross(va) / determinant;
    let point = a + va * alpha;
    if !point.x.is_finite() || !point.y.is_finite() {
        None
    } else {
        Some((point, alpha, beta))
    }
}
pub(crate) fn endpoint_profile(
    curve: &Curve,
    profile: &OffsetProfile,
    end: bool,
    options: OffsetOptions,
) -> Result<(f64, f64, f64)> {
    let n = profile.knots.len();
    let (first, last) = if end {
        (profile.knots[n - 2], profile.knots[n - 1])
    } else {
        (profile.knots[0], profile.knots[1])
    };
    let slope = (last.distance_m - first.distance_m) / (last.source_m - first.source_m);
    let mut distance = if end {
        last.distance_m
    } else {
        first.distance_m
    };
    let mut distance_error = 0.;
    if end && slope != 0. {
        let estimate = length(curve, options.length_m / 64., options.max_depth)?;
        distance += slope * (estimate.value - last.source_m);
        distance_error = inflate(
            slope.abs() * estimate.error_bound
                + 32.
                    * f64::EPSILON
                    * (last.distance_m.abs()
                        + slope.abs() * (estimate.value.abs() + last.source_m.abs())),
        );
    }
    Ok((distance, distance_error, slope))
}
pub(crate) fn endpoint_tangent(
    curve: &Curve,
    profile: &OffsetProfile,
    end: bool,
    options: OffsetOptions,
) -> Result<(Point2, f64)> {
    let (distance, distance_error, slope) = endpoint_profile(curve, profile, end, options)?;
    let (v, a) = derivatives(curve, if end { 1. } else { 0. });
    let speed = v.norm();
    let guard = arithmetic(curve)?;
    if speed <= guard {
        return Err(limit(
            "offset endpoint tangent",
            options.positional_m,
            f64::INFINITY,
        ));
    }
    let tangent = v * (1. / speed);
    let tangent_prime = (a - tangent * tangent.dot(a)) * (1. / speed);
    let direction = v + right(tangent) * (slope * speed) + right(tangent_prime) * distance;
    let error = inflate(
        guard * 32. * (1. + slope.abs() + distance.abs() * (1. + a.norm() / speed) / speed)
            + tangent_prime.norm() * distance_error,
    );
    if direction.norm() <= error {
        return Err(limit(
            "offset endpoint tangent",
            options.positional_m,
            f64::INFINITY,
        ));
    }
    Ok((direction, inflate(2. * error / (direction.norm() - error))))
}
fn join_groups(
    groups: &mut [Vec<Span>],
    curves: &[Curve],
    profiles: &[OffsetProfile],
    options: OffsetOptions,
    findings: &mut Vec<OffsetFinding>,
    certificate: &mut Certificate,
) -> Result<Vec<Vec<Span>>> {
    let n = groups.len();
    let mut joins = vec![vec![]; n];
    for i in 0..n {
        if groups[i].is_empty() {
            continue;
        }
        let next = (1..=n)
            .map(|step| (i + step) % n)
            .find(|j| !groups[*j].is_empty())
            .unwrap();
        let last = groups[i].last().unwrap().clone();
        let first = groups[next][0].clone();
        let a = last.curve.evaluate(1.)?;
        let b = first.curve.evaluate(0.)?;
        let round = arithmetic(&curves[i])?
            .max(arithmetic(&last.curve)?)
            .max(arithmetic(&first.curve)?);
        if a.distance_to(b) <= round {
            continue;
        }
        let source_vertex = curves[i].evaluate(1.)?;
        let (d0, derror0, _) = endpoint_profile(&curves[i], &profiles[i], true, options)?;
        let (d1, derror1, _) = endpoint_profile(&curves[next], &profiles[next], false, options)?;
        let (v0, _) = derivatives(&curves[i], 1.);
        let (v1, _) = derivatives(&curves[next], 0.);
        let concave = v0.cross(v1) * (d0 + d1) < 0.;
        let ((edge0, direction_error0), (edge1, direction_error1)) =
            if !concave && matches!(options.join, OffsetJoin::Miter { .. }) {
                (
                    endpoint_tangent(&curves[i], &profiles[i], true, options)?,
                    endpoint_tangent(&curves[next], &profiles[next], false, options)?,
                )
            } else {
                (
                    (derivatives(&last.curve, 1.).0, 0.),
                    (derivatives(&first.curve, 0.).0, 0.),
                )
            };
        let crossing = intersect_lines(a, edge0, b, edge1);
        let charge_intersection = |certificate: &mut Certificate| -> Result<f64> {
            let sine = edge0.cross(edge1).abs() / (edge0.norm() * edge1.norm());
            let margin = sine - direction_error0 - direction_error1;
            if margin <= 0. {
                return Err(limit(
                    "offset intersection conditioning",
                    options.positional_m,
                    f64::INFINITY,
                ));
            }
            let reach = match options.join {
                OffsetJoin::Miter { limit } => limit * d0.abs().max(d1.abs()),
                _ => a
                    .distance_to(source_vertex)
                    .max(b.distance_to(source_vertex)),
            };
            let intersection_error = inflate(
                (round
                    + last.endpoint_error
                    + first.endpoint_error
                    + reach * (direction_error0 + direction_error1))
                    * 16.
                    / margin,
            );
            certificate.maximum_position = certificate.maximum_position.max(intersection_error);
            certificate.total_length += intersection_error * 4.;
            Ok(intersection_error)
        };
        if concave {
            if !matches!(curves[i], Curve::Line { .. })
                || !matches!(curves[next], Curve::Line { .. })
            {
                findings.push(OffsetFinding::TopologyUnresolved {
                    output_loop: 0,
                    error: limit(
                        "curved concave offset intersection",
                        options.positional_m,
                        f64::INFINITY,
                    ),
                });
                joins[i].push(join_span(Curve::line(a, b), i));
                continue;
            }
            if let (Some((point, u, v)), Curve::Line { start, .. }, Curve::Line { end, .. }) =
                (crossing, &last.curve, &first.curve)
            {
                if (-1.0..=0.0).contains(&u) && (0.0..=1.0).contains(&v) {
                    let error = charge_intersection(certificate)?;
                    let last_mut = groups[i].last_mut().unwrap();
                    last_mut.curve = Curve::line(*start, point);
                    last_mut.endpoint_error = last_mut.endpoint_error.max(error);
                    last_mut.range.end =
                        last.range.start + (last.range.end - last.range.start) * (1. + u);
                    let first_mut = &mut groups[next][0];
                    first_mut.curve = Curve::line(point, *end);
                    first_mut.endpoint_error = first_mut.endpoint_error.max(error);
                    first_mut.range.start =
                        first.range.start + (first.range.end - first.range.start) * v;
                    continue;
                }
            }
            // The full raw candidate remains available; output topology validation will
            // report an overlap/collapse instead of silently choosing one surviving lobe.
            joins[i].push(join_span(Curve::line(a, b), i));
            continue;
        }
        match options.join {
            OffsetJoin::Miter { limit: miter_limit } => {
                if let Some((point, u, v)) = crossing {
                    if u >= -round / edge0.norm()
                        && v <= round / edge1.norm()
                        && source_vertex.distance_to(point)
                            <= miter_limit * d0.abs().max(d1.abs()) + round
                    {
                        charge_intersection(certificate)?;
                        if a.distance_to(point) > round {
                            joins[i].push(join_span(Curve::line(a, point), i));
                        }
                        if point.distance_to(b) > round {
                            joins[i].push(join_span(Curve::line(point, b), i));
                        }
                        continue;
                    }
                }
                findings.push(OffsetFinding::MiterLimit { source_curve: i });
                certificate.total_length += last.endpoint_error + first.endpoint_error;
                joins[i].push(join_span(Curve::line(a, b), i));
            }
            OffsetJoin::Bevel => {
                certificate.total_length += last.endpoint_error + first.endpoint_error;
                joins[i].push(join_span(Curve::line(a, b), i));
            }
            OffsetJoin::Round => {
                // Subtracting the source vertex from a tiny offset endpoint loses
                // direction digits which a larger join radius would amplify.
                // Construct signed rays from the source derivatives themselves.
                if (derror0 > 0. && d0.abs() <= derror0) || (derror1 > 0. && d1.abs() <= derror1) {
                    return Err(limit(
                        "round endpoint side",
                        options.positional_m,
                        derror0.max(derror1),
                    ));
                }
                let guard0 = arithmetic(&curves[i])?;
                let guard1 = arithmetic(&curves[next])?;
                if v0.norm() <= guard0 || v1.norm() <= guard1 {
                    return Err(limit(
                        "round endpoint normal",
                        options.positional_m,
                        f64::INFINITY,
                    ));
                }
                let sign0 = if d0 == 0. { d1.signum() } else { d0.signum() };
                let sign1 = if d1 == 0. { d0.signum() } else { d1.signum() };
                let ray0 = right(v0) * (sign0 / v0.norm());
                let ray1 = right(v1) * (sign1 / v1.norm());
                let ra = d0.abs();
                let rb = d1.abs();
                let radius = ra.max(rb);
                let ray_error = inflate(
                    32. * radius * (guard0 / (v0.norm() - guard0) + guard1 / (v1.norm() - guard1))
                        + derror0
                        + derror1
                        + round,
                );
                certificate.maximum_position = certificate.maximum_position.max(ray_error);
                certificate.total_length +=
                    (last.endpoint_error + first.endpoint_error + ray_error)
                        * (4. + 2. * std::f64::consts::TAU);
                if ra > round && rb > round && (ra - rb).abs() <= round {
                    let angle = ray0.y.atan2(ray0.x);
                    let mut sweep = ray1.y.atan2(ray1.x) - angle;
                    while sweep > std::f64::consts::PI {
                        sweep -= std::f64::consts::TAU
                    }
                    while sweep < -std::f64::consts::PI {
                        sweep += std::f64::consts::TAU
                    }
                    if sweep.abs() > f64::EPSILON {
                        joins[i].push(join_span(
                            Curve::circular_arc(source_vertex, ra, angle, sweep)?,
                            i,
                        ));
                    } else {
                        joins[i].push(join_span(Curve::line(a, b), i));
                    }
                } else {
                    // Unequal radii use explicit radial connectors and the outer circular arc.
                    if radius <= round {
                        continue;
                    }
                    let aa = source_vertex + ray0 * radius;
                    let bb = source_vertex + ray1 * radius;
                    if a.distance_to(aa) > round {
                        joins[i].push(join_span(Curve::line(a, aa), i));
                    }
                    let angle = ray0.y.atan2(ray0.x);
                    let mut sweep = ray1.y.atan2(ray1.x) - angle;
                    while sweep > std::f64::consts::PI {
                        sweep -= std::f64::consts::TAU
                    }
                    while sweep < -std::f64::consts::PI {
                        sweep += std::f64::consts::TAU
                    }
                    if sweep.abs() > f64::EPSILON {
                        joins[i].push(join_span(
                            Curve::circular_arc(source_vertex, radius, angle, sweep)?,
                            i,
                        ));
                    }
                    if bb.distance_to(b) > round {
                        joins[i].push(join_span(Curve::line(bb, b), i));
                    }
                }
            }
        }
    }
    Ok(joins)
}

/// Offsets each directed curve to its right. Profiles are indexed by that
/// directed curve's physical arc length. Findings are part of the result:
/// callers must not treat an intersecting candidate as a valid region.
pub fn offset_curve_chain(
    chain: &CurveLoop,
    profiles: &[OffsetProfile],
    options: OffsetOptions,
) -> Result<OffsetResult> {
    if !options.positional_m.is_finite()
        || options.positional_m <= 0.
        || !options.length_m.is_finite()
        || options.length_m <= 0.
        || options.max_depth > 48
    {
        return Err(GeometryError::InvalidTolerance {
            context: "offset needs positive metre budgets and depth at most 48",
        });
    }
    if let OffsetJoin::Miter { limit } = options.join {
        if !limit.is_finite() || limit < 1. {
            return Err(GeometryError::InvalidTolerance {
                context: "miter limit must be finite and at least one",
            });
        }
    }
    if chain.curves.is_empty() {
        return Err(GeometryError::DegenerateLoop { loop_index: 0 });
    }
    if profiles.len() != chain.curves.len() {
        return Err(GeometryError::InvalidParameter {
            value: profiles.len() as f64,
        });
    }
    let knot_count = profiles
        .iter()
        .try_fold(0usize, |sum, p| sum.checked_add(p.knots.len()));
    if knot_count.is_none_or(|count| count > WORK_LIMIT) {
        return Err(limit(
            "offset profile work budget",
            WORK_LIMIT as f64,
            knot_count.unwrap_or(usize::MAX) as f64,
        ));
    }
    if chain.curves.len() > 4096 {
        return Err(limit("offset input size", 4096., chain.curves.len() as f64));
    }
    let curves: Vec<_> = chain
        .curves
        .iter()
        .map(|c| {
            if c.reversed {
                reversed(&c.curve)
            } else {
                c.curve.validate().map(|_| c.curve.clone())
            }
        })
        .collect::<Result<_>>()?;
    let polygon = tessellate_loop(chain, options.positional_m, options.max_depth)?;
    let area: f64 = (0..polygon.len())
        .map(|i| polygon[i].cross(polygon[(i + 1) % polygon.len()]))
        .sum();
    let winding = if area >= 0. {
        Winding::CounterClockwise
    } else {
        Winding::Clockwise
    };
    let topology = CurveTopologyTolerance {
        positional_m: options.positional_m * 0.1,
        length_m: options.length_m * 0.1,
        max_depth: options.max_depth,
    };
    validate_curve_loop(chain, winding, topology)?;
    let mut result = OffsetResult {
        loops: vec![],
        correspondences: vec![],
        positional_error_m: 0.,
        length_error_m: 0.,
        findings: vec![],
    };
    let mut groups = vec![vec![]; curves.len()];
    let mut certificate = Certificate {
        maximum_position: 0.,
        total_length: 0.,
        work: 0,
    };
    let mapped_count = curves
        .iter()
        .zip(profiles)
        .filter(|(curve, profile)| {
            matches!(curve, Curve::Cubic { .. })
                && profile
                    .knots
                    .windows(2)
                    .any(|pair| pair[0].distance_m != pair[1].distance_m)
        })
        .count()
        .max(1) as f64;
    for (index, (curve, profile)) in curves.iter().zip(profiles).enumerate() {
        if profile.knots.len() < 2 || profile.knots.len() > 4096 {
            return Err(GeometryError::InvalidParameter {
                value: profile.knots.len() as f64,
            });
        }
        if profile
            .knots
            .iter()
            .any(|k| !k.source_m.is_finite() || !k.distance_m.is_finite())
        {
            return Err(GeometryError::NonFinite {
                context: "offset profile knot",
            });
        }
        if profile.knots[0].source_m != 0.
            || profile
                .knots
                .windows(2)
                .any(|p| p[1].source_m <= p[0].source_m)
        {
            return Err(GeometryError::InvalidParameter {
                value: profile.knots[0].source_m,
            });
        }
        let max_slope = profile
            .knots
            .windows(2)
            .map(|p| ((p[1].distance_m - p[0].distance_m) / (p[1].source_m - p[0].source_m)).abs())
            .fold(0., f64::max);
        let integration_error = options.length_m.min(options.positional_m)
            / (64. * (1. + max_slope) * curves.len() as f64);
        let measured = length(curve, integration_error, options.max_depth)?;
        if (profile.knots.last().unwrap().source_m - measured.value).abs()
            > measured.error_bound + options.length_m * 0.01
        {
            return Err(GeometryError::InvalidParameter {
                value: profile.knots.last().unwrap().source_m,
            });
        }
        let round = arithmetic(curve)?;
        if round > options.positional_m * 0.1
            || round * curves.len() as f64 > options.length_m * 0.1
        {
            return Err(limit(
                "offset floating point scale",
                options.positional_m,
                round,
            ));
        }
        let constant = profile
            .knots
            .iter()
            .all(|k| k.distance_m == profile.knots[0].distance_m);
        if let Curve::CircularArc {
            center,
            radius,
            start_angle,
            sweep_angle,
        } = *curve
        {
            let minimum = profile
                .knots
                .iter()
                .map(|k| radius + sweep_angle.signum() * k.distance_m)
                .fold(f64::INFINITY, f64::min);
            if minimum <= round {
                result.findings.push(OffsetFinding::Collapsed {
                    source_curve: index,
                });
            }
            if constant {
                let r = radius + sweep_angle.signum() * profile.knots[0].distance_m;
                if r.abs() <= round {
                    continue;
                }
                groups[index].push(Span {
                    curve: Curve::circular_arc(
                        center,
                        r.abs(),
                        start_angle + if r < 0. { std::f64::consts::PI } else { 0. },
                        sweep_angle,
                    )?,
                    source: index,
                    range: interval(0., 1.),
                    kind: OffsetMappingKind::Offset,
                    endpoint_error: round,
                });
                let output_round = arithmetic(&groups[index][0].curve)?.max(round);
                groups[index][0].endpoint_error = output_round;
                certificate.maximum_position = certificate.maximum_position.max(output_round);
                certificate.total_length += output_round * (1. + sweep_angle.abs());
                continue;
            }
        }
        let mut parameters = vec![0.];
        let mut knot_error: f64 = 0.;
        if matches!(curve, Curve::Cubic { .. }) && !constant {
            let mut map = ArcMap {
                work: certificate.work,
                ..ArcMap::default()
            };
            // A regular quadratic hodograph has absolute tangent rotation at
            // most 4π. Allocate to the WIDTH effect of coordinate error and to
            // actual mapped cubics, instead of dividing by unrelated straight
            // edges and forcing thousands of unnecessary coordinate cells.
            // Actual map.error/map.turn are still charged below, and the final
            // aggregate gate remains authoritative.
            let variation = 1. + 2. * profile.knots.len() as f64 + 4. * std::f64::consts::PI;
            let map_budget = (0.2 * options.positional_m.min(options.length_m / variation)
                / max_slope
                / mapped_count)
                .min(measured.value);
            arc_cells(curve, 0., 1., 0, map_budget, options, &mut map)?;
            certificate.work = map.work;
            for cell in &map.cells {
                let mut breaks = vec![cell.start];
                let start = profile
                    .knots
                    .partition_point(|k| k.source_m <= cell.source_m)
                    .max(1)
                    .min(profile.knots.len() - 1);
                let end = profile
                    .knots
                    .partition_point(|k| k.source_m < cell.source_m + cell.chord)
                    .min(profile.knots.len() - 1);
                for knot in &profile.knots[start..end.max(start)] {
                    breaks.push(cell.parameter(curve, knot.source_m)?);
                }
                breaks.push(cell.end);
                for range in breaks.windows(2) {
                    let s = cell.evaluate(curve, (range[0] + range[1]) * 0.5)?;
                    let index_knot = profile
                        .knots
                        .partition_point(|k| k.source_m <= s)
                        .saturating_sub(1)
                        .min(profile.knots.len() - 2);
                    let first = profile.knots[index_knot];
                    let last = profile.knots[index_knot + 1];
                    let approximation = Approximation {
                        curve,
                        source: index,
                        knot: first,
                        slope: (last.distance_m - first.distance_m)
                            / (last.source_m - first.source_m),
                        options,
                        integration_error,
                        source_count: curves.len(),
                        arc_cell: Some(cell),
                    };
                    approximation.generate(
                        range[0],
                        range[1],
                        0,
                        &mut groups[index],
                        &mut certificate,
                    )?;
                }
            }
            certificate.maximum_position += inflate(max_slope * map.error);
            for span in &mut groups[index] {
                span.endpoint_error += inflate(max_slope * map.error);
            }
            certificate.total_length +=
                inflate(max_slope * map.error * (1. + 2. * profile.knots.len() as f64 + map.turn));
            continue;
        }
        for knot in &profile.knots[1..profile.knots.len() - 1] {
            let estimate = parameter_at_length(
                curve,
                interval(0., 1.),
                knot.source_m,
                LengthSearch {
                    error_m: integration_error * 4.,
                    max_depth: options.max_depth,
                    max_iterations: 96,
                },
            )?;
            parameters.push(estimate.value);
            knot_error = knot_error.max(estimate.arclength_error_m);
        }
        parameters.push(1.);
        for (piece, knots) in profile.knots.windows(2).enumerate() {
            let slope = (knots[1].distance_m - knots[0].distance_m)
                / (knots[1].source_m - knots[0].source_m);
            let approximation = Approximation {
                curve,
                source: index,
                knot: knots[0],
                slope,
                options,
                integration_error,
                source_count: curves.len(),
                arc_cell: None,
            };
            if matches!(curve, Curve::Line { .. }) {
                let (a, ea, _) = approximation.point(parameters[piece])?;
                let (b, eb, _) = approximation.point(parameters[piece + 1])?;
                groups[index].push(Span {
                    curve: Curve::line(a, b),
                    source: index,
                    range: interval(parameters[piece], parameters[piece + 1]),
                    kind: OffsetMappingKind::Offset,
                    endpoint_error: ea.max(eb),
                });
                certificate.maximum_position = certificate.maximum_position.max(ea.max(eb));
                certificate.total_length += ea + eb;
            } else {
                approximation.generate(
                    parameters[piece],
                    parameters[piece + 1],
                    0,
                    &mut groups[index],
                    &mut certificate,
                )?;
            }
        }
        // Adjacent affine distance laws differ only within the certified physical
        // knot-position uncertainty. Their positional mismatch is <=2*k*e. The
        // length variation integrates the derivative jump over that same interval.
        if knot_error > 0. && max_slope > 0. {
            // A global curvature bound is required for displaced profile breakpoints.
            let curvature_allowance = curvature_bound(curve)?;
            certificate.maximum_position += 2. * max_slope * knot_error;
            certificate.total_length += 4.
                * max_slope
                * knot_error
                * (1. + knot_error * curvature_allowance)
                * profile.knots.len() as f64;
        }
    }
    if groups.iter().all(Vec::is_empty) {
        return Ok(result);
    }
    let joins = join_groups(
        &mut groups,
        &curves,
        profiles,
        options,
        &mut result.findings,
        &mut certificate,
    )?;
    let mut output = CurveLoop { curves: vec![] };
    for (index, group) in groups.into_iter().enumerate() {
        for span in group.into_iter().chain(joins[index].iter().cloned()) {
            if span.kind == OffsetMappingKind::Join {
                let error = arithmetic(&span.curve)?;
                certificate.maximum_position = certificate.maximum_position.max(error);
                certificate.total_length += error * 4.;
            }
            let range = if chain.curves[span.source].reversed {
                interval(1. - span.range.start, 1. - span.range.end)
            } else {
                span.range
            };
            result.correspondences.push(OffsetCorrespondence {
                source_curve: span.source,
                source_interval: range,
                output_loop: 0,
                output_curve: output.curves.len(),
                kind: span.kind,
            });
            output.curves.push(DirectedCurve {
                curve: span.curve,
                reversed: false,
            });
        }
    }
    result.positional_error_m = inflate(certificate.maximum_position);
    result.length_error_m = inflate(certificate.total_length);
    if result.positional_error_m > options.positional_m || result.length_error_m > options.length_m
    {
        return Err(limit(
            "offset aggregate error budget",
            options.length_m,
            result.length_error_m,
        ));
    }
    match validate_curve_loop(&output, winding, topology) {
        Ok(_) => {}
        Err(GeometryError::SelfIntersection { .. }) => result
            .findings
            .push(OffsetFinding::SelfIntersection { output_loop: 0 }),
        Err(error) => result.findings.push(OffsetFinding::TopologyUnresolved {
            output_loop: 0,
            error,
        }),
    }
    result.loops.push(output);
    Ok(result)
}
