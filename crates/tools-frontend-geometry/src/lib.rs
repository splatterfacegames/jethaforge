//! Numerical, metre-based 2D curve and polygon geometry.
//!
//! This crate intentionally has no serialization, storage, UI, or rendering types.  Its
//! predicates use `f64` and the caller supplied [`Tolerance`]; they are not exact-arithmetic
//! robust predicates.

use std::f64::consts::TAU;

pub mod boundary;
pub mod correspondence;
pub mod curve_ops;
pub mod offset;
pub use curve_ops::offset_span;

#[derive(Debug, Clone, PartialEq)]
pub enum GeometryError {
    NonFinite {
        context: &'static str,
    },
    InvalidTolerance {
        context: &'static str,
    },
    InvalidParameter {
        value: f64,
    },
    DegenerateCurve,
    InvalidArc,
    DegenerateLoop {
        loop_index: usize,
    },
    WrongWinding {
        loop_index: usize,
        expected: Winding,
        actual: Winding,
    },
    SelfIntersection {
        loop_index: usize,
    },
    LoopIntersection {
        first_loop: usize,
        second_loop: usize,
    },
    HoleOutside {
        hole_index: usize,
    },
    OverlappingHoles {
        first_hole: usize,
        second_hole: usize,
    },
    DegenerateTransform,
    NonSimilarityTransform,
    NumericalLimit {
        operation: &'static str,
        requested: f64,
        achievable: f64,
    },
}

pub type Result<T> = std::result::Result<T, GeometryError>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerance {
    /// Absolute positional tolerance in metres.
    pub absolute: f64,
    /// Relative tolerance used when coordinates or lengths are large.
    pub relative: f64,
    /// Maximum De Casteljau subdivision depth for adaptive operations.
    pub max_subdivision_depth: u32,
}

impl Tolerance {
    pub fn new(absolute: f64, relative: f64, max_subdivision_depth: u32) -> Result<Self> {
        let tolerance = Self {
            absolute,
            relative,
            max_subdivision_depth,
        };
        tolerance.validate()?;
        Ok(tolerance)
    }

    pub fn validate(self) -> Result<()> {
        if !self.absolute.is_finite()
            || !self.relative.is_finite()
            || self.absolute <= 0.0
            || self.relative < 0.0
        {
            return Err(GeometryError::InvalidTolerance {
                context: "absolute and relative tolerances must be finite; absolute must be positive",
            });
        }
        Ok(())
    }

    pub fn for_scale(self, scale: f64) -> f64 {
        self.absolute + self.relative * scale.abs().max(1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2 {
    pub x: f64,
    pub y: f64,
}

impl Point2 {
    pub fn new(x: f64, y: f64) -> Result<Self> {
        if !x.is_finite() || !y.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "point coordinate",
            });
        }
        Ok(Self { x, y })
    }

    pub const fn origin() -> Self {
        Self { x: 0.0, y: 0.0 }
    }
    pub fn validate(self) -> Result<()> {
        if !self.x.is_finite() || !self.y.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "point coordinate",
            });
        }
        Ok(())
    }
    pub fn distance_to(self, other: Self) -> f64 {
        (self - other).norm()
    }
    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }
    pub fn cross(self, other: Self) -> f64 {
        self.x * other.y - self.y * other.x
    }
    pub fn norm(self) -> f64 {
        self.x.hypot(self.y)
    }

    fn normalized(self, tolerance: Tolerance) -> Result<Self> {
        tolerance.validate()?;
        let length = self.norm();
        if !length.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "vector length",
            });
        }
        if length <= tolerance.for_scale(length) {
            return Err(GeometryError::DegenerateCurve);
        }
        Self::new(self.x / length, self.y / length)
    }
}

impl std::ops::Add for Point2 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
        }
    }
}
impl std::ops::Sub for Point2 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
        }
    }
}
impl std::ops::Mul<f64> for Point2 {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self {
        Self {
            x: self.x * rhs,
            y: self.y * rhs,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LengthEstimate {
    pub value: f64,
    /// A conservative interval half-width for a cubic estimate, in metres.
    pub error_bound: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Curve {
    Line {
        start: Point2,
        end: Point2,
    },
    Cubic {
        start: Point2,
        control1: Point2,
        control2: Point2,
        end: Point2,
    },
    CircularArc {
        center: Point2,
        radius: f64,
        start_angle: f64,
        sweep_angle: f64,
    },
}

impl Curve {
    pub fn line(start: Point2, end: Point2) -> Self {
        Self::Line { start, end }
    }
    pub fn cubic(start: Point2, control1: Point2, control2: Point2, end: Point2) -> Self {
        Self::Cubic {
            start,
            control1,
            control2,
            end,
        }
    }
    pub fn circular_arc(
        center: Point2,
        radius: f64,
        start_angle: f64,
        sweep_angle: f64,
    ) -> Result<Self> {
        if !radius.is_finite() || !start_angle.is_finite() || !sweep_angle.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "circular arc",
            });
        }
        if radius <= 0.0 || sweep_angle == 0.0 || sweep_angle.abs() > TAU {
            return Err(GeometryError::InvalidArc);
        }
        Ok(Self::CircularArc {
            center,
            radius,
            start_angle,
            sweep_angle,
        })
    }

    /// Validates a curve even when it was built with public struct syntax rather than a constructor.
    pub fn validate(&self) -> Result<()> {
        match self {
            Self::Line { start, end } => {
                start.validate()?;
                end.validate()
            }
            Self::Cubic {
                start,
                control1,
                control2,
                end,
            } => {
                start.validate()?;
                control1.validate()?;
                control2.validate()?;
                end.validate()
            }
            Self::CircularArc {
                center,
                radius,
                start_angle,
                sweep_angle,
            } => {
                center.validate()?;
                if !radius.is_finite() || !start_angle.is_finite() || !sweep_angle.is_finite() {
                    return Err(GeometryError::NonFinite {
                        context: "circular arc",
                    });
                }
                if *radius <= 0.0 || *sweep_angle == 0.0 || sweep_angle.abs() > TAU {
                    return Err(GeometryError::InvalidArc);
                }
                Ok(())
            }
        }
    }

    pub fn evaluate(&self, t: f64) -> Result<Point2> {
        self.validate()?;
        if !t.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "curve parameter",
            });
        }
        if !(0.0..=1.0).contains(&t) {
            return Err(GeometryError::InvalidParameter { value: t });
        }
        match *self {
            Self::Line { start, end } => Point2::new(
                start.x + (end.x - start.x) * t,
                start.y + (end.y - start.y) * t,
            ),
            Self::Cubic {
                start,
                control1,
                control2,
                end,
            } => {
                let u = 1.0 - t;
                Point2::new(
                    u * u * u * start.x
                        + 3.0 * u * u * t * control1.x
                        + 3.0 * u * t * t * control2.x
                        + t * t * t * end.x,
                    u * u * u * start.y
                        + 3.0 * u * u * t * control1.y
                        + 3.0 * u * t * t * control2.y
                        + t * t * t * end.y,
                )
            }
            Self::CircularArc {
                center,
                radius,
                start_angle,
                sweep_angle,
            } => {
                let angle = start_angle + sweep_angle * t;
                Point2::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                )
            }
        }
    }

    pub fn tangent(&self, t: f64, tolerance: Tolerance) -> Result<Point2> {
        self.validate()?;
        tolerance.validate()?;
        if !t.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "curve parameter",
            });
        }
        if !(0.0..=1.0).contains(&t) {
            return Err(GeometryError::InvalidParameter { value: t });
        }
        let derivative = match *self {
            Self::Line { start, end } => end - start,
            Self::Cubic {
                start,
                control1,
                control2,
                end,
            } => {
                let u = 1.0 - t;
                (control1 - start) * (3.0 * u * u)
                    + (control2 - control1) * (6.0 * u * t)
                    + (end - control2) * (3.0 * t * t)
            }
            Self::CircularArc {
                radius,
                start_angle,
                sweep_angle,
                ..
            } => {
                let angle = start_angle + sweep_angle * t;
                Point2::new(
                    -radius * sweep_angle * angle.sin(),
                    radius * sweep_angle * angle.cos(),
                )?
            }
        };
        derivative.normalized(tolerance)
    }

    /// Computes an exact line/arc length or a cubic estimate bounded by `max_error` metres.
    pub fn length(&self, max_error: f64, max_subdivision_depth: u32) -> Result<LengthEstimate> {
        self.validate()?;
        if !max_error.is_finite() || max_error <= 0.0 {
            return Err(GeometryError::InvalidTolerance {
                context: "length error must be finite and positive",
            });
        }
        match *self {
            Self::Line { start, end } => Ok(LengthEstimate {
                value: start.distance_to(end),
                error_bound: 0.0,
            }),
            Self::CircularArc {
                radius,
                sweep_angle,
                ..
            } => Ok(LengthEstimate {
                value: radius * sweep_angle.abs(),
                error_bound: 0.0,
            }),
            Self::Cubic {
                start,
                control1,
                control2,
                end,
            } => cubic_length(
                start,
                control1,
                control2,
                end,
                max_error,
                max_subdivision_depth,
            ),
        }
    }

    /// Returns vertices whose straight segments deviate from this curve by at most `max_deviation` metres.
    pub fn flatten(&self, max_deviation: f64, max_subdivision_depth: u32) -> Result<Vec<Point2>> {
        self.validate()?;
        if !max_deviation.is_finite() || max_deviation <= 0.0 {
            return Err(GeometryError::InvalidTolerance {
                context: "flattening deviation must be finite and positive",
            });
        }
        match *self {
            Self::Line { start, end } => Ok(vec![start, end]),
            Self::CircularArc {
                center,
                radius,
                start_angle,
                sweep_angle,
            } => {
                let ratio = (1.0 - max_deviation / radius).clamp(-1.0, 1.0);
                let step = if max_deviation >= 2.0 * radius {
                    TAU
                } else {
                    2.0 * ratio.acos()
                };
                let count = (sweep_angle.abs() / step).ceil().max(1.0) as u64;
                let allowed = 1_u64.checked_shl(max_subdivision_depth).unwrap_or(u64::MAX);
                if count > allowed {
                    return Err(GeometryError::NumericalLimit {
                        operation: "arc flattening",
                        requested: max_deviation,
                        achievable: arc_sagitta(radius, sweep_angle.abs() / allowed as f64),
                    });
                }
                (0..=count)
                    .map(|i| {
                        let angle = start_angle + sweep_angle * (i as f64 / count as f64);
                        Point2::new(
                            center.x + radius * angle.cos(),
                            center.y + radius * angle.sin(),
                        )
                    })
                    .collect()
            }
            Self::Cubic {
                start,
                control1,
                control2,
                end,
            } => {
                let mut points = vec![start];
                flatten_cubic(
                    CubicSegment {
                        p0: start,
                        p1: control1,
                        p2: control2,
                        p3: end,
                        depth: 0,
                    },
                    max_deviation,
                    max_subdivision_depth,
                    &mut points,
                )?;
                Ok(points)
            }
        }
    }

    pub fn bounds(&self) -> Result<Bounds2> {
        self.validate()?;
        let mut points = vec![self.evaluate(0.0)?, self.evaluate(1.0)?];
        match *self {
            Self::Cubic {
                start,
                control1,
                control2,
                end,
            } => {
                for roots in [
                    cubic_derivative_roots(start.x, control1.x, control2.x, end.x),
                    cubic_derivative_roots(start.y, control1.y, control2.y, end.y),
                ] {
                    for t in roots {
                        if (0.0..=1.0).contains(&t) {
                            points.push(self.evaluate(t)?);
                        }
                    }
                }
            }
            Self::CircularArc {
                center,
                radius,
                start_angle,
                sweep_angle,
            } => {
                for angle in [
                    0.0,
                    std::f64::consts::FRAC_PI_2,
                    std::f64::consts::PI,
                    3.0 * std::f64::consts::FRAC_PI_2,
                ] {
                    if angle_on_arc(angle, start_angle, sweep_angle) {
                        points.push(Point2::new(
                            center.x + radius * angle.cos(),
                            center.y + radius * angle.sin(),
                        )?);
                    }
                }
            }
            Self::Line { .. } => {}
        }
        Bounds2::from_points(&points)
    }

    pub fn transform(&self, transform: &Affine2, tolerance: Tolerance) -> Result<Self> {
        self.validate()?;
        transform.validate()?;
        tolerance.validate()?;
        match *self {
            Self::Line { start, end } => {
                Ok(Self::line(transform.apply(start)?, transform.apply(end)?))
            }
            Self::Cubic {
                start,
                control1,
                control2,
                end,
            } => Ok(Self::cubic(
                transform.apply(start)?,
                transform.apply(control1)?,
                transform.apply(control2)?,
                transform.apply(end)?,
            )),
            Self::CircularArc {
                center,
                radius,
                start_angle,
                sweep_angle,
            } => {
                let scale = transform.similarity_scale(tolerance)?;
                let new_center = transform.apply(center)?;
                let old_start = Point2::new(
                    center.x + radius * start_angle.cos(),
                    center.y + radius * start_angle.sin(),
                )?;
                let new_start = transform.apply(old_start)?;
                let vector = new_start - new_center;
                let new_start_angle = vector.y.atan2(vector.x);
                let orientation = if transform.determinant() < 0.0 {
                    -1.0
                } else {
                    1.0
                };
                Self::circular_arc(
                    new_center,
                    radius * scale,
                    new_start_angle,
                    sweep_angle * orientation,
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct CubicSegment {
    p0: Point2,
    p1: Point2,
    p2: Point2,
    p3: Point2,
    depth: u32,
}
impl CubicSegment {
    fn lower(self) -> f64 {
        self.p0.distance_to(self.p3)
    }
    fn upper(self) -> f64 {
        self.p0.distance_to(self.p1) + self.p1.distance_to(self.p2) + self.p2.distance_to(self.p3)
    }
    fn split(self) -> (Self, Self) {
        let p01 = (self.p0 + self.p1) * 0.5;
        let p12 = (self.p1 + self.p2) * 0.5;
        let p23 = (self.p2 + self.p3) * 0.5;
        let p012 = (p01 + p12) * 0.5;
        let p123 = (p12 + p23) * 0.5;
        let p = (p012 + p123) * 0.5;
        (
            Self {
                p0: self.p0,
                p1: p01,
                p2: p012,
                p3: p,
                depth: self.depth + 1,
            },
            Self {
                p0: p,
                p1: p123,
                p2: p23,
                p3: self.p3,
                depth: self.depth + 1,
            },
        )
    }
}

fn cubic_length(
    p0: Point2,
    p1: Point2,
    p2: Point2,
    p3: Point2,
    max_error: f64,
    max_depth: u32,
) -> Result<LengthEstimate> {
    let mut segments = vec![CubicSegment {
        p0,
        p1,
        p2,
        p3,
        depth: 0,
    }];
    loop {
        let lower: f64 = segments.iter().map(|segment| segment.lower()).sum();
        let upper: f64 = segments.iter().map(|segment| segment.upper()).sum();
        let gap = upper - lower;
        if gap * 0.5 <= max_error {
            return Ok(LengthEstimate {
                value: (lower + upper) * 0.5,
                error_bound: gap * 0.5,
            });
        }
        let (index, _) = segments
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| {
                (a.upper() - a.lower())
                    .partial_cmp(&(b.upper() - b.lower()))
                    .unwrap()
            })
            .expect("nonempty cubic segment set");
        let segment = segments.swap_remove(index);
        if segment.depth >= max_depth || segments.len() >= 1_000_000 {
            return Err(GeometryError::NumericalLimit {
                operation: "cubic length",
                requested: max_error,
                achievable: gap * 0.5,
            });
        }
        let (left, right) = segment.split();
        segments.push(left);
        segments.push(right);
    }
}

fn flatten_cubic(
    segment: CubicSegment,
    max_deviation: f64,
    max_depth: u32,
    output: &mut Vec<Point2>,
) -> Result<()> {
    let flatness = point_segment_distance(segment.p1, segment.p0, segment.p3)
        .max(point_segment_distance(segment.p2, segment.p0, segment.p3));
    if flatness <= max_deviation {
        output.push(segment.p3);
        return Ok(());
    }
    if segment.depth >= max_depth {
        return Err(GeometryError::NumericalLimit {
            operation: "cubic flattening",
            requested: max_deviation,
            achievable: flatness,
        });
    }
    let (left, right) = segment.split();
    flatten_cubic(left, max_deviation, max_depth, output)?;
    flatten_cubic(right, max_deviation, max_depth, output)
}

fn point_segment_distance(point: Point2, segment_start: Point2, segment_end: Point2) -> f64 {
    let direction = segment_end - segment_start;
    let denominator = direction.dot(direction);
    if denominator == 0.0 {
        return point.distance_to(segment_start);
    }
    let fraction = ((point - segment_start).dot(direction) / denominator).clamp(0.0, 1.0);
    point.distance_to(segment_start + direction * fraction)
}

fn arc_sagitta(radius: f64, angle: f64) -> f64 {
    radius * (1.0 - (angle * 0.5).cos())
}

fn cubic_derivative_roots(p0: f64, p1: f64, p2: f64, p3: f64) -> Vec<f64> {
    let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
    let b = 2.0 * (p0 - 2.0 * p1 + p2);
    let c = p1 - p0;
    if a.abs() <= f64::EPSILON {
        if b.abs() <= f64::EPSILON {
            return vec![];
        }
        return vec![-c / b];
    }
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return vec![];
    }
    let root = discriminant.sqrt();
    vec![(-b + root) / (2.0 * a), (-b - root) / (2.0 * a)]
}

fn normalize_angle(angle: f64) -> f64 {
    angle.rem_euclid(TAU)
}
fn angle_on_arc(angle: f64, start: f64, sweep: f64) -> bool {
    if sweep.abs() >= TAU - 1e-14 {
        return true;
    }
    if sweep >= 0.0 {
        normalize_angle(angle - start) <= sweep + 1e-14
    } else {
        normalize_angle(start - angle) <= -sweep + 1e-14
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds2 {
    pub min: Point2,
    pub max: Point2,
}
impl Bounds2 {
    pub fn from_points(points: &[Point2]) -> Result<Self> {
        let Some(first) = points.first().copied() else {
            return Err(GeometryError::DegenerateLoop { loop_index: 0 });
        };
        first.validate()?;
        let mut min = first;
        let mut max = first;
        for point in points.iter().skip(1) {
            point.validate()?;
            min.x = min.x.min(point.x);
            min.y = min.y.min(point.y);
            max.x = max.x.max(point.x);
            max.y = max.y.max(point.y);
        }
        Ok(Self { min, max })
    }
    pub fn width(self) -> f64 {
        self.max.x - self.min.x
    }
    pub fn height(self) -> f64 {
        self.max.y - self.min.y
    }
    pub fn contains(self, point: Point2, tolerance: Tolerance) -> Result<bool> {
        self.min.validate()?;
        self.max.validate()?;
        point.validate()?;
        tolerance.validate()?;
        let epsilon = tolerance.for_scale(self.width().max(self.height()));
        Ok(point.x >= self.min.x - epsilon
            && point.x <= self.max.x + epsilon
            && point.y >= self.min.y - epsilon
            && point.y <= self.max.y + epsilon)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine2 {
    pub m11: f64,
    pub m12: f64,
    pub m21: f64,
    pub m22: f64,
    pub translation: Point2,
}
impl Affine2 {
    pub fn new(m11: f64, m12: f64, m21: f64, m22: f64, translation: Point2) -> Result<Self> {
        if [m11, m12, m21, m22].iter().any(|value| !value.is_finite()) {
            return Err(GeometryError::NonFinite {
                context: "affine matrix",
            });
        }
        Ok(Self {
            m11,
            m12,
            m21,
            m22,
            translation,
        })
    }
    pub fn identity() -> Self {
        Self {
            m11: 1.0,
            m12: 0.0,
            m21: 0.0,
            m22: 1.0,
            translation: Point2::origin(),
        }
    }
    pub fn scale(x: f64, y: f64) -> Result<Self> {
        Self::new(x, 0.0, 0.0, y, Point2::origin())
    }
    pub fn translation(x: f64, y: f64) -> Result<Self> {
        Self::new(1.0, 0.0, 0.0, 1.0, Point2::new(x, y)?)
    }
    pub fn rotation(radians: f64) -> Result<Self> {
        if !radians.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "rotation angle",
            });
        }
        Self::new(
            radians.cos(),
            -radians.sin(),
            radians.sin(),
            radians.cos(),
            Point2::origin(),
        )
    }
    pub fn determinant(self) -> f64 {
        self.m11 * self.m22 - self.m12 * self.m21
    }
    pub fn validate(self) -> Result<()> {
        self.translation.validate()?;
        if [self.m11, self.m12, self.m21, self.m22]
            .iter()
            .any(|value| !value.is_finite())
        {
            return Err(GeometryError::NonFinite {
                context: "affine matrix",
            });
        }
        Ok(())
    }
    pub fn apply(self, point: Point2) -> Result<Point2> {
        self.validate()?;
        point.validate()?;
        Point2::new(
            self.m11 * point.x + self.m12 * point.y + self.translation.x,
            self.m21 * point.x + self.m22 * point.y + self.translation.y,
        )
    }
    fn similarity_scale(self, tolerance: Tolerance) -> Result<f64> {
        let first = Point2::new(self.m11, self.m21)?;
        let second = Point2::new(self.m12, self.m22)?;
        let first_length = first.norm();
        let second_length = second.norm();
        let scale = (first_length + second_length) * 0.5;
        let epsilon = tolerance.for_scale(scale);
        if scale <= epsilon {
            return Err(GeometryError::DegenerateTransform);
        }
        if (first_length - second_length).abs() > epsilon
            || first.dot(second).abs() > epsilon * scale
        {
            return Err(GeometryError::NonSimilarityTransform);
        }
        Ok(scale)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Winding {
    Clockwise,
    CounterClockwise,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Polygon {
    outer: Vec<Point2>,
    holes: Vec<Vec<Point2>>,
}
impl Polygon {
    pub fn new(outer: Vec<Point2>, holes: Vec<Vec<Point2>>, tolerance: Tolerance) -> Result<Self> {
        tolerance.validate()?;
        validate_loop(&outer, 0, Winding::CounterClockwise, tolerance)?;
        for (index, hole) in holes.iter().enumerate() {
            validate_loop(hole, index + 1, Winding::Clockwise, tolerance)?;
        }
        for (hole_index, hole) in holes.iter().enumerate() {
            if loops_intersect(&outer, hole, tolerance)? {
                return Err(GeometryError::LoopIntersection {
                    first_loop: 0,
                    second_loop: hole_index + 1,
                });
            }
            if !strictly_inside(hole[0], &outer, tolerance) {
                return Err(GeometryError::HoleOutside { hole_index });
            }
            for (other_index, other) in holes.iter().take(hole_index).enumerate() {
                if loops_intersect(hole, other, tolerance)?
                    || strictly_inside(hole[0], other, tolerance)
                    || strictly_inside(other[0], hole, tolerance)
                {
                    return Err(GeometryError::OverlappingHoles {
                        first_hole: other_index,
                        second_hole: hole_index,
                    });
                }
            }
        }
        Ok(Self { outer, holes })
    }
    pub fn outer(&self) -> &[Point2] {
        &self.outer
    }
    pub fn holes(&self) -> &[Vec<Point2>] {
        &self.holes
    }
    pub fn outer_winding(&self) -> Winding {
        winding(&self.outer)
    }
    pub fn area(&self) -> Result<f64> {
        Ok(signed_area(&self.outer).abs()
            - self
                .holes
                .iter()
                .map(|hole| signed_area(hole).abs())
                .sum::<f64>())
    }
    pub fn bounds(&self) -> Result<Bounds2> {
        Bounds2::from_points(&self.outer)
    }
}

fn validate_loop(
    loop_points: &[Point2],
    index: usize,
    expected: Winding,
    tolerance: Tolerance,
) -> Result<()> {
    if loop_points.len() < 3 {
        return Err(GeometryError::DegenerateLoop { loop_index: index });
    }
    for point in loop_points {
        point.validate()?;
    }
    for point_index in 0..loop_points.len() {
        let next = loop_points[(point_index + 1) % loop_points.len()];
        if loop_points[point_index].distance_to(next)
            <= tolerance.for_scale(loop_points[point_index].norm().max(next.norm()))
        {
            return Err(GeometryError::DegenerateLoop { loop_index: index });
        }
    }
    if loop_self_intersects(loop_points, tolerance)? {
        return Err(GeometryError::SelfIntersection { loop_index: index });
    }
    let area = signed_area(loop_points);
    if area.abs() <= loop_area_tolerance(loop_points, tolerance) {
        return Err(GeometryError::DegenerateLoop { loop_index: index });
    }
    let actual = if area > 0.0 {
        Winding::CounterClockwise
    } else {
        Winding::Clockwise
    };
    if actual != expected {
        return Err(GeometryError::WrongWinding {
            loop_index: index,
            expected,
            actual,
        });
    }
    Ok(())
}

fn signed_area(loop_points: &[Point2]) -> f64 {
    loop_points
        .iter()
        .enumerate()
        .map(|(index, point)| point.cross(loop_points[(index + 1) % loop_points.len()]))
        .sum::<f64>()
        * 0.5
}
fn loop_area_tolerance(loop_points: &[Point2], tolerance: Tolerance) -> f64 {
    let coordinate_scale = loop_points
        .iter()
        .map(|point| point.norm())
        .fold(0.0, f64::max);
    let linear_scale = loop_points
        .iter()
        .enumerate()
        .map(|(index, point)| point.distance_to(loop_points[(index + 1) % loop_points.len()]))
        .fold(0.0, f64::max);
    tolerance.for_scale(coordinate_scale.max(linear_scale)) * linear_scale
}
fn winding(loop_points: &[Point2]) -> Winding {
    if signed_area(loop_points) >= 0.0 {
        Winding::CounterClockwise
    } else {
        Winding::Clockwise
    }
}
fn loop_self_intersects(points: &[Point2], tolerance: Tolerance) -> Result<bool> {
    for i in 0..points.len() {
        for j in (i + 1)..points.len() {
            if j == i + 1 || (i == 0 && j == points.len() - 1) {
                continue;
            }
            if segment_intersection(
                points[i],
                points[(i + 1) % points.len()],
                points[j],
                points[(j + 1) % points.len()],
                tolerance,
            )?
            .is_some()
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
fn loops_intersect(first: &[Point2], second: &[Point2], tolerance: Tolerance) -> Result<bool> {
    for (i, point) in first.iter().enumerate() {
        for (j, other) in second.iter().enumerate() {
            if segment_intersection(
                *point,
                first[(i + 1) % first.len()],
                *other,
                second[(j + 1) % second.len()],
                tolerance,
            )?
            .is_some()
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
fn strictly_inside(point: Point2, loop_points: &[Point2], tolerance: Tolerance) -> bool {
    if loop_points.iter().enumerate().any(|(i, start)| {
        point_on_segment(
            point,
            *start,
            loop_points[(i + 1) % loop_points.len()],
            tolerance,
        )
    }) {
        return false;
    }
    let mut inside = false;
    for (i, a) in loop_points.iter().enumerate() {
        let b = loop_points[(i + 1) % loop_points.len()];
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
    }
    inside
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SegmentIntersection {
    Point(Point2),
    Overlap { start: Point2, end: Point2 },
}

/// A tolerance-aware segment intersection.  It is not an exact-arithmetic predicate.
pub fn segment_intersection(
    a: Point2,
    b: Point2,
    c: Point2,
    d: Point2,
    tolerance: Tolerance,
) -> Result<Option<SegmentIntersection>> {
    a.validate()?;
    b.validate()?;
    c.validate()?;
    d.validate()?;
    tolerance.validate()?;
    let r = b - a;
    let s = d - c;
    let r_length = r.norm();
    let s_length = s.norm();
    let coordinate_scale = [a.norm(), b.norm(), c.norm(), d.norm(), r_length, s_length]
        .into_iter()
        .fold(0.0, f64::max);
    let epsilon = tolerance.for_scale(coordinate_scale);
    if r_length <= epsilon || s_length <= epsilon {
        return Ok(None);
    }
    let r_cross_s = r.cross(s);
    let c_minus_a = c - a;
    if r_cross_s.abs() <= epsilon * r_length.max(s_length) {
        if c_minus_a.cross(r).abs() > epsilon * r_length {
            return Ok(None);
        }
        let denominator = r.dot(r);
        let first = c_minus_a.dot(r) / denominator;
        let second = (d - a).dot(r) / denominator;
        let low = first.min(second).max(0.0);
        let high = first.max(second).min(1.0);
        if low > high + epsilon / r_length {
            return Ok(None);
        }
        let start = a + r * low;
        let end = a + r * high;
        if start.distance_to(end) <= epsilon {
            Ok(Some(SegmentIntersection::Point(start)))
        } else {
            Ok(Some(SegmentIntersection::Overlap { start, end }))
        }
    } else {
        let t = c_minus_a.cross(s) / r_cross_s;
        let u = c_minus_a.cross(r) / r_cross_s;
        if t < -epsilon / r_length
            || t > 1.0 + epsilon / r_length
            || u < -epsilon / s_length
            || u > 1.0 + epsilon / s_length
        {
            return Ok(None);
        }
        Ok(Some(SegmentIntersection::Point(a + r * t.clamp(0.0, 1.0))))
    }
}
fn point_on_segment(point: Point2, start: Point2, end: Point2, tolerance: Tolerance) -> bool {
    let segment = end - start;
    let segment_length = segment.norm();
    let coordinate_scale = [point.norm(), start.norm(), end.norm(), segment_length]
        .into_iter()
        .fold(0.0, f64::max);
    let epsilon = tolerance.for_scale(coordinate_scale);
    if segment_length <= epsilon {
        return point.distance_to(start) <= epsilon;
    }
    (point - start).cross(segment).abs() <= epsilon * segment_length
        && point.x >= start.x.min(end.x) - epsilon
        && point.x <= start.x.max(end.x) + epsilon
        && point.y >= start.y.min(end.y) - epsilon
        && point.y <= start.y.max(end.y) + epsilon
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeamDirection {
    Same,
    Reversed,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Easing {
    Linear,
    Power { exponent: f64 },
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeamCorrespondence {
    pub source_length: f64,
    pub target_length: f64,
    pub direction: SeamDirection,
    pub easing: Easing,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArclengthPair {
    pub source_arclength: f64,
    pub target_arclength: f64,
}

impl SeamCorrespondence {
    pub fn new(
        source_length: f64,
        target_length: f64,
        direction: SeamDirection,
        easing: Easing,
    ) -> Result<Self> {
        if !source_length.is_finite()
            || !target_length.is_finite()
            || source_length <= 0.0
            || target_length <= 0.0
        {
            return Err(GeometryError::NonFinite {
                context: "seam length",
            });
        }
        if let Easing::Power { exponent } = easing {
            if !exponent.is_finite() || exponent <= 0.0 {
                return Err(GeometryError::InvalidTolerance {
                    context: "easing exponent must be finite and positive",
                });
            }
        }
        Ok(Self {
            source_length,
            target_length,
            direction,
            easing,
        })
    }
    pub fn map_fraction(self, source_fraction: f64) -> Result<ArclengthPair> {
        if !source_fraction.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "seam fraction",
            });
        }
        if !(0.0..=1.0).contains(&source_fraction) {
            return Err(GeometryError::InvalidParameter {
                value: source_fraction,
            });
        }
        let eased = match self.easing {
            Easing::Linear => source_fraction,
            Easing::Power { exponent } => source_fraction.powf(exponent),
        };
        let target_fraction = match self.direction {
            SeamDirection::Same => eased,
            SeamDirection::Reversed => 1.0 - eased,
        };
        Ok(ArclengthPair {
            source_arclength: self.source_length * source_fraction,
            target_arclength: self.target_length * target_fraction,
        })
    }
}
