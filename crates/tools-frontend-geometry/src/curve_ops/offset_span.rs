//! Original nested-span offset transport. Numerical and topology evidence are separate.
use super::*;
use crate::boundary::{CurveLoop, DirectedCurve};
use crate::offset::{
    OffsetFinding, OffsetJoin, OffsetMappingKind, OffsetOptions, OffsetProfile, OffsetResult,
    offset_curve_chain,
};

#[derive(Debug, Clone, PartialEq)]
pub struct OffsetSpanInput {
    pub source: ComposedCurveSpan,
    /// Exact supplied piecewise-affine width law in physical metres. The first
    /// and last affine pieces extend outside their knots. This is not a claim
    /// about independently rounded knots in an earlier authored profile.
    pub profile: OffsetProfile,
    /// Bounds one unknown CONSTANT additive shift of the profile coordinate.
    /// It does not represent arbitrary pointwise or independently moved knots.
    pub origin_error_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginalOffsetTopology {
    /// Source and profile are mathematically identical to the existing kernel's
    /// inputs. Its findings still determine whether topology is qualified.
    SameAsMaterialized,
    /// Numerical curve transport does not establish original-offset topology.
    Unresolved,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffsetSpanTransport {
    pub position_error_m: f64,
    pub length_error_m: f64,
    pub source_coordinate_error_m: f64,
    pub width_error_m: f64,
    pub normal_error: f64,
    /// With respect to the source span's local parameter u in [0,1].
    pub normal_derivative_error: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComposedOffsetCorrespondence {
    pub source_span: usize,
    /// Retained kernel parameter interval in the materialized span's local u.
    /// Compose it with the retained input's base/fractions for provenance.
    pub local_interval: ParameterInterval,
    /// Derived bounded preview only; never replaces the nested source map.
    pub native_interval: ParameterInterval,
    pub native_parameter_error: f64,
    pub output_loop: usize,
    pub output_curve: usize,
    pub kind: OffsetMappingKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComposedOffsetResult {
    pub inputs: Vec<OffsetSpanInput>,
    pub restrictions: Vec<CurveRestriction>,
    /// Numerical errors include original-source, width, normal and join
    /// transport. Findings remain those of the materialized candidate.
    pub offset: OffsetResult,
    pub transports: Vec<OffsetSpanTransport>,
    pub correspondences: Vec<ComposedOffsetCorrespondence>,
    pub original_topology: OriginalOffsetTopology,
}

const WORK_LIMIT: usize = 131_072;
fn positive(value: f64) -> Result<f64> {
    if value.is_finite() && value >= 0. {
        Ok(value)
    } else {
        Err(limit("offset span finite bound", 0., value))
    }
}
fn sum(values: &[f64]) -> f64 {
    values
        .iter()
        .fold(I::exact(0.), |a, &b| a.add(I::exact(b)))
        .hi
}
fn product(a: f64, b: f64) -> f64 {
    I::exact(a).mul(I::exact(b)).hi
}
fn quotient(a: f64, b: f64) -> f64 {
    I::exact(a).div_positive(I::exact(b)).hi
}
fn abs_i(v: I) -> f64 {
    v.lo.abs().max(v.hi.abs())
}
fn ip_div(v: IP, s: I) -> IP {
    IP {
        x: v.x.div_positive(s),
        y: v.y.div_positive(s),
    }
}
fn ip_right(v: IP) -> IP {
    IP {
        x: v.y,
        y: I::exact(0.).sub(v.x),
    }
}
fn cross(a: IP, b: IP) -> I {
    a.x.mul(b.y).sub(a.y.mul(b.x))
}
fn point(v: IP) -> Result<(Point2, f64)> {
    if !v.x.finite() || !v.y.finite() {
        return Err(limit("offset span point arithmetic", 0., f64::INFINITY));
    }
    let p = Point2::new(v.x.midpoint(), v.y.midpoint())?;
    Ok((p, positive(v.sub(IP::exact(p)).norm().hi)?))
}
fn around(value: f64, error: f64) -> I {
    I::exact(value).add(I {
        lo: -error,
        hi: error,
    })
}
fn length_interval(r: &CurveRestriction) -> I {
    around(r.source_length.value, r.source_length.error_bound)
}

#[derive(Clone, Copy)]
struct Jets {
    speed_low: f64,
    speed_high: f64,
    acceleration: f64,
}
fn speed_low(controls: [IP; 3], depth: u32, max_depth: u32, remaining: &mut usize) -> Result<f64> {
    *remaining = remaining.checked_sub(1).ok_or_else(|| {
        limit(
            "offset span regularity work",
            WORK_LIMIT as f64,
            f64::INFINITY,
        )
    })?;
    let box_v = IP {
        x: I {
            lo: controls
                .iter()
                .map(|p| p.x.lo)
                .fold(f64::INFINITY, f64::min),
            hi: controls
                .iter()
                .map(|p| p.x.hi)
                .fold(f64::NEG_INFINITY, f64::max),
        },
        y: I {
            lo: controls
                .iter()
                .map(|p| p.y.lo)
                .fold(f64::INFINITY, f64::min),
            hi: controls
                .iter()
                .map(|p| p.y.hi)
                .fold(f64::NEG_INFINITY, f64::max),
        },
    };
    let low = box_v.norm().lo;
    if low > 0. {
        return Ok(low);
    }
    if depth >= max_depth {
        return Err(limit("offset span regularity depth", 0., f64::INFINITY));
    }
    let a = i_lerp(controls[0], controls[1], I::exact(0.5));
    let b = i_lerp(controls[1], controls[2], I::exact(0.5));
    let middle = i_lerp(a, b, I::exact(0.5));
    Ok(
        speed_low([controls[0], a, middle], depth + 1, max_depth, remaining)?.min(speed_low(
            [middle, b, controls[2]],
            depth + 1,
            max_depth,
            remaining,
        )?),
    )
}
fn jets(curve: &Curve, max_depth: u32, remaining: &mut usize) -> Result<Jets> {
    let result = match *curve {
        Curve::Line { start, end } => {
            let speed = IP::exact(end).sub(IP::exact(start)).norm();
            Jets {
                speed_low: speed.lo,
                speed_high: speed.hi,
                acceleration: 0.,
            }
        }
        Curve::CircularArc {
            radius,
            sweep_angle,
            ..
        } => {
            let speed = I::exact(radius).mul(I::exact(sweep_angle.abs()));
            Jets {
                speed_low: speed.lo,
                speed_high: speed.hi,
                acceleration: I::exact(radius).mul(I::exact(sweep_angle).square()).hi,
            }
        }
        Curve::Cubic { .. } => {
            let p = cubic_points(curve);
            let v = std::array::from_fn::<_, 3, _>(|i| p[i + 1].sub(p[i]).mul(I::exact(3.)));
            Jets {
                speed_low: speed_low(v, 0, max_depth, remaining)?,
                speed_high: v.iter().map(|p| p.norm().hi).fold(0., f64::max),
                acceleration: (0..2)
                    .map(|i| v[i + 1].sub(v[i]).mul(I::exact(2.)).norm().hi)
                    .fold(0., f64::max),
            }
        }
    };
    if result.speed_low <= 0. || !result.speed_high.is_finite() || !result.acceleration.is_finite()
    {
        return Err(limit("offset span regularity", 0., result.speed_low));
    }
    Ok(result)
}

#[derive(Clone)]
struct ProfileStats {
    slopes: Vec<I>,
    maximum_slope: f64,
    slope_variation: f64,
    maximum_width: f64,
}
fn profile_stats(profile: &OffsetProfile) -> Result<ProfileStats> {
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
            context: "offset span profile",
        });
    }
    if profile.knots[0].source_m != 0.
        || profile
            .knots
            .windows(2)
            .any(|k| k[1].source_m <= k[0].source_m)
    {
        return Err(GeometryError::InvalidParameter {
            value: profile.knots[0].source_m,
        });
    }
    let slopes = profile
        .knots
        .windows(2)
        .map(|k| {
            if k[1].distance_m == k[0].distance_m {
                I::exact(0.)
            } else {
                I::exact(k[1].distance_m)
                    .sub(I::exact(k[0].distance_m))
                    .div_positive(I::exact(k[1].source_m).sub(I::exact(k[0].source_m)))
            }
        })
        .collect::<Vec<_>>();
    if slopes.iter().any(|s| !s.finite()) {
        return Err(limit("offset span profile slope", 0., f64::INFINITY));
    }
    let maximum_slope = slopes.iter().map(|s| abs_i(*s)).fold(0., f64::max);
    let slope_variation = sum(&slopes
        .windows(2)
        .map(|s| abs_i(s[1].sub(s[0])))
        .collect::<Vec<_>>());
    let maximum_width = profile
        .knots
        .iter()
        .map(|k| k.distance_m.abs())
        .fold(0., f64::max);
    Ok(ProfileStats {
        slopes,
        maximum_slope,
        slope_variation,
        maximum_width,
    })
}
fn transport(
    input: &OffsetSpanInput,
    r: &CurveRestriction,
    j: Jets,
    stats: &ProfileStats,
) -> Result<OffsetSpanTransport> {
    let lower = I::exact(j.speed_low)
        .sub(I::exact(r.first_derivative_error_m))
        .lo;
    if lower <= 0. {
        return Err(limit("offset span original normal regularity", 0., lower));
    }
    let e1 = r.first_derivative_error_m;
    let normal = quotient(product(2., e1), lower).min(2.);
    let normal_derivative = sum(&[
        quotient(r.second_derivative_error_m, lower),
        quotient(product(product(2., j.acceleration), normal), lower),
        quotient(
            product(j.acceleration, e1),
            I::exact(lower).mul(I::exact(j.speed_low)).lo,
        ),
    ]);
    let coordinate = sum(&[e1, input.origin_error_m, r.source_length.error_bound]);
    let width_error = product(stats.maximum_slope, coordinate);
    let nominal_length = sum(&[r.source_length.value, r.source_length.error_bound, e1]);
    let outside = abs_i(
        I::exact(r.source_length.value).sub(I::exact(input.profile.knots.last().unwrap().source_m)),
    );
    let maximum_width = sum(&[
        stats.maximum_width,
        product(stats.maximum_slope, sum(&[outside, coordinate])),
    ]);
    let position = sum(&[
        r.position_error_m,
        product(maximum_width, normal),
        width_error,
    ]);
    // |s_C-s_D| <= E1 for every prefix. A slope discontinuity can change its
    // active side only in a physical interval of width 2*coordinate. Integrating
    // those intervals charges total slope variation, not sampled knot guesses.
    let length = sum(&[
        product(e1, sum(&[1., stats.maximum_slope])),
        product(product(2., coordinate), stats.slope_variation),
        product(product(stats.maximum_slope, nominal_length), normal),
        product(maximum_width, normal_derivative),
        product(width_error, quotient(j.acceleration, lower)),
    ]);
    Ok(OffsetSpanTransport {
        position_error_m: positive(position)?,
        length_error_m: positive(length)?,
        source_coordinate_error_m: positive(coordinate)?,
        width_error_m: positive(width_error)?,
        normal_error: positive(normal)?,
        normal_derivative_error: positive(normal_derivative)?,
    })
}

fn trig(angle: I, sine: bool) -> Result<I> {
    if !angle.finite() {
        return Err(limit("offset span arc argument", 0., f64::INFINITY));
    }
    let middle = angle.midpoint();
    let value = if sine { middle.sin() } else { middle.cos() };
    // Same explicit platform-transcendental model as the existing geometry API.
    let error = sum(&[
        angle.half_width(),
        product(64. * f64::EPSILON, 1. + middle.abs()),
    ]);
    Ok(around(value, error))
}
fn endpoint_jets(curve: &Curve, end: bool) -> Result<(IP, IP, IP)> {
    Ok(match *curve {
        Curve::Line { start, end: finish } => (
            IP::exact(if end { finish } else { start }),
            IP::exact(finish).sub(IP::exact(start)),
            IP::exact(Point2::origin()),
        ),
        Curve::Cubic { .. } => {
            let p = cubic_points(curve);
            let v = std::array::from_fn::<_, 3, _>(|i| p[i + 1].sub(p[i]).mul(I::exact(3.)));
            if end {
                (p[3], v[2], v[2].sub(v[1]).mul(I::exact(2.)))
            } else {
                (p[0], v[0], v[1].sub(v[0]).mul(I::exact(2.)))
            }
        }
        Curve::CircularArc {
            center,
            radius,
            start_angle,
            sweep_angle,
        } => {
            let angle = I::exact(start_angle).add(I::exact(if end { sweep_angle } else { 0. }));
            let unit = IP {
                x: trig(angle, false)?,
                y: trig(angle, true)?,
            };
            let v = IP {
                x: I::exact(0.).sub(unit.y),
                y: unit.x,
            }
            .mul(I::exact(radius).mul(I::exact(sweep_angle)));
            (
                IP::exact(center).add(unit.mul(I::exact(radius))),
                v,
                unit.mul(I::exact(-radius).mul(I::exact(sweep_angle).square())),
            )
        }
    })
}

#[derive(Clone, Copy)]
struct Endpoint {
    point: Point2,
    point_error: f64,
    center: Point2,
    center_error: f64,
    normal: Point2,
    normal_error: f64,
    width: f64,
    width_error: f64,
    width_zero: bool,
    direction: Point2,
    direction_error: f64,
    kernel_velocity: Point2,
    kernel_width: f64,
}
fn endpoint(
    input: &OffsetSpanInput,
    r: &CurveRestriction,
    j: Jets,
    stats: &ProfileStats,
    t: OffsetSpanTransport,
    end: bool,
) -> Result<Endpoint> {
    let (c, v, a) = endpoint_jets(&r.geometry, end)?;
    let speed = v.norm();
    if speed.lo <= 0. {
        return Err(limit("offset span endpoint source speed", 0., speed.lo));
    }
    let tangent = ip_div(v, speed);
    let normal_i = ip_right(tangent);
    let normal_prime = ip_right(ip_div(a.sub(tangent.mul(tangent.dot(a))), speed));
    let n = input.profile.knots.len();
    let index = if end { n - 2 } else { 0 };
    let knot = input.profile.knots[index];
    let slope = stats.slopes[index];
    let source_coordinate = if end {
        length_interval(r).add(I {
            lo: -r.first_derivative_error_m,
            hi: r.first_derivative_error_m,
        })
    } else {
        I::exact(0.)
    };
    let actual_coordinate = if end {
        length_interval(r)
    } else {
        I::exact(0.)
    }
    .add(I {
        lo: -input.origin_error_m,
        hi: input.origin_error_m,
    });
    if (!end && n > 2 && actual_coordinate.hi >= input.profile.knots[1].source_m)
        || (end && n > 2 && actual_coordinate.lo <= input.profile.knots[n - 2].source_m)
        || (end && n > 2 && source_coordinate.lo <= input.profile.knots[n - 2].source_m)
    {
        return Err(limit(
            "offset span endpoint profile slope unresolved",
            0.,
            t.source_coordinate_error_m,
        ));
    }
    let width_i =
        I::exact(knot.distance_m).add(slope.mul(source_coordinate.sub(I::exact(knot.source_m))));
    let q = c.add(normal_i.mul(width_i));
    // Q'=v+k*right(v)+w*N'; exact algebra avoids extra normalization error.
    let qprime = v.add(ip_right(v).mul(slope)).add(normal_prime.mul(width_i));
    let (offset_point, point_round) = point(q)?;
    let (center, center_round) = point(c)?;
    let (normal, normal_round) = point(normal_i)?;
    let (direction_mid, direction_round) = point(qprime)?;
    let lower = I::exact(j.speed_low)
        .sub(I::exact(r.first_derivative_error_m))
        .lo;
    let derivative_error = sum(&[
        product(r.first_derivative_error_m, sum(&[1., stats.maximum_slope])),
        product(
            t.width_error_m,
            quotient(sum(&[j.acceleration, r.second_derivative_error_m]), lower),
        ),
        product(abs_i(width_i), t.normal_derivative_error),
        direction_round,
    ]);
    let direction_low = IP::exact(direction_mid)
        .norm()
        .sub(I::exact(derivative_error))
        .lo;
    if direction_low <= 0. {
        return Err(limit(
            "offset span endpoint offset tangent",
            0.,
            direction_low,
        ));
    }
    let (direction, direction_normalize_error) = point(ip_div(
        IP::exact(direction_mid),
        IP::exact(direction_mid).norm(),
    ))?;
    Ok(Endpoint {
        point: offset_point,
        point_error: sum(&[point_round, t.position_error_m]),
        center,
        center_error: sum(&[center_round, r.position_error_m]),
        normal,
        normal_error: sum(&[normal_round, t.normal_error]),
        width: width_i.midpoint(),
        width_error: sum(&[width_i.half_width(), t.width_error_m]),
        width_zero: input.profile.knots.iter().all(|k| k.distance_m == 0.),
        direction,
        direction_error: sum(&[
            quotient(product(2., derivative_error), direction_low),
            direction_normalize_error,
        ]),
        kernel_velocity: Point2::origin(),
        kernel_width: 0.,
    })
}

fn include_kernel_endpoint(
    value: &mut Endpoint,
    curve: &Curve,
    profile: &OffsetProfile,
    end: bool,
    raw_point: Point2,
    options: OffsetOptions,
) -> Result<()> {
    // Reuse the actual native kernel arithmetic and its endpoint integration
    // budget. Tight exact-profile intervals alone cannot establish which side
    // of a discontinuous branch the kernel's coarser endpoint estimate chose.
    let (width, _, _) = crate::offset::endpoint_profile(curve, profile, end, options)?;
    let velocity = crate::offset::derivatives(curve, if end { 1. } else { 0. }).0;
    let (native_normal, native_normal_error) = point(ip_right(ip_div(
        IP::exact(velocity),
        IP::exact(velocity).norm(),
    )))?;
    let center = curve.evaluate(if end { 1. } else { 0. })?;
    let error_to = |a: Point2, b: Point2| positive(IP::exact(a).sub(IP::exact(b)).norm().hi);
    value.point_error = value.point_error.max(error_to(value.point, raw_point)?);
    value.center_error = value.center_error.max(error_to(value.center, center)?);
    value.normal_error = value.normal_error.max(sum(&[
        error_to(value.normal, native_normal)?,
        native_normal_error,
    ]));
    value.width_error = value
        .width_error
        .max(positive(abs_i(I::exact(width).sub(I::exact(value.width))))?);
    if matches!(options.join, OffsetJoin::Miter { .. }) {
        let (tangent, _) = crate::offset::endpoint_tangent(curve, profile, end, options)?;
        let (direction, direction_error) =
            point(ip_div(IP::exact(tangent), IP::exact(tangent).norm()))?;
        value.direction_error = value.direction_error.max(sum(&[
            error_to(value.direction, direction)?,
            direction_error,
        ]));
    }
    value.kernel_velocity = velocity;
    value.kernel_width = width;
    // This guard is already part of the native kernel's numerical certificate;
    // include it in endpoint branch boxes as well as the final error sum.
    let guard = crate::offset::arithmetic(curve)?;
    value.point_error = sum(&[value.point_error, guard]);
    value.center_error = sum(&[value.center_error, guard]);
    Ok(())
}

fn box_point(p: Point2, error: f64) -> IP {
    IP {
        x: around(p.x, error),
        y: around(p.y, error),
    }
}
fn signed_div(a: I, b: I) -> Result<I> {
    if b.lo > 0. {
        Ok(a.div_positive(b))
    } else if b.hi < 0. {
        Ok(I::exact(0.).sub(a).div_positive(I::exact(0.).sub(b)))
    } else {
        Err(limit("offset span join determinant", 0., f64::INFINITY))
    }
}
#[derive(Clone, Copy)]
struct JoinError {
    position: f64,
    length: f64,
}
fn bevel(a: Endpoint, b: Endpoint) -> JoinError {
    // Each endpoint box contains both mathematical materialized and original
    // endpoints; its diameter therefore bounds their pairwise difference.
    JoinError {
        position: product(2., a.point_error.max(b.point_error)),
        length: product(2., sum(&[a.point_error, b.point_error])),
    }
}
fn shared_source_junction(a: &OffsetSpanInput, b: &OffsetSpanInput) -> bool {
    a.source.curve == b.source.curve
        && a.source.base == b.source.base
        && a.source.fractions.end == b.source.fractions.start
        && a.source.fractions.end != a.source.fractions.start
        && b.source.fractions.end != b.source.fractions.start
        && (a.source.fractions.end > a.source.fractions.start)
            == (b.source.fractions.end > b.source.fractions.start)
}
fn structural_continuity(a: &OffsetSpanInput, b: &OffsetSpanInput) -> bool {
    shared_source_junction(a, b)
        && a.profile
            .knots
            .iter()
            .all(|k| k.distance_m == a.profile.knots[0].distance_m)
        && b.profile
            .knots
            .iter()
            .all(|k| k.distance_m == a.profile.knots[0].distance_m)
}
fn constant_width(input: &OffsetSpanInput) -> Option<f64> {
    let width = input.profile.knots.first()?.distance_m;
    input
        .profile
        .knots
        .iter()
        .all(|k| k.distance_m == width)
        .then_some(width)
}
fn structural_line_step(a: &OffsetSpanInput, b: &OffsetSpanInput) -> Option<(f64, f64)> {
    if !matches!(a.source.curve, Curve::Line { .. }) || !shared_source_junction(a, b) {
        return None;
    }
    Some((constant_width(a)?, constant_width(b)?))
}

fn native_bevel_bridge(raw: &OffsetResult, source: usize, next: usize) -> Result<bool> {
    let mut joins = raw
        .correspondences
        .iter()
        .filter(|m| m.source_curve == source && m.kind == OffsetMappingKind::Join);
    let Some(join) = joins.next() else {
        return Ok(false);
    };
    if joins.next().is_some() {
        return Ok(false);
    }
    let Curve::Line { start, end } = raw.loops[join.output_loop].curves[join.output_curve].curve
    else {
        return Ok(false);
    };
    let Some(last) = raw
        .correspondences
        .iter()
        .rfind(|m| m.source_curve == source && m.kind == OffsetMappingKind::Offset)
    else {
        return Ok(false);
    };
    let Some(first) = raw
        .correspondences
        .iter()
        .find(|m| m.source_curve == next && m.kind == OffsetMappingKind::Offset)
    else {
        return Ok(false);
    };
    Ok(start
        == raw.loops[last.output_loop].curves[last.output_curve]
            .curve
            .evaluate(1.)?
        && end
            == raw.loops[first.output_loop].curves[first.output_curve]
                .curve
                .evaluate(0.)?)
}

struct LineStepJoin<'a> {
    endpoints: (Endpoint, Endpoint),
    widths: (f64, f64),
    raw: &'a OffsetResult,
    source: usize,
    next: usize,
    omitted: bool,
    options: OffsetOptions,
}
fn line_step_join(join: LineStepJoin<'_>) -> Result<JoinError> {
    let (a, b) = join.endpoints;
    let (wa, wb) = join.widths;
    if matches!(join.options.join, OffsetJoin::Round)
        && wa != 0.
        && wb != 0.
        && wa.is_sign_positive() != wb.is_sign_positive()
    {
        return Err(limit(
            "offset span line-step round half-turn",
            join.options.positional_m,
            f64::INFINITY,
        ));
    }
    if join.omitted {
        // Exact original common point/normal makes the whole connector length
        // |wa-wb|. Charge it even when native arithmetic skipped the connector.
        let gap = positive(abs_i(I::exact(wa).sub(I::exact(wb))))?;
        let e = bevel(a, b);
        return Ok(JoinError {
            position: sum(&[e.position, gap]),
            length: sum(&[e.length, gap]),
        });
    }
    if matches!(join.options.join, OffsetJoin::Round) {
        return round_join(a, b, false);
    }
    let fallback =
        join.raw.findings.iter().any(
            |f| matches!(f,OffsetFinding::MiterLimit{source_curve} if *source_curve==join.source),
        );
    let native_concave =
        a.kernel_velocity.cross(b.kernel_velocity) * (a.kernel_width + b.kernel_width) < 0.;
    // The native concave-line path can also produce the same unclipped
    // bridge without a MiterLimit finding. Verify that branch and its actual
    // geometry; an accepted nonconcave miter is never admitted here.
    if (matches!(join.options.join, OffsetJoin::Miter { .. }) && !fallback && !native_concave)
        || !native_bevel_bridge(join.raw, join.source, join.next)?
    {
        return Err(limit(
            "offset span line-step native bridge unresolved",
            join.options.positional_m,
            f64::INFINITY,
        ));
    }
    // Constant widths on one exact original line produce parallel offsets.
    // Their prescribed miter fallback is the same straight connector as Bevel;
    // the verified native bridge is covered by endpoint-box diameters.
    Ok(bevel(a, b))
}
fn round_join(a: Endpoint, b: Endpoint, omitted: bool) -> Result<JoinError> {
    use std::f64::consts::PI;
    // A side that might change cannot define a stable signed radial direction.
    if (!a.width_zero && a.width.abs() <= a.width_error)
        || (!b.width_zero && b.width.abs() <= b.width_error)
    {
        return Err(limit(
            "offset span round width side",
            0.,
            a.width_error.max(b.width_error),
        ));
    }
    let ray_a = a.normal
        * if a.width_zero {
            b.width.signum()
        } else {
            a.width.signum()
        };
    let ray_b = b.normal
        * if b.width_zero {
            a.width.signum()
        } else {
            b.width.signum()
        };
    let norm_a = IP::exact(ray_a).norm().lo;
    let norm_b = IP::exact(ray_b).norm().lo;
    let low_a = I::exact(norm_a).sub(I::exact(a.normal_error)).lo;
    let low_b = I::exact(norm_b).sub(I::exact(b.normal_error)).lo;
    if low_a <= 0. || low_b <= 0. {
        return Err(limit("offset span round normal", 0., f64::INFINITY));
    }
    // This bound applies to non-unit stored midpoints as well as unit vectors.
    let theta_a = quotient(product(PI, a.normal_error), low_a);
    let theta_b = quotient(product(PI, b.normal_error), low_b);
    let angle_round = 256. * f64::EPSILON;
    let phi = ray_a.cross(ray_b).atan2(ray_a.dot(ray_b));
    let theta = sum(&[theta_a, theta_b, angle_round]);
    if I::exact(PI).sub(I::exact(phi.abs())).lo <= theta {
        return Err(limit("offset span round sweep branch", 0., theta));
    }
    let radius = a.width.abs().max(b.width.abs());
    let dr = a.width_error.max(b.width_error);
    let center = a.center_error;
    // Canonical outer-radius arc plus two (possibly zero) radial connectors.
    // Radius ordering and the equal-radius branch need no discrete decision.
    let arc_position = sum(&[center, dr, product(sum(&[radius, dr]), theta)]);
    let position = product(2., arc_position.max(a.point_error).max(b.point_error));
    let length = product(
        2.,
        sum(&[
            a.point_error,
            b.point_error,
            product(2., center),
            product(2. + PI, dr),
            a.width_error,
            b.width_error,
            product(radius, theta),
        ]),
    );
    if !omitted {
        return Ok(JoinError { position, length });
    }
    // If the kernel skipped a tiny gap, either a bevel/concave bridge or a
    // shortest round arc can appear under perturbation. Bound the entire join,
    // including its length, rather than assuming the skipped branch is stable.
    let center_gap = IP::exact(a.center).sub(IP::exact(b.center)).norm().hi;
    let radial_gap = abs_i(I::exact(a.width.abs()).sub(I::exact(b.width.abs())));
    let whole = sum(&[
        center_gap,
        radial_gap,
        product(sum(&[radius, dr]), sum(&[phi.abs(), theta])),
        length,
    ]);
    Ok(JoinError {
        position: sum(&[position, whole]),
        length: sum(&[length, whole]),
    })
}
fn miter_join(
    a: Endpoint,
    b: Endpoint,
    miter_limit: f64,
    raw_fallback: bool,
    omitted: bool,
) -> Result<JoinError> {
    let aa = box_point(a.point, a.point_error);
    let bb = box_point(b.point, b.point_error);
    let u = box_point(a.direction, a.direction_error);
    let v = box_point(b.direction, b.direction_error);
    let determinant = cross(u, v);
    let alpha = signed_div(cross(bb.sub(aa), v), determinant)?;
    let beta = signed_div(cross(bb.sub(aa), u), determinant)?;
    let intersection = aa.add(u.mul(alpha));
    let (_, p_error) = point(intersection)?;
    let reach = intersection.sub(box_point(a.center, a.center_error)).norm();
    let widths = I {
        lo: I::exact(a.width.abs())
            .sub(I::exact(a.width_error))
            .lo
            .max(I::exact(b.width.abs()).sub(I::exact(b.width_error)).lo)
            .max(0.),
        hi: sum(&[a.width.abs(), a.width_error]).max(sum(&[b.width.abs(), b.width_error])),
    };
    let allowed = widths.mul(I::exact(miter_limit));
    let position = product(2., p_error.max(a.point_error).max(b.point_error));
    let length = product(
        2.,
        sum(&[a.point_error, b.point_error, product(2., p_error)]),
    );
    if omitted {
        // A nearby well-conditioned intersection bounds both an absent join
        // and either emerging branch. Near-parallel omitted miters refuse in
        // signed_div instead of silently borrowing a bevel endpoint bound.
        let extent = sum(&[abs_i(alpha), abs_i(beta), length]);
        return Ok(JoinError {
            position: sum(&[position, extent]),
            length: sum(&[length, extent]),
        });
    }
    if raw_fallback {
        if alpha.hi < 0. || beta.lo > 0. || reach.lo > allowed.hi {
            return Ok(bevel(a, b));
        }
    } else if alpha.lo > 0. && beta.hi < 0. && reach.hi < allowed.lo {
        return Ok(JoinError { position, length });
    }
    if reach.hi < allowed.lo {
        // At a ray's zero parameter the miter becomes a bevel continuously.
        // Cover BOTH candidates rather than requiring a strictly positive
        // zero-width ray. Their Hausdorff distance is at most the nearer
        // endpoint's distance to P; length differs by at most twice that.
        // A miter-limit transition is still refused.
        let extra = intersection
            .sub(aa)
            .norm()
            .hi
            .min(intersection.sub(bb).norm().hi);
        return Ok(JoinError {
            position: sum(&[position, extra]),
            length: sum(&[length, product(2., extra)]),
        });
    }
    Err(limit("offset span miter decision unresolved", 0., p_error))
}

fn joins(
    inputs: &[OffsetSpanInput],
    restrictions: &[CurveRestriction],
    ends: &[(Endpoint, Endpoint)],
    raw: &OffsetResult,
    options: OffsetOptions,
) -> Result<JoinError> {
    let mut result = JoinError {
        position: 0.,
        length: 0.,
    };
    for i in 0..inputs.len() {
        let next = (i + 1) % inputs.len();
        let a = ends[i].1;
        let b = ends[next].0;
        let omitted = !raw
            .correspondences
            .iter()
            .any(|m| m.source_curve == i && m.kind == OffsetMappingKind::Join);
        let clipped = raw
            .correspondences
            .iter()
            .rfind(|m| m.source_curve == i && m.kind == OffsetMappingKind::Offset)
            .is_some_and(|m| m.source_interval.end != 1.)
            || raw
                .correspondences
                .iter()
                .find(|m| m.source_curve == next && m.kind == OffsetMappingKind::Offset)
                .is_some_and(|m| m.source_interval.start != 0.);
        if clipped {
            return Err(limit(
                "offset span concave clipping transport",
                options.positional_m,
                f64::INFINITY,
            ));
        }
        let error = if a.width_zero && b.width_zero {
            let mut e = bevel(a, b);
            if omitted {
                let gap = IP::exact(a.point).sub(IP::exact(b.point)).norm().hi;
                e.position = sum(&[e.position, gap]);
                e.length = sum(&[e.length, gap]);
            }
            e
        } else if omitted && structural_continuity(&inputs[i], &inputs[next]) {
            bevel(a, b)
        } else if let Some(widths) = structural_line_step(&inputs[i], &inputs[next]) {
            line_step_join(LineStepJoin {
                endpoints: (a, b),
                widths,
                raw,
                source: i,
                next,
                omitted,
                options,
            })?
        } else {
            let turn = cross(
                box_point(a.normal, a.normal_error),
                box_point(b.normal, b.normal_error),
            )
            .mul(around(a.width, a.width_error).add(around(b.width, b.width_error)));
            let both_lines = matches!(restrictions[i].geometry, Curve::Line { .. })
                && matches!(restrictions[next].geometry, Curve::Line { .. });
            let kernel_concave =
                a.kernel_velocity.cross(b.kernel_velocity) * (a.kernel_width + b.kernel_width) < 0.;
            if !omitted && kernel_concave != (turn.hi < 0.) {
                return Err(limit(
                    "offset span native concavity decision mismatch",
                    options.positional_m,
                    f64::INFINITY,
                ));
            }
            if !omitted && turn.hi < 0. {
                if both_lines {
                    return Err(limit(
                        "offset span concave line join transport",
                        options.positional_m,
                        f64::INFINITY,
                    ));
                }
                // The existing curved concave candidate is an explicit bridge
                // with an unresolved-topology finding, retained unchanged.
                bevel(a, b)
            } else {
                match options.join {
                    OffsetJoin::Bevel => {
                        if both_lines && turn.lo <= 0. {
                            return Err(limit(
                                "offset span possible concave clipping",
                                options.positional_m,
                                f64::INFINITY,
                            ));
                        }
                        let mut e = bevel(a, b);
                        if omitted {
                            let gap = IP::exact(a.point).sub(IP::exact(b.point)).norm().hi;
                            e.position = sum(&[e.position, gap]);
                            e.length = sum(&[e.length, gap]);
                        }
                        e
                    }
                    OffsetJoin::Round => {
                        if omitted && both_lines && turn.lo <= 0. {
                            return Err(limit(
                                "offset span possible omitted concave clipping",
                                options.positional_m,
                                f64::INFINITY,
                            ));
                        }
                        if !omitted && turn.lo <= 0. {
                            return Err(limit(
                                "offset span round concavity unresolved",
                                options.positional_m,
                                f64::INFINITY,
                            ));
                        }
                        round_join(a, b, omitted)?
                    }
                    OffsetJoin::Miter { limit: miter_limit } => {
                        if !omitted && turn.lo <= 0. {
                            return Err(limit(
                                "offset span miter concavity unresolved",
                                options.positional_m,
                                f64::INFINITY,
                            ));
                        }
                        let fallback=raw.findings.iter().any(|f|matches!(f,OffsetFinding::MiterLimit{source_curve} if *source_curve==i));
                        miter_join(a, b, miter_limit, fallback, omitted)?
                    }
                }
            }
        };
        result.position = result.position.max(positive(error.position)?);
        result.length = sum(&[result.length, positive(error.length)?]);
    }
    Ok(result)
}

fn correspondences(
    inputs: &[OffsetSpanInput],
    raw: &OffsetResult,
) -> Result<Vec<ComposedOffsetCorrespondence>> {
    raw.correspondences
        .iter()
        .map(|m| {
            let source = &inputs[m.source_curve].source;
            let base_width = I::exact(source.base.end).sub(I::exact(source.base.start));
            let fraction_width =
                I::exact(source.fractions.end).sub(I::exact(source.fractions.start));
            let at = |u: f64| {
                I::exact(source.base.start).add(
                    base_width
                        .mul(I::exact(source.fractions.start).add(fraction_width.mul(I::exact(u)))),
                )
            };
            let a = at(m.source_interval.start);
            let b = at(m.source_interval.end);
            if !a.finite() || !b.finite() {
                return Err(limit(
                    "offset span native map arithmetic",
                    0.,
                    f64::INFINITY,
                ));
            }
            let start = a.midpoint().clamp(0., 1.);
            let end = b.midpoint().clamp(0., 1.);
            let error = abs_i(a.sub(I::exact(start))).max(abs_i(b.sub(I::exact(end))));
            Ok(ComposedOffsetCorrespondence {
                source_span: m.source_curve,
                local_interval: m.source_interval,
                native_interval: ParameterInterval { start, end },
                native_parameter_error: positive(error)?,
                output_loop: m.output_loop,
                output_curve: m.output_curve,
                kind: m.kind,
            })
        })
        .collect()
}

/// Offsets exact original nested spans using exact supplied resolved profiles.
/// A returned candidate retains the source maps and bounds numerical position
/// and total length error against those original spans, including whole-span
/// normal/width transport and conditioned authored joins. Preview native
/// intervals are derived enclosures; they are never the source authority.
///
/// Nonzero restriction/profile transport leaves original topology unresolved.
/// Collapse reconnection, concave line clipping, unstable miter/round decisions,
/// and unproved regularity explicitly refuse with `NumericalLimit`. Existing
/// kernel limitations also remain visible. Exact identity inputs preserve the
/// existing kernel result, including its unresolved/collapse findings.
pub fn offset_composed_curve_chain(
    inputs: &[OffsetSpanInput],
    options: OffsetOptions,
) -> Result<ComposedOffsetResult> {
    valid_error(options.positional_m)?;
    valid_error(options.length_m)?;
    if options.max_depth > 48 {
        return Err(GeometryError::InvalidTolerance {
            context: "offset span depth must be at most 48",
        });
    }
    if let OffsetJoin::Miter { limit: miter_limit } = options.join {
        if !miter_limit.is_finite() || miter_limit < 1. {
            return Err(GeometryError::InvalidTolerance {
                context: "offset span miter limit must be finite and at least one",
            });
        }
    }
    if inputs.is_empty() {
        return Err(GeometryError::DegenerateLoop { loop_index: 0 });
    }
    if inputs.len() > 4096 {
        return Err(limit("offset span input work", 4096., inputs.len() as f64));
    }
    let mut total_knots = 0usize;
    for input in inputs {
        if !input.origin_error_m.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "offset span profile origin",
            });
        }
        if input.origin_error_m < 0. {
            return Err(GeometryError::InvalidParameter {
                value: input.origin_error_m,
            });
        }
        total_knots = total_knots
            .checked_add(input.profile.knots.len())
            .ok_or_else(|| limit("offset span profile work", WORK_LIMIT as f64, f64::INFINITY))?;
        if total_knots > WORK_LIMIT {
            return Err(limit(
                "offset span profile work",
                WORK_LIMIT as f64,
                total_knots as f64,
            ));
        }
    }
    let stats = inputs
        .iter()
        .map(|i| profile_stats(&i.profile))
        .collect::<Result<Vec<_>>>()?;
    let maximum_slope = stats.iter().map(|s| s.maximum_slope).fold(0., f64::max);
    let restriction_budget = options.positional_m.min(options.length_m)
        / (128. * inputs.len() as f64 * (1. + maximum_slope));
    valid_error(restriction_budget)?;
    let restrictions = inputs
        .iter()
        .map(|i| restrict_composed_curve(&i.source, restriction_budget, options.max_depth))
        .collect::<Result<Vec<_>>>()?;
    let identical = inputs.iter().zip(&restrictions).all(|(i, r)| {
        i.origin_error_m == 0.
            && r.position_error_m == 0.
            && r.first_derivative_error_m == 0.
            && r.second_derivative_error_m == 0.
    });
    let chain = CurveLoop {
        curves: restrictions
            .iter()
            .map(|r| DirectedCurve {
                curve: r.geometry.clone(),
                reversed: false,
            })
            .collect(),
    };
    let profiles = inputs.iter().map(|i| i.profile.clone()).collect::<Vec<_>>();
    let kernel_options = if identical {
        options
    } else {
        OffsetOptions {
            positional_m: options.positional_m * 0.5,
            length_m: options.length_m * 0.5,
            ..options
        }
    };
    let mut raw = offset_curve_chain(&chain, &profiles, kernel_options)?;
    let mut transports = Vec::with_capacity(inputs.len());
    if identical {
        for r in &restrictions {
            transports.push(OffsetSpanTransport {
                position_error_m: 0.,
                length_error_m: 0.,
                source_coordinate_error_m: r.source_length.error_bound,
                width_error_m: 0.,
                normal_error: 0.,
                normal_derivative_error: 0.,
            });
        }
    } else {
        if raw
            .findings
            .iter()
            .any(|f| matches!(f, OffsetFinding::Collapsed { .. }))
        {
            return Err(limit(
                "offset span collapsed-group transport",
                options.positional_m,
                f64::INFINITY,
            ));
        }
        let mut remaining = WORK_LIMIT;
        let mut ends = Vec::with_capacity(inputs.len());
        for (index, ((input, r), s)) in inputs.iter().zip(&restrictions).zip(&stats).enumerate() {
            let j = jets(&r.geometry, options.max_depth, &mut remaining)?;
            let t = transport(input, r, j, s)?;
            let mut start = endpoint(input, r, j, s, t, false)?;
            let mut end = endpoint(input, r, j, s, t, true)?;
            let first = raw
                .correspondences
                .iter()
                .find(|m| m.source_curve == index && m.kind == OffsetMappingKind::Offset)
                .ok_or_else(|| limit("offset span missing source group", 0., f64::INFINITY))?;
            let last = raw
                .correspondences
                .iter()
                .rfind(|m| m.source_curve == index && m.kind == OffsetMappingKind::Offset)
                .unwrap();
            let first_point = raw.loops[first.output_loop].curves[first.output_curve]
                .curve
                .evaluate(0.)?;
            let last_point = raw.loops[last.output_loop].curves[last.output_curve]
                .curve
                .evaluate(1.)?;
            include_kernel_endpoint(
                &mut start,
                &r.geometry,
                &input.profile,
                false,
                first_point,
                kernel_options,
            )?;
            include_kernel_endpoint(
                &mut end,
                &r.geometry,
                &input.profile,
                true,
                last_point,
                kernel_options,
            )?;
            ends.push((start, end));
            transports.push(t);
        }
        let join_error = joins(inputs, &restrictions, &ends, &raw, options)?;
        let span_position = transports
            .iter()
            .map(|t| t.position_error_m)
            .fold(0., f64::max);
        let span_length = sum(&transports
            .iter()
            .map(|t| t.length_error_m)
            .collect::<Vec<_>>());
        raw.positional_error_m = positive(sum(&[
            raw.positional_error_m,
            span_position.max(join_error.position),
        ]))?;
        raw.length_error_m = positive(sum(&[raw.length_error_m, span_length, join_error.length]))?;
        if raw.positional_error_m > options.positional_m || raw.length_error_m > options.length_m {
            return Err(limit(
                "offset span aggregate transport",
                options.positional_m.min(options.length_m),
                raw.positional_error_m.max(raw.length_error_m),
            ));
        }
    }
    let correspondences = correspondences(inputs, &raw)?;
    Ok(ComposedOffsetResult {
        inputs: inputs.to_vec(),
        restrictions,
        offset: raw,
        transports,
        correspondences,
        original_topology: if identical {
            OriginalOffsetTopology::SameAsMaterialized
        } else {
            OriginalOffsetTopology::Unresolved
        },
    })
}
