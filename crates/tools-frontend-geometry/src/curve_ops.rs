//! Curve-native slicing and bounded measurement/search operations.
//!
//! Intervals are directed: `start > end` traverses backwards. Projection returns
//! one representative per connected minimizer neighborhood at the requested
//! physical resolution. Separated neighborhoods (including coincident spatial
//! points at different parameters) are retained. A continuum of exact minima
//! cannot be represented by this API and produces `NumericalLimit`.
//!
//! Cubic certificates use outward-rounded interval arithmetic, control-polygon
//! length bounds, the convex-hull property and Bernstein derivative signs.
//! They are never inferred from a sample spacing. Analytic arc operations have
//! an explicit floating-point/transcendental allowance; this crate does not
//! promise correctly rounded platform trigonometric functions.

use crate::{Curve, GeometryError, LengthEstimate, Point2};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::f64::consts::TAU;

mod composed;
pub use composed::composed_interval_length;
mod composed_overlap;
pub use composed_overlap::composed_overlap_length;
mod composed_point;
pub use composed_point::{ComposedPointEstimate, composed_point_at_length};
mod restriction;
pub use restriction::{ComposedCurveSpan, CurveRestriction, restrict_composed_curve};
pub mod offset_span;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterInterval {
    pub start: f64,
    pub end: f64,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LengthSearch {
    pub error_m: f64,
    /// Maximum subdivision depth per length measurement or projection search.
    pub max_depth: u32,
    /// Maximum bisection steps for inversion, or visited nodes for projection.
    pub max_iterations: u32,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterEstimate {
    pub value: f64,
    pub arclength_error_m: f64,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectionCandidate {
    pub parameter: f64,
    pub point: Point2,
    pub distance_m: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectionResult {
    pub candidates: Vec<ProjectionCandidate>,
    /// Upper bound on each reported distance minus the true global minimum
    /// distance. This is an objective-distance bound, not a parameter error.
    pub error_m: f64,
}

type Result<T> = std::result::Result<T, GeometryError>;

fn limit(operation: &'static str, requested: f64, achievable: f64) -> GeometryError {
    GeometryError::NumericalLimit {
        operation,
        requested,
        achievable,
    }
}
fn valid_parameter(t: f64) -> Result<()> {
    if !t.is_finite() {
        return Err(GeometryError::NonFinite {
            context: "curve parameter",
        });
    }
    if !(0.0..=1.0).contains(&t) {
        return Err(GeometryError::InvalidParameter { value: t });
    }
    Ok(())
}
fn valid_interval(interval: ParameterInterval) -> Result<()> {
    valid_parameter(interval.start)?;
    valid_parameter(interval.end)?;
    if interval.start == interval.end {
        return Err(GeometryError::DegenerateCurve);
    }
    Ok(())
}
fn valid_error(error: f64) -> Result<()> {
    if !error.is_finite() || error <= 0.0 {
        return Err(GeometryError::InvalidTolerance {
            context: "search error must be finite and positive",
        });
    }
    Ok(())
}
fn valid_search(search: LengthSearch) -> Result<()> {
    valid_error(search.error_m)?;
    if search.max_iterations == 0 {
        return Err(limit(
            "search iteration budget",
            search.error_m,
            f64::INFINITY,
        ));
    }
    Ok(())
}

fn arc_reparameterization_guard(radius: f64, start: f64, sweep: f64) -> Result<()> {
    // The source representation adds a small sweep to its stored start angle.
    // If that angle's floating grid is coarse, rearranging those additions can
    // change geometry materially. Callers must establish a normalized source
    // arc first; silently normalizing here would also change its evaluation.
    let spacing = (up(start) - start).max(start - down(start));
    let allowed = 128.0 * f64::EPSILON * sweep.abs().max(1.0);
    if !spacing.is_finite() || spacing > allowed {
        return Err(limit(
            "arc reparameterization roundoff",
            allowed * radius,
            spacing * radius,
        ));
    }
    Ok(())
}

pub fn reversed(curve: &Curve) -> Result<Curve> {
    curve.validate()?;
    let result = match *curve {
        Curve::Line { start, end } => Curve::line(end, start),
        Curve::Cubic {
            start,
            control1,
            control2,
            end,
        } => Curve::cubic(end, control2, control1, start),
        Curve::CircularArc {
            center,
            radius,
            start_angle,
            sweep_angle,
        } => {
            arc_reparameterization_guard(radius, start_angle, sweep_angle)?;
            Curve::circular_arc(center, radius, start_angle + sweep_angle, -sweep_angle)?
        }
    };
    result.validate()?;
    Ok(result)
}

fn lerp(a: Point2, b: Point2, t: f64) -> Point2 {
    a * (1.0 - t) + b * t
}

pub fn split(curve: &Curve, parameter: f64) -> Result<(Curve, Curve)> {
    curve.validate()?;
    valid_parameter(parameter)?;
    if parameter == 0.0 || parameter == 1.0 {
        return Err(GeometryError::InvalidParameter { value: parameter });
    }
    let (left, right) = match *curve {
        Curve::Line { start, end } => {
            let middle = lerp(start, end, parameter);
            (Curve::line(start, middle), Curve::line(middle, end))
        }
        Curve::Cubic {
            start,
            control1,
            control2,
            end,
        } => {
            let a = lerp(start, control1, parameter);
            let b = lerp(control1, control2, parameter);
            let c = lerp(control2, end, parameter);
            let d = lerp(a, b, parameter);
            let e = lerp(b, c, parameter);
            let middle = lerp(d, e, parameter);
            (
                Curve::cubic(start, a, d, middle),
                Curve::cubic(middle, e, c, end),
            )
        }
        Curve::CircularArc {
            center,
            radius,
            start_angle,
            sweep_angle,
        } => {
            arc_reparameterization_guard(radius, start_angle, sweep_angle)?;
            (
                Curve::circular_arc(center, radius, start_angle, sweep_angle * parameter)?,
                Curve::circular_arc(
                    center,
                    radius,
                    start_angle + sweep_angle * parameter,
                    sweep_angle * (1.0 - parameter),
                )?,
            )
        }
    };
    left.validate()?;
    right.validate()?;
    Ok((left, right))
}

pub fn trim(curve: &Curve, interval: ParameterInterval) -> Result<Curve> {
    curve.validate()?;
    valid_interval(interval)?;
    if interval.start > interval.end {
        return reversed(&trim(
            curve,
            ParameterInterval {
                start: interval.end,
                end: interval.start,
            },
        )?);
    }
    let tail = if interval.start == 0.0 {
        curve.clone()
    } else {
        split(curve, interval.start)?.1
    };
    if interval.end == 1.0 {
        return Ok(tail);
    }
    split(
        &tail,
        (interval.end - interval.start) / (1.0 - interval.start),
    )
    .map(|pair| pair.0)
}

// IEEE-754 outward rounding without requiring f64::next_up (MSRV is Rust 1.85).
fn up(x: f64) -> f64 {
    if x.is_nan() || x == f64::INFINITY {
        return x;
    }
    if x == 0.0 {
        return f64::from_bits(1);
    }
    f64::from_bits(if x > 0.0 {
        x.to_bits() + 1
    } else {
        x.to_bits() - 1
    })
}
fn down(x: f64) -> f64 {
    -up(-x)
}

#[derive(Debug, Clone, Copy)]
struct I {
    lo: f64,
    hi: f64,
}
impl I {
    fn exact(value: f64) -> Self {
        Self {
            lo: value,
            hi: value,
        }
    }
    fn add(self, other: Self) -> Self {
        Self {
            lo: down(self.lo + other.lo),
            hi: up(self.hi + other.hi),
        }
    }
    fn sub(self, other: Self) -> Self {
        Self {
            lo: down(self.lo - other.hi),
            hi: up(self.hi - other.lo),
        }
    }
    fn mul(self, other: Self) -> Self {
        let values = [
            self.lo * other.lo,
            self.lo * other.hi,
            self.hi * other.lo,
            self.hi * other.hi,
        ];
        Self {
            lo: down(values.iter().copied().fold(f64::INFINITY, f64::min)),
            hi: up(values.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        }
    }
    fn div_positive(self, other: Self) -> Self {
        if other.lo <= 0.0 {
            return Self {
                lo: f64::NEG_INFINITY,
                hi: f64::INFINITY,
            };
        }
        let values = [
            self.lo / other.lo,
            self.lo / other.hi,
            self.hi / other.lo,
            self.hi / other.hi,
        ];
        Self {
            lo: down(values.iter().copied().fold(f64::INFINITY, f64::min)),
            hi: up(values.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        }
    }
    fn square(self) -> Self {
        let low = if self.lo <= 0.0 && self.hi >= 0.0 {
            0.0
        } else {
            self.lo.abs().min(self.hi.abs())
        };
        let high = self.lo.abs().max(self.hi.abs());
        Self {
            lo: down(low * low).max(0.0),
            hi: up(high * high),
        }
    }
    fn sqrt(self) -> Self {
        Self {
            lo: down(self.lo.max(0.0).sqrt()).max(0.0),
            hi: up(self.hi.sqrt()),
        }
    }
    fn midpoint(self) -> f64 {
        self.lo * 0.5 + self.hi * 0.5
    }
    fn half_width(self) -> f64 {
        let middle = self.midpoint();
        up((middle - self.lo).max(self.hi - middle))
    }
    fn finite(self) -> bool {
        self.lo.is_finite() && self.hi.is_finite()
    }
}

#[derive(Debug, Clone, Copy)]
struct IP {
    x: I,
    y: I,
}
impl IP {
    fn exact(p: Point2) -> Self {
        Self {
            x: I::exact(p.x),
            y: I::exact(p.y),
        }
    }
    fn add(self, p: Self) -> Self {
        Self {
            x: self.x.add(p.x),
            y: self.y.add(p.y),
        }
    }
    fn sub(self, p: Self) -> Self {
        Self {
            x: self.x.sub(p.x),
            y: self.y.sub(p.y),
        }
    }
    fn mul(self, t: I) -> Self {
        Self {
            x: self.x.mul(t),
            y: self.y.mul(t),
        }
    }
    fn dot(self, p: Self) -> I {
        self.x.mul(p.x).add(self.y.mul(p.y))
    }
    fn norm(self) -> I {
        // Scaling avoids overflowing squares of otherwise finite lengths.
        let scale = self
            .x
            .lo
            .abs()
            .max(self.x.hi.abs())
            .max(self.y.lo.abs())
            .max(self.y.hi.abs());
        if scale == 0.0 {
            return I::exact(0.0);
        }
        if !scale.is_finite() {
            return I {
                lo: 0.0,
                hi: f64::INFINITY,
            };
        }
        let x = self.x.div_positive(I::exact(scale));
        let y = self.y.div_positive(I::exact(scale));
        x.square().add(y.square()).sqrt().mul(I::exact(scale))
    }
}

fn i_lerp(a: IP, b: IP, t: I) -> IP {
    a.mul(I::exact(1.0).sub(t)).add(b.mul(t))
}
fn i_split(p: [IP; 4], t: I) -> ([IP; 4], [IP; 4]) {
    let a = i_lerp(p[0], p[1], t);
    let b = i_lerp(p[1], p[2], t);
    let c = i_lerp(p[2], p[3], t);
    let d = i_lerp(a, b, t);
    let e = i_lerp(b, c, t);
    let middle = i_lerp(d, e, t);
    ([p[0], a, d, middle], [middle, e, c, p[3]])
}
fn cubic_points(curve: &Curve) -> [IP; 4] {
    let Curve::Cubic {
        start,
        control1,
        control2,
        end,
    } = *curve
    else {
        unreachable!()
    };
    [start, control1, control2, end].map(IP::exact)
}
fn i_trim(p: [IP; 4], start: f64, end: f64) -> [IP; 4] {
    let tail = if start == 0.0 {
        p
    } else {
        i_split(p, I::exact(start)).1
    };
    if end == 1.0 {
        return tail;
    }
    let ratio = I::exact(end)
        .sub(I::exact(start))
        .div_positive(I::exact(1.0).sub(I::exact(start)));
    i_split(tail, ratio).0
}

fn derivative_length_bounds(d: [IP; 3]) -> I {
    // The integral of a quadratic Bernstein basis function is 1/3. The
    // integral of the derivative gives a chord lower bound; convexity of norm
    // gives the control-polygon upper bound. Work with derivative controls so
    // subdivision scales their uncertainty with the child parameter interval,
    // instead of repeatedly subtracting uncertain world-space endpoints.
    let third = I::exact(1.0).div_positive(I::exact(3.0));
    let lower = d[0].add(d[1]).add(d[2]).mul(third).norm().lo.max(0.0);
    let upper = d[0].norm().add(d[1].norm()).add(d[2].norm()).mul(third).hi;
    I {
        lo: lower,
        hi: upper,
    }
}

fn split_derivative(d: [IP; 3]) -> ([IP; 3], [IP; 3]) {
    let half = I::exact(0.5);
    let a = d[0].add(d[1]).mul(half);
    let b = d[1].add(d[2]).mul(half);
    let middle = a.add(b).mul(half);
    // Chain rule for each child's normalized local parameter.
    (
        [d[0], a, middle].map(|p| p.mul(half)),
        [middle, b, d[2]].map(|p| p.mul(half)),
    )
}

struct LengthNode {
    bound: I,
    parent: Option<usize>,
    children: Option<(usize, usize)>,
}

struct LengthLeaf {
    derivative: [IP; 3],
    node: usize,
    depth: u32,
    uncertainty: f64,
}
impl PartialEq for LengthLeaf {
    fn eq(&self, other: &Self) -> bool {
        self.node == other.node
    }
}
impl Eq for LengthLeaf {}
impl PartialOrd for LengthLeaf {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for LengthLeaf {
    fn cmp(&self, other: &Self) -> Ordering {
        self.uncertainty
            .total_cmp(&other.uncertainty)
            .then_with(|| self.node.cmp(&other.node))
    }
}

fn cubic_interval_length(p: [IP; 4], error: f64, max_depth: u32) -> Result<I> {
    cubic_length_with_work_limit(p, error, max_depth, 262_144)
}

fn cubic_length_with_work_limit(
    p: [IP; 4],
    error: f64,
    max_depth: u32,
    work_limit: usize,
) -> Result<I> {
    let derivative = std::array::from_fn(|i| p[i + 1].sub(p[i]).mul(I::exact(3.0)));
    cubic_derivative_length_with_work_limit(derivative, error, max_depth, work_limit)
}

fn cubic_derivative_length_with_work_limit(
    derivative: [IP; 3],
    error: f64,
    max_depth: u32,
    work_limit: usize,
) -> Result<I> {
    cubic_derivative_length_counted(derivative, error, max_depth, work_limit)
        .map(|(bound, _)| bound)
}

// The count is the actual number of derivative bounds computed. A failed call
// stops its caller; successful nested searches can debit one aggregate budget.
fn cubic_derivative_length_counted(
    derivative: [IP; 3],
    error: f64,
    max_depth: u32,
    work_limit: usize,
) -> Result<(I, usize)> {
    // One global certificate, with the largest unresolved contribution refined
    // first. Cached parent sums avoid O(n²) rescans and keep every aggregation
    // rounded outwards. A depth-limited leaf remains in the certificate while
    // other leaves can still improve it. Every computed bound consumes work.
    if work_limit == 0 {
        return Err(limit(
            "cubic interval length work budget",
            error,
            f64::INFINITY,
        ));
    }
    let bound = derivative_length_bounds(derivative);
    if !bound.finite() {
        return Err(limit(
            "cubic interval length arithmetic",
            error,
            f64::INFINITY,
        ));
    }
    let mut nodes = vec![LengthNode {
        bound,
        parent: None,
        children: None,
    }];
    let mut pending = BinaryHeap::from([LengthLeaf {
        derivative,
        node: 0,
        depth: 0,
        uncertainty: bound.half_width(),
    }]);
    loop {
        let total = nodes[0].bound;
        if total.half_width() <= error {
            return Ok((total, nodes.len()));
        }
        let Some(leaf) = pending.pop() else {
            return Err(limit(
                "cubic interval length depth budget",
                error,
                total.half_width(),
            ));
        };
        if leaf.depth >= max_depth {
            continue;
        }
        if nodes.len().saturating_add(2) > work_limit {
            return Err(limit(
                "cubic interval length work budget",
                error,
                total.half_width(),
            ));
        }
        let (left, right) = split_derivative(leaf.derivative);
        let first_child = nodes.len();
        for derivative in [left, right] {
            let bound = derivative_length_bounds(derivative);
            if !bound.finite() {
                return Err(limit(
                    "cubic interval length arithmetic",
                    error,
                    f64::INFINITY,
                ));
            }
            pending.push(LengthLeaf {
                derivative,
                node: nodes.len(),
                depth: leaf.depth + 1,
                uncertainty: bound.half_width(),
            });
            nodes.push(LengthNode {
                bound,
                parent: Some(leaf.node),
                children: None,
            });
        }
        nodes[leaf.node].children = Some((first_child, first_child + 1));
        let mut ancestor = Some(leaf.node);
        while let Some(index) = ancestor {
            let (left, right) = nodes[index]
                .children
                .expect("refined ancestor has children");
            let sum = nodes[left].bound.add(nodes[right].bound);
            // Both the old bound and the refined sum enclose the same length.
            // Their intersection avoids losing an established bound to roundoff.
            let tightened = I {
                lo: nodes[index].bound.lo.max(sum.lo),
                hi: nodes[index].bound.hi.min(sum.hi),
            };
            if !tightened.finite() || tightened.lo > tightened.hi {
                return Err(limit(
                    "cubic interval length arithmetic",
                    error,
                    f64::INFINITY,
                ));
            }
            nodes[index].bound = tightened;
            ancestor = nodes[index].parent;
        }
    }
}

pub fn interval_length(
    curve: &Curve,
    interval: ParameterInterval,
    error_m: f64,
    max_depth: u32,
) -> Result<LengthEstimate> {
    curve.validate()?;
    valid_interval(interval)?;
    valid_error(error_m)?;
    let start = interval.start.min(interval.end);
    let end = interval.start.max(interval.end);
    let span = I::exact(end).sub(I::exact(start));
    let bounds = match *curve {
        Curve::Line { start, end } => IP::exact(end).sub(IP::exact(start)).norm().mul(span),
        Curve::CircularArc {
            radius,
            sweep_angle,
            ..
        } => I::exact(radius).mul(I::exact(sweep_angle.abs())).mul(span),
        Curve::Cubic { .. } => {
            cubic_interval_length(i_trim(cubic_points(curve), start, end), error_m, max_depth)?
        }
    };
    if !bounds.finite() || bounds.half_width() > error_m {
        return Err(limit(
            "interval length roundoff",
            error_m,
            bounds.half_width(),
        ));
    }
    Ok(LengthEstimate {
        value: bounds.midpoint(),
        error_bound: bounds.half_width(),
    })
}

fn is_constant(curve: &Curve) -> bool {
    match *curve {
        Curve::Line { start, end } => start == end,
        Curve::Cubic {
            start,
            control1,
            control2,
            end,
        } => start == control1 && start == control2 && start == end,
        Curve::CircularArc { .. } => false,
    }
}

/// Inverts physical distance from the directed interval's start. An endpoint
/// whose length interval contains the requested distance may be returned with
/// that uncertainty; a distance definitely outside the interval is rejected.
pub fn parameter_at_length(
    curve: &Curve,
    interval: ParameterInterval,
    distance_m: f64,
    search: LengthSearch,
) -> Result<ParameterEstimate> {
    curve.validate()?;
    valid_interval(interval)?;
    valid_search(search)?;
    if !distance_m.is_finite() {
        return Err(GeometryError::NonFinite {
            context: "arc-length distance",
        });
    }
    if distance_m < 0.0 {
        return Err(GeometryError::InvalidParameter { value: distance_m });
    }
    if is_constant(curve) {
        return Err(GeometryError::DegenerateCurve);
    }
    let length = interval_length(curve, interval, search.error_m * 0.125, search.max_depth)?;
    if distance_m > up(length.value + length.error_bound) {
        return Err(GeometryError::InvalidParameter { value: distance_m });
    }
    if distance_m == 0.0 {
        return Ok(ParameterEstimate {
            value: interval.start,
            arclength_error_m: 0.0,
        });
    }
    let endpoint_error = up((length.value - distance_m).abs() + length.error_bound);
    if endpoint_error <= search.error_m {
        return Ok(ParameterEstimate {
            value: interval.end,
            arclength_error_m: endpoint_error,
        });
    }
    if !matches!(curve, Curve::Cubic { .. }) {
        let ratio = distance_m / length.value;
        let parameter = interval.start * (1.0 - ratio) + interval.end * ratio;
        if parameter == interval.start || parameter == interval.end {
            return Err(limit(
                "arc-length inversion roundoff",
                search.error_m,
                distance_m.min(endpoint_error),
            ));
        }
        let prefix = interval_length(
            curve,
            ParameterInterval {
                start: interval.start,
                end: parameter,
            },
            search.error_m * 0.125,
            search.max_depth,
        )?;
        let achieved = up((prefix.value - distance_m).abs() + prefix.error_bound);
        if achieved > search.error_m {
            return Err(limit(
                "arc-length inversion roundoff",
                search.error_m,
                achieved,
            ));
        }
        return Ok(ParameterEstimate {
            value: parameter,
            arclength_error_m: achieved,
        });
    }
    let (mut lower, mut upper) = (0.0, 1.0);
    let mut achieved = length.value + length.error_bound;
    for _ in 0..search.max_iterations {
        let position = lower * 0.5 + upper * 0.5;
        let parameter = interval.start * (1.0 - position) + interval.end * position;
        if parameter == interval.start || parameter == interval.end {
            break;
        }
        let prefix = interval_length(
            curve,
            ParameterInterval {
                start: interval.start,
                end: parameter,
            },
            search.error_m * 0.125,
            search.max_depth,
        )?;
        achieved = up((prefix.value - distance_m).abs() + prefix.error_bound);
        if achieved <= search.error_m {
            return Ok(ParameterEstimate {
                value: parameter,
                arclength_error_m: achieved,
            });
        }
        if prefix.value < distance_m {
            lower = position;
        } else {
            upper = position;
        }
    }
    Err(limit("arc-length inversion", search.error_m, achieved))
}

#[derive(Clone)]
struct Region {
    start: f64,
    end: f64,
    lower: f64,
    upper: f64,
    candidate: ProjectionCandidate,
}

fn sample(curve: &Curve, point: Point2, t: f64) -> Result<(ProjectionCandidate, I)> {
    let on_curve = curve.evaluate(t)?;
    let candidate = ProjectionCandidate {
        parameter: t,
        point: on_curve,
        distance_m: on_curve.distance_to(point),
    };
    if !candidate.distance_m.is_finite() {
        return Err(GeometryError::NonFinite {
            context: "projection distance",
        });
    }
    let mut exact = match curve {
        Curve::Cubic { .. } => i_split(cubic_points(curve), I::exact(t)).0[3]
            .sub(IP::exact(point))
            .norm(),
        Curve::Line { start, end } => i_lerp(IP::exact(*start), IP::exact(*end), I::exact(t))
            .sub(IP::exact(point))
            .norm(),
        Curve::CircularArc { .. } => unreachable!(),
    };
    // Reported f64 point/distance and the mathematical evaluation are both enclosed.
    exact.hi = exact.hi.max(up(candidate.distance_m));
    exact.lo = exact.lo.min(down(candidate.distance_m)).max(0.0);
    Ok((candidate, exact))
}

fn hull_distance(p: [IP; 4], point: Point2) -> I {
    let x = I {
        lo: p.iter().map(|p| p.x.lo).fold(f64::INFINITY, f64::min),
        hi: p.iter().map(|p| p.x.hi).fold(f64::NEG_INFINITY, f64::max),
    };
    let y = I {
        lo: p.iter().map(|p| p.y.lo).fold(f64::INFINITY, f64::min),
        hi: p.iter().map(|p| p.y.hi).fold(f64::NEG_INFINITY, f64::max),
    };
    IP { x, y }.sub(IP::exact(point)).norm()
}
fn hull_diameter(p: [IP; 4]) -> f64 {
    let xmin = p.iter().map(|p| p.x.lo).fold(f64::INFINITY, f64::min);
    let xmax = p.iter().map(|p| p.x.hi).fold(f64::NEG_INFINITY, f64::max);
    let ymin = p.iter().map(|p| p.y.lo).fold(f64::INFINITY, f64::min);
    let ymax = p.iter().map(|p| p.y.hi).fold(f64::NEG_INFINITY, f64::max);
    IP {
        x: I::exact(xmax).sub(I::exact(xmin)),
        y: I::exact(ymax).sub(I::exact(ymin)),
    }
    .norm()
    .hi
}

// Coefficients of (C-q) dot C' in degree-five Bernstein form. A strict sign
// for every coefficient certifies monotonic squared distance on the segment.
fn distance_monotonicity(p: [IP; 4], point: Point2) -> i8 {
    let c3 = [1., 3., 3., 1.];
    let c2 = [1., 2., 1.];
    let c5 = [1., 5., 10., 10., 5., 1.];
    let mut coefficients = [I::exact(0.0); 6];
    for i in 0..4 {
        for j in 0..3 {
            let coefficient = I::exact(c3[i])
                .mul(I::exact(c2[j]))
                .div_positive(I::exact(c5[i + j]));
            let term = p[i]
                .sub(IP::exact(point))
                .dot(p[j + 1].sub(p[j]).mul(I::exact(3.0)))
                .mul(coefficient);
            coefficients[i + j] = coefficients[i + j].add(term);
        }
    }
    if coefficients.iter().all(|c| c.lo > 0.0) {
        1
    } else if coefficients.iter().all(|c| c.hi < 0.0) {
        -1
    } else {
        0
    }
}

fn finish_regions(mut regions: Vec<Region>, search: LengthSearch) -> Result<ProjectionResult> {
    let best = regions
        .iter()
        .map(|r| r.upper)
        .fold(f64::INFINITY, f64::min);
    let global_lower = regions
        .iter()
        .map(|r| r.lower)
        .fold(f64::INFINITY, f64::min);
    regions.retain(|r| r.lower <= best);
    regions.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut grouped: Vec<Region> = Vec::new();
    for region in regions {
        if let Some(previous) = grouped.last_mut() {
            if region.start <= previous.end {
                previous.end = previous.end.max(region.end);
                if region.upper < previous.upper {
                    previous.candidate = region.candidate;
                    previous.upper = region.upper;
                }
                continue;
            }
        }
        grouped.push(region);
    }
    let achieved = grouped
        .iter()
        .map(|r| up(r.upper - global_lower))
        .fold(0.0, f64::max);
    if grouped.is_empty() || !achieved.is_finite() || achieved > search.error_m {
        return Err(limit("global curve projection", search.error_m, achieved));
    }
    Ok(ProjectionResult {
        candidates: grouped.into_iter().map(|r| r.candidate).collect(),
        error_m: achieved,
    })
}

fn project_cubic(curve: &Curve, point: Point2, search: LengthSearch) -> Result<ProjectionResult> {
    let mut stack = vec![(cubic_points(curve), 0.0, 1.0, 0_u32)];
    let mut regions = Vec::new();
    let mut best = f64::INFINITY;
    let mut work = 0;
    while let Some((p, start, end, depth)) = stack.pop() {
        if work >= search.max_iterations {
            return Err(limit(
                "cubic projection work budget",
                search.error_m,
                f64::INFINITY,
            ));
        }
        work += 1;
        let lower = hull_distance(p, point).lo;
        if lower > best {
            continue;
        }
        let monotonicity = distance_monotonicity(p, point);
        let midpoint = start * 0.5 + end * 0.5;
        let parameters: &[f64] = match monotonicity {
            1 => &[start],
            -1 => &[end],
            _ => &[start, midpoint, end],
        };
        let mut samples = Vec::with_capacity(parameters.len());
        for t in parameters {
            samples.push(sample(curve, point, *t)?);
        }
        let (candidate, candidate_bound) = samples
            .into_iter()
            .min_by(|a, b| a.1.hi.total_cmp(&b.1.hi))
            .unwrap();
        best = best.min(candidate_bound.hi);
        // A strictly monotone segment has no interior stationary point. Its
        // artificial subdivision endpoint cannot be a minimum of the original
        // smooth curve: only original-domain endpoints are candidates here.
        // A true stationary point at a split endpoint cannot satisfy the strict
        // Bernstein sign test, so its neighboring region remains in the search.
        if monotonicity != 0 && candidate.parameter != 0.0 && candidate.parameter != 1.0 {
            continue;
        }
        let lower = if monotonicity != 0 {
            candidate_bound.lo
        } else {
            lower
        };
        let achievable = up(candidate_bound.hi - lower);
        if achievable <= search.error_m * 0.25
            && (monotonicity != 0 || hull_diameter(p) <= search.error_m * 0.25)
        {
            let (start, end) = if monotonicity != 0 {
                (candidate.parameter, candidate.parameter)
            } else {
                (start, end)
            };
            regions.push(Region {
                start,
                end,
                lower,
                upper: candidate_bound.hi,
                candidate,
            });
            continue;
        }
        if depth >= search.max_depth || midpoint == start || midpoint == end {
            return Err(limit(
                "cubic projection subdivision",
                search.error_m,
                achievable.max(hull_diameter(p)),
            ));
        }
        let (left, right) = i_split(p, I::exact(0.5));
        stack.push((right, midpoint, end, depth + 1));
        stack.push((left, start, midpoint, depth + 1));
    }
    finish_regions(regions, search)
}

fn project_line(curve: &Curve, point: Point2, search: LengthSearch) -> Result<ProjectionResult> {
    let Curve::Line { start, end } = *curve else {
        unreachable!()
    };
    let vector = IP::exact(end).sub(IP::exact(start));
    let length = vector.norm();
    if !length.finite() || length.lo <= 0.0 {
        return Err(limit(
            "line projection arithmetic",
            search.error_m,
            f64::INFINITY,
        ));
    }
    let direction = IP {
        x: vector.x.div_positive(length),
        y: vector.y.div_positive(length),
    };
    let parameter = IP::exact(point)
        .sub(IP::exact(start))
        .dot(direction)
        .div_positive(length);
    if !parameter.finite() {
        return Err(limit(
            "line projection arithmetic",
            search.error_m,
            f64::INFINITY,
        ));
    }
    let low = parameter.lo.clamp(0.0, 1.0);
    let high = parameter.hi.clamp(0.0, 1.0);
    let t = low * 0.5 + high * 0.5;
    let (candidate, bound) = sample(curve, point, t)?;
    let parameter_error = up((high - low) * length.hi);
    let error = up((bound.hi - bound.lo) + parameter_error);
    if error > search.error_m {
        return Err(limit("line projection roundoff", search.error_m, error));
    }
    Ok(ProjectionResult {
        candidates: vec![candidate],
        error_m: error,
    })
}

fn project_arc(curve: &Curve, point: Point2, search: LengthSearch) -> Result<ProjectionResult> {
    let Curve::CircularArc {
        center,
        radius,
        start_angle,
        sweep_angle,
    } = *curve
    else {
        unreachable!()
    };
    let delta = point - center;
    if !delta.x.is_finite() || !delta.y.is_finite() {
        return Err(GeometryError::NonFinite {
            context: "arc projection displacement",
        });
    }
    if delta.x == 0.0 && delta.y == 0.0 {
        return Err(limit(
            "arc projection has a continuum of minima",
            search.error_m,
            radius,
        ));
    }
    let scale = center
        .x
        .abs()
        .max(center.y.abs())
        .max(point.x.abs())
        .max(point.y.abs())
        .max(radius);
    let roundoff =
        up(128.0 * f64::EPSILON * (scale + radius * (1.0 + start_angle.abs() + sweep_angle.abs())));
    if !roundoff.is_finite() || roundoff * 4.0 > search.error_m {
        return Err(limit(
            "arc projection roundoff",
            search.error_m,
            roundoff * 4.0,
        ));
    }
    let angle = delta.y.atan2(delta.x);
    let travel = if sweep_angle > 0.0 {
        (angle - start_angle).rem_euclid(TAU)
    } else {
        (start_angle - angle).rem_euclid(TAU)
    };
    let mut parameters = vec![0.0, 1.0];
    if travel <= sweep_angle.abs() {
        parameters.push((travel / sweep_angle.abs()).clamp(0.0, 1.0));
    }
    parameters.sort_by(f64::total_cmp);
    parameters.dedup();
    let mut regions = Vec::new();
    for parameter in parameters {
        let on_curve = curve.evaluate(parameter)?;
        let distance_m = on_curve.distance_to(point);
        if !distance_m.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "arc projection distance",
            });
        }
        regions.push(Region {
            start: parameter,
            end: parameter,
            lower: down(distance_m - roundoff).max(0.0),
            upper: up(distance_m + roundoff),
            candidate: ProjectionCandidate {
                parameter,
                point: on_curve,
                distance_m,
            },
        });
    }
    finish_regions(regions, search)
}

pub fn project(curve: &Curve, point: Point2, search: LengthSearch) -> Result<ProjectionResult> {
    curve.validate()?;
    point.validate()?;
    valid_search(search)?;
    if is_constant(curve) {
        return Err(GeometryError::DegenerateCurve);
    }
    match curve {
        Curve::Line { .. } => project_line(curve, point, search),
        Curve::CircularArc { .. } => project_arc(curve, point, search),
        Curve::Cubic { .. } => project_cubic(curve, point, search),
    }
}

/// Adds nonnegative physical length estimates, including floating-point
/// accumulation in the returned bound. Empty input is exactly zero. A length
/// interval extending below zero is intersected with the physical domain.
pub fn sum_length_estimates(values: &[LengthEstimate]) -> Result<LengthEstimate> {
    if values.is_empty() {
        return Ok(LengthEstimate {
            value: 0.0,
            error_bound: 0.0,
        });
    }
    let mut total = I::exact(0.0);
    for estimate in values {
        if !estimate.value.is_finite() || !estimate.error_bound.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "length sum input",
            });
        }
        if estimate.value < 0.0 || estimate.error_bound < 0.0 {
            return Err(GeometryError::InvalidTolerance {
                context: "length and its error must be nonnegative",
            });
        }
        let bounds = I {
            lo: down(estimate.value - estimate.error_bound).max(0.0),
            hi: up(estimate.value + estimate.error_bound),
        };
        total = total.add(bounds);
        if !total.finite() {
            return Err(GeometryError::NonFinite {
                context: "length sum overflow",
            });
        }
    }
    Ok(LengthEstimate {
        value: total.midpoint(),
        error_bound: total.half_width(),
    })
}

fn directed_controls(curve: &Curve, interval: ParameterInterval) -> [IP; 4] {
    let mut points = match *curve {
        Curve::Line { start, end } => {
            let a = i_lerp(IP::exact(start), IP::exact(end), I::exact(interval.start));
            let b = i_lerp(IP::exact(start), IP::exact(end), I::exact(interval.end));
            let third = I::exact(1.0).div_positive(I::exact(3.0));
            [a, i_lerp(a, b, third), i_lerp(b, a, third), b]
        }
        Curve::Cubic { .. } => i_trim(
            cubic_points(curve),
            interval.start.min(interval.end),
            interval.start.max(interval.end),
        ),
        _ => unreachable!(),
    };
    if matches!(curve, Curve::Cubic { .. }) && interval.start > interval.end {
        points.reverse();
    }
    points
}

fn scalar_affine(endpoints: [I; 2], parameter: f64) -> I {
    endpoints[0]
        .mul(I::exact(1.0).sub(I::exact(parameter)))
        .add(endpoints[1].mul(I::exact(parameter)))
}
fn scalar_range(endpoints: [I; 2], start: f64, end: f64) -> I {
    let a = scalar_affine(endpoints, start);
    let b = scalar_affine(endpoints, end);
    I {
        lo: a.lo.min(b.lo),
        hi: a.hi.max(b.hi),
    }
}

// A rigorous enclosure independent of platform sin/cos. The stored PI constant
// lies within adjacent f64 values of real pi. Reduction uses an exactly
// represented integer and outward arithmetic; a 33/32-degree Taylor polynomial
// is enclosed with its Lagrange remainder (derivatives of sin/cos are <= 1).
fn certified_sin_cos(argument: I) -> Option<(I, I)> {
    if !argument.finite() {
        return None;
    }
    let turns = (argument.midpoint() / TAU).round();
    if turns.abs() > 4_503_599_627_370_496.0 {
        return None;
    }
    let pi = I {
        lo: down(std::f64::consts::PI),
        hi: up(std::f64::consts::PI),
    };
    let reduced = argument.sub(pi.mul(I::exact(2.0)).mul(I::exact(turns)));
    let magnitude = reduced.lo.abs().max(reduced.hi.abs());
    if !magnitude.is_finite() {
        return None;
    }
    if magnitude > 4.0 {
        return Some((I { lo: -1.0, hi: 1.0 }, I { lo: -1.0, hi: 1.0 }));
    }
    let negative_square = reduced.square().mul(I::exact(-1.0));
    let (mut sine, mut cosine) = (reduced, I::exact(1.0));
    let (mut sine_term, mut cosine_term) = (reduced, I::exact(1.0));
    for k in 1..=16 {
        sine_term = sine_term
            .mul(negative_square)
            .div_positive(I::exact((2 * k * (2 * k + 1)) as f64));
        cosine_term = cosine_term
            .mul(negative_square)
            .div_positive(I::exact(((2 * k - 1) * 2 * k) as f64));
        sine = sine.add(sine_term);
        cosine = cosine.add(cosine_term);
    }
    let remainder = |degree: u32| {
        let mut bound = I::exact(1.0);
        for k in 1..=degree {
            bound = bound
                .mul(I::exact(magnitude))
                .div_positive(I::exact(k as f64));
        }
        bound.hi
    };
    let inflate = |value: I, error: f64| I {
        lo: down(value.lo - error).max(-1.0),
        hi: up(value.hi + error).min(1.0),
    };
    Some((inflate(sine, remainder(34)), inflate(cosine, remainder(33))))
}

fn certified_curve_point(curve: &Curve, t: f64) -> Option<IP> {
    match *curve {
        Curve::Line { start, end } | Curve::Cubic { start, end, .. } if t == 0.0 || t == 1.0 => {
            // Native polynomial endpoints are stored exactly. Do not turn them
            // into rounded interpolations before establishing correspondence.
            Some(IP::exact(if t == 0.0 { start } else { end }))
        }
        Curve::Line { start, end } => Some(i_lerp(IP::exact(start), IP::exact(end), I::exact(t))),
        Curve::Cubic { .. } => Some(i_split(cubic_points(curve), I::exact(t)).0[3]),
        Curve::CircularArc {
            center,
            radius,
            start_angle,
            sweep_angle,
        } => {
            let angle = if t == 0.0 {
                I::exact(start_angle)
            } else {
                I::exact(start_angle).add(I::exact(sweep_angle).mul(I::exact(t)))
            };
            let (sine, cosine) = certified_sin_cos(angle)?;
            Some(IP::exact(center).add(IP { x: cosine, y: sine }.mul(I::exact(radius))))
        }
    }
}

/// Upper bound on distance between the two original curve evaluations at the
/// supplied parameters, including mixed native kinds. The certified upper/lower
/// gap is at most `search.error_m`; this is not a tolerance test. Native stored
/// polynomial endpoints are used exactly, and identical source/parameter pairs
/// have zero distance. No equality of rounded evaluated points is used.
///
/// This direct certificate consumes one work item and no subdivision depth.
/// Unresolvable arithmetic/trigonometric uncertainty returns `NumericalLimit`.
pub fn endpoint_distance_bound(
    a: &Curve,
    ta: f64,
    b: &Curve,
    tb: f64,
    search: LengthSearch,
) -> Result<f64> {
    a.validate()?;
    b.validate()?;
    valid_parameter(ta)?;
    valid_parameter(tb)?;
    valid_search(search)?;
    if a == b && ta == tb {
        return Ok(0.0);
    }
    let points = certified_curve_point(a, ta).zip(certified_curve_point(b, tb));
    let bound = points
        .map(|(a, b)| a.sub(b).norm())
        .filter(|bound| bound.finite())
        .ok_or_else(|| {
            limit(
                "endpoint distance arithmetic",
                search.error_m,
                f64::INFINITY,
            )
        })?;
    let uncertainty = up(bound.hi - bound.lo);
    if uncertainty > search.error_m {
        return Err(limit(
            "endpoint distance roundoff",
            search.error_m,
            uncertainty,
        ));
    }
    Ok(bound.hi)
}

#[derive(Clone, Copy)]
struct ArcDifference {
    center_delta: IP,
    same_center: bool,
    radius_a: f64,
    radius_b: f64,
    mean_angles: [I; 2],
    half_differences: [I; 2],
}
impl ArcDifference {
    fn new(a: &Curve, ia: ParameterInterval, b: &Curve, ib: ParameterInterval) -> Self {
        let Curve::CircularArc {
            center: ca,
            radius: ra,
            start_angle: aa,
            sweep_angle: sa,
        } = *a
        else {
            unreachable!()
        };
        let Curve::CircularArc {
            center: cb,
            radius: rb,
            start_angle: ab,
            sweep_angle: sb,
        } = *b
        else {
            unreachable!()
        };
        let angles = |start: f64, sweep: f64, interval: ParameterInterval| {
            [
                I::exact(start).add(I::exact(sweep).mul(I::exact(interval.start))),
                I::exact(start).add(I::exact(sweep).mul(I::exact(interval.end))),
            ]
        };
        let a = angles(aa, sa, ia);
        let b = angles(ab, sb, ib);
        Self {
            center_delta: IP::exact(ca).sub(IP::exact(cb)),
            same_center: ca == cb,
            radius_a: ra,
            radius_b: rb,
            mean_angles: [
                a[0].add(b[0]).mul(I::exact(0.5)),
                a[1].add(b[1]).mul(I::exact(0.5)),
            ],
            half_differences: [
                a[0].sub(b[0]).mul(I::exact(0.5)),
                a[1].sub(b[1]).mul(I::exact(0.5)),
            ],
        }
    }
    fn distance(self, start: f64, end: f64) -> Option<I> {
        let difference = scalar_range(self.half_differences, start, end);
        let (sin_difference, cos_difference) = certified_sin_cos(difference)?;
        let ra = I::exact(self.radius_a);
        let rb = I::exact(self.radius_b);
        let radius_difference = ra.sub(rb);
        if self.same_center {
            // |ra e^ia-rb e^ib|² = (ra-rb)² + 4 ra rb sin²((a-b)/2).
            return Some(
                radius_difference
                    .square()
                    .add(ra.mul(rb).mul(I::exact(4.0)).mul(sin_difference.square()))
                    .sqrt(),
            );
        }
        let mean = scalar_range(self.mean_angles, start, end);
        let (sin_mean, cos_mean) = certified_sin_cos(mean)?;
        let parallel = radius_difference.mul(cos_difference);
        let perpendicular = ra.add(rb).mul(sin_difference);
        Some(
            IP {
                x: self
                    .center_delta
                    .x
                    .add(parallel.mul(cos_mean))
                    .sub(perpendicular.mul(sin_mean)),
                y: self
                    .center_delta
                    .y
                    .add(parallel.mul(sin_mean))
                    .add(perpendicular.mul(cos_mean)),
            }
            .norm(),
        )
    }
}

#[derive(Clone, Copy)]
enum DifferenceSegment {
    Bezier([IP; 4]),
    Arc(ArcDifference, f64, f64),
}
impl DifferenceSegment {
    fn bounds(self) -> Option<I> {
        match self {
            Self::Bezier(points) => {
                let midpoint = i_split(points, I::exact(0.5)).0[3];
                Some(I {
                    lo: points[0]
                        .norm()
                        .lo
                        .max(points[3].norm().lo)
                        .max(midpoint.norm().lo),
                    hi: points.iter().map(|p| p.norm().hi).fold(0.0, f64::max),
                })
            }
            Self::Arc(arc, start, end) => {
                let midpoint = start * 0.5 + end * 0.5;
                Some(I {
                    lo: arc
                        .distance(start, start)?
                        .lo
                        .max(arc.distance(midpoint, midpoint)?.lo)
                        .max(arc.distance(end, end)?.lo),
                    hi: arc.distance(start, end)?.hi,
                })
            }
        }
    }
    fn split(self) -> (Self, Self) {
        match self {
            Self::Bezier(points) => {
                let (a, b) = i_split(points, I::exact(0.5));
                (Self::Bezier(a), Self::Bezier(b))
            }
            Self::Arc(arc, start, end) => {
                let middle = start * 0.5 + end * 0.5;
                (Self::Arc(arc, start, middle), Self::Arc(arc, middle, end))
            }
        }
    }
}

/// Certifies maximum pointwise separation under the declared parameter maps:
/// `a(ia.start + t*(ia.end-ia.start))` against the equivalent expression for b.
/// Returns an upper bound whose gap from an established lower bound is at most
/// `search.error_m`. This is not a nearest-point/Hausdorff or sampled comparison.
/// Same-kind curves are supported; mixed kinds and unresolved precision/budgets
/// return explicit numerical-limit errors. Arc bounds use certified polynomial
/// trigonometric enclosures rather than the platform trig allowance of project.
pub fn parameterized_distance_bound(
    a: &Curve,
    interval_a: ParameterInterval,
    b: &Curve,
    interval_b: ParameterInterval,
    search: LengthSearch,
) -> Result<f64> {
    a.validate()?;
    b.validate()?;
    valid_interval(interval_a)?;
    valid_interval(interval_b)?;
    valid_search(search)?;
    if a == b && interval_a == interval_b {
        return Ok(0.0);
    }
    let root = match (a, b) {
        (Curve::Line { .. }, Curve::Line { .. }) | (Curve::Cubic { .. }, Curve::Cubic { .. }) => {
            let ac = directed_controls(a, interval_a);
            let bc = directed_controls(b, interval_b);
            DifferenceSegment::Bezier(std::array::from_fn(|i| ac[i].sub(bc[i])))
        }
        (Curve::CircularArc { .. }, Curve::CircularArc { .. }) => {
            DifferenceSegment::Arc(ArcDifference::new(a, interval_a, b, interval_b), 0.0, 1.0)
        }
        _ => {
            return Err(limit(
                "parameterized comparison does not support mixed curve kinds",
                search.error_m,
                f64::INFINITY,
            ));
        }
    };
    let mut pending = vec![(root, 0_u32)];
    let (mut lower, mut upper) = (0.0_f64, 0.0_f64);
    let mut visited = 0;
    while let Some((segment, depth)) = pending.pop() {
        if visited >= search.max_iterations {
            return Err(limit(
                "parameterized comparison work budget",
                search.error_m,
                f64::INFINITY,
            ));
        }
        visited += 1;
        let bound = segment
            .bounds()
            .filter(|bound| bound.finite())
            .ok_or_else(|| {
                limit(
                    "parameterized comparison arithmetic",
                    search.error_m,
                    f64::INFINITY,
                )
            })?;
        lower = lower.max(bound.lo);
        let uncertainty = up(bound.hi - lower);
        if uncertainty <= search.error_m {
            upper = upper.max(bound.hi);
            continue;
        }
        if depth >= search.max_depth {
            return Err(limit(
                "parameterized comparison subdivision",
                search.error_m,
                uncertainty,
            ));
        }
        let (left, right) = segment.split();
        pending.push((right, depth + 1));
        pending.push((left, depth + 1));
    }
    Ok(upper)
}

#[cfg(test)]
mod length_budget_tests {
    use super::*;

    #[test]
    fn global_length_work_cap_counts_root_and_both_children() {
        let points = [
            (-1.0, 1.0),
            (-1.0 / 3.0, -1.0 / 3.0),
            (1.0 / 3.0, -1.0 / 3.0),
            (1.0, 1.0),
        ]
        .map(|(x, y)| IP::exact(Point2 { x, y }));
        // The root is too wide at this accuracy; its two children establish a
        // certificate. Processing that split costs three bounds, never two.
        assert!(
            matches!(cubic_length_with_work_limit(points, 0.2, 1, 2), Err(GeometryError::NumericalLimit { operation: "cubic interval length work budget", achievable, .. }) if achievable > 0.2)
        );
        let result = cubic_length_with_work_limit(points, 0.2, 1, 3).unwrap();
        let oracle = 5.0_f64.sqrt() + 2.0_f64.asinh() * 0.5;
        assert!(result.lo <= oracle && oracle <= result.hi);
        assert!(result.half_width() <= 0.2);
        assert!(
            matches!(cubic_length_with_work_limit(points, 0.2, 0, 3), Err(GeometryError::NumericalLimit { operation: "cubic interval length depth budget", achievable, .. }) if achievable > 0.2)
        );
    }

    #[test]
    fn unattainable_length_precision_remains_a_bounded_failure() {
        let points = [
            (1e12, 1e12),
            (1e12 + 1.0, 1e12),
            (1e12 + 2.0, 1e12 + 1.0),
            (1e12 + 3.0, 1e12 + 3.0),
        ]
        .map(|(x, y)| IP::exact(Point2 { x, y }));
        assert!(
            matches!(cubic_length_with_work_limit(points, 1e-30, 40, 127), Err(GeometryError::NumericalLimit { operation: "cubic interval length work budget", achievable, .. }) if achievable > 1e-30)
        );
    }
}
