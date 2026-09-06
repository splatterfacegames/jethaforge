//! Whole-interval native materialization of an exact nested affine source map.
use super::*;

/// The mathematical source is `curve(base.start + (base.end-base.start) *
/// (fractions.start + (fractions.end-fractions.start)*u))`, for `u` in [0,1].
/// Each stored float denotes its exact binary value. Keeping the two directed
/// intervals avoids redefining the source by rounded composed endpoints.
#[derive(Debug, Clone, PartialEq)]
pub struct ComposedCurveSpan {
    pub curve: Curve,
    pub base: ParameterInterval,
    pub fractions: ParameterInterval,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveRestriction {
    pub source: ComposedCurveSpan,
    /// A native curve parameterized on [0,1], approximating the declared source.
    pub geometry: Curve,
    /// Supremum Euclidean source/materialized position difference on [0,1].
    pub position_error_m: f64,
    /// Supremum difference of first derivatives with respect to local u.
    pub first_derivative_error_m: f64,
    /// Supremum difference of second derivatives with respect to local u.
    pub second_derivative_error_m: f64,
    /// Original nested-source arclength, including composition and integration.
    pub source_length: LengthEstimate,
}

fn magnitude(value: I) -> f64 {
    value.lo.abs().max(value.hi.abs())
}
fn midpoint(point: IP) -> Result<Point2> {
    if !point.x.finite() || !point.y.finite() {
        return Err(limit(
            "curve restriction control arithmetic",
            0.,
            f64::INFINITY,
        ));
    }
    Point2::new(point.x.midpoint(), point.y.midpoint())
}
fn difference(original: IP, materialized: IP) -> f64 {
    original.sub(materialized).norm().hi
}
fn at(base: ParameterInterval, width: I, fraction: f64) -> I {
    if fraction == 0. {
        I::exact(base.start)
    } else if fraction == 1. {
        I::exact(base.end)
    } else if base.start == 0. && base.end == 1. {
        I::exact(fraction)
    } else {
        I::exact(base.start).add(width.mul(I::exact(fraction)))
    }
}
fn blossom(points: [IP; 4], a: I, b: I, c: I) -> IP {
    let first = std::array::from_fn::<_, 3, _>(|i| i_lerp(points[i], points[i + 1], a));
    i_lerp(
        i_lerp(first[0], first[1], b),
        i_lerp(first[1], first[2], b),
        c,
    )
}
fn quadratic(points: [IP; 3], a: I, b: I) -> IP {
    i_lerp(
        i_lerp(points[0], points[1], a),
        i_lerp(points[1], points[2], a),
        b,
    )
}

/// Materializes a declared nested span and bounds position, first derivative and
/// second derivative error over its entire local [0,1] domain. Every returned
/// error and the original-length half-width must fit `error_m`.
///
/// Polynomial restrictions use interval Bernstein blossoms and the factored
/// chain-rule width. Derivative bounds compare original derivative blossoms to
/// the materialized derivative controls, rather than subtracting two rounded
/// composed endpoints and treating the result as authoritative. Arc bounds use
/// interval angle/sweep arithmetic and the global Lipschitz bound of the unit
/// circle. No finite sample set is used as a certificate.
///
/// Bounds compare the mathematical curves represented by the stored floats;
/// evaluating `geometry` numerically introduces its own additional arithmetic
/// error. This certificate alone does not establish regularity, a normal, an
/// offset, topology, or the conditioning of a join. Such consumers must transport
/// all derivative and coordinate uncertainties through their own predicates.
/// Length integration has the existing 262,144-node bound; other work is fixed.
pub fn restrict_composed_curve(
    source: &ComposedCurveSpan,
    error_m: f64,
    max_depth: u32,
) -> Result<CurveRestriction> {
    source.curve.validate()?;
    valid_interval(source.base)?;
    valid_interval(source.fractions)?;
    valid_error(error_m)?;
    if max_depth > 64 {
        return Err(GeometryError::InvalidTolerance {
            context: "curve restriction depth must be at most 64",
        });
    }
    let source_length = composed_interval_length(
        &source.curve,
        source.base,
        source.fractions,
        error_m,
        max_depth,
    )?;
    let identity = (source.base.start == 0.
        && source.base.end == 1.
        && source.fractions.start == 0.
        && source.fractions.end == 1.)
        || (source.base.start == 1.
            && source.base.end == 0.
            && source.fractions.start == 1.
            && source.fractions.end == 0.);
    if identity {
        return Ok(CurveRestriction {
            source: source.clone(),
            geometry: source.curve.clone(),
            position_error_m: 0.,
            first_derivative_error_m: 0.,
            second_derivative_error_m: 0.,
            source_length,
        });
    }
    let base_width = I::exact(source.base.end).sub(I::exact(source.base.start));
    let width =
        base_width.mul(I::exact(source.fractions.end).sub(I::exact(source.fractions.start)));
    let u = at(source.base, base_width, source.fractions.start);
    let v = at(source.base, base_width, source.fractions.end);
    if !width.finite() || !u.finite() || !v.finite() {
        return Err(limit(
            "curve restriction parameter arithmetic",
            error_m,
            f64::INFINITY,
        ));
    }
    let (geometry, position_error_m, first_derivative_error_m, second_derivative_error_m) =
        match source.curve {
            Curve::Line { start, end } => {
                let a = i_lerp(IP::exact(start), IP::exact(end), u);
                let b = i_lerp(IP::exact(start), IP::exact(end), v);
                let materialized = [midpoint(a)?, midpoint(b)?];
                let first = IP::exact(end).sub(IP::exact(start)).mul(width);
                let actual_first = IP::exact(materialized[1]).sub(IP::exact(materialized[0]));
                (
                    Curve::line(materialized[0], materialized[1]),
                    difference(a, IP::exact(materialized[0]))
                        .max(difference(b, IP::exact(materialized[1]))),
                    difference(first, actual_first),
                    0.,
                )
            }
            Curve::Cubic { .. } => {
                let points = cubic_points(&source.curve);
                let controls = [
                    blossom(points, u, u, u),
                    blossom(points, u, u, v),
                    blossom(points, u, v, v),
                    blossom(points, v, v, v),
                ];
                let materialized = [
                    midpoint(controls[0])?,
                    midpoint(controls[1])?,
                    midpoint(controls[2])?,
                    midpoint(controls[3])?,
                ];
                let q = std::array::from_fn::<_, 3, _>(|i| {
                    points[i + 1].sub(points[i]).mul(I::exact(3.))
                });
                let first = [quadratic(q, u, u), quadratic(q, u, v), quadratic(q, v, v)]
                    .map(|value| value.mul(width));
                let actual_first = std::array::from_fn::<_, 3, _>(|i| {
                    IP::exact(materialized[i + 1])
                        .sub(IP::exact(materialized[i]))
                        .mul(I::exact(3.))
                });
                let acceleration = [
                    q[1].sub(q[0]).mul(I::exact(2.)),
                    q[2].sub(q[1]).mul(I::exact(2.)),
                ];
                let second = [
                    i_lerp(acceleration[0], acceleration[1], u),
                    i_lerp(acceleration[0], acceleration[1], v),
                ]
                .map(|value| value.mul(width.square()));
                let actual_second = std::array::from_fn::<_, 2, _>(|i| {
                    actual_first[i + 1].sub(actual_first[i]).mul(I::exact(2.))
                });
                let position = (0..4)
                    .map(|i| difference(controls[i], IP::exact(materialized[i])))
                    .fold(0., f64::max);
                let first_error = (0..3)
                    .map(|i| difference(first[i], actual_first[i]))
                    .fold(0., f64::max);
                let second_error = (0..2)
                    .map(|i| difference(second[i], actual_second[i]))
                    .fold(0., f64::max);
                (
                    Curve::cubic(
                        materialized[0],
                        materialized[1],
                        materialized[2],
                        materialized[3],
                    ),
                    position,
                    first_error,
                    second_error,
                )
            }
            Curve::CircularArc {
                center,
                radius,
                start_angle,
                sweep_angle,
            } => {
                let start = I::exact(start_angle).add(I::exact(sweep_angle).mul(u));
                let sweep = I::exact(sweep_angle).mul(width);
                if !start.finite() || !sweep.finite() {
                    return Err(limit(
                        "curve restriction arc arithmetic",
                        error_m,
                        f64::INFINITY,
                    ));
                }
                let start_mid = start.midpoint();
                // The exact restricted sweep cannot exceed the validated
                // original sweep. Outward interval arithmetic can move its
                // midpoint just beyond a full turn; choose a legal native
                // representative, then bound its actual difference below.
                let sweep_mid = sweep
                    .midpoint()
                    .clamp(-std::f64::consts::TAU, std::f64::consts::TAU);
                let angle_start = start.sub(I::exact(start_mid));
                let angle_end = start
                    .add(sweep)
                    .sub(I::exact(start_mid).add(I::exact(sweep_mid)));
                let angle_error = magnitude(angle_start).max(magnitude(angle_end)).min(2.);
                let position = I::exact(radius).mul(I::exact(angle_error)).hi;
                let first = I::exact(radius)
                    .mul(
                        I::exact(magnitude(sweep.sub(I::exact(sweep_mid))))
                            .add(I::exact(sweep_mid.abs()).mul(I::exact(angle_error))),
                    )
                    .hi;
                let second = I::exact(radius)
                    .mul(
                        I::exact(magnitude(sweep.square().sub(I::exact(sweep_mid).square())))
                            .add(I::exact(sweep_mid).square().mul(I::exact(angle_error))),
                    )
                    .hi;
                (
                    Curve::circular_arc(center, radius, start_mid, sweep_mid)?,
                    position,
                    first,
                    second,
                )
            }
        };
    geometry.validate()?;
    for (operation, error) in [
        ("curve restriction position", position_error_m),
        (
            "curve restriction first derivative",
            first_derivative_error_m,
        ),
        (
            "curve restriction second derivative",
            second_derivative_error_m,
        ),
    ] {
        if !error.is_finite() || error > error_m {
            return Err(limit(operation, error_m, error));
        }
    }
    Ok(CurveRestriction {
        source: source.clone(),
        geometry,
        position_error_m,
        first_derivative_error_m,
        second_derivative_error_m,
        source_length,
    })
}
