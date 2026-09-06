//! Length of a declared nested affine parameter map, without rounded endpoints.
use super::*;

/// Measure the original curve over the exact declared nested parameter map
/// `base.start + (base.end-base.start) * fractions(t)`, where `fractions(t)`
/// traverses its directed interval affinely. All input floats denote their exact
/// binary values. Neither composed endpoint is first rounded into a new source
/// interval. The returned enclosure includes composition and integration error.
///
/// Line/arc spans retain the factored interval width. Cubics restrict the original
/// derivative's Bernstein blossom and apply the factored chain-rule width before
/// bounded global length refinement, avoiding nearly equal world-point subtraction.
/// Invalid inputs and unattainable arithmetic/depth/work budgets return errors.
pub fn composed_interval_length(
    curve: &Curve,
    base: ParameterInterval,
    fractions: ParameterInterval,
    error_m: f64,
    max_depth: u32,
) -> Result<LengthEstimate> {
    curve.validate()?;
    valid_interval(base)?;
    valid_interval(fractions)?;
    valid_error(error_m)?;
    // These exact algebraic identities preserve the existing original-interval
    // path, including its certificates; they do not round a composed endpoint.
    if (fractions.start == 0. && fractions.end == 1.)
        || (fractions.start == 1. && fractions.end == 0.)
    {
        return interval_length(curve, base, error_m, max_depth);
    }

    let base_width = I::exact(base.end).sub(I::exact(base.start));
    let fraction_width = I::exact(fractions.end).sub(I::exact(fractions.start));
    let width = base_width.mul(fraction_width);
    let positive_width = I::exact(base.start.max(base.end))
        .sub(I::exact(base.start.min(base.end)))
        .mul(
            I::exact(fractions.start.max(fractions.end))
                .sub(I::exact(fractions.start.min(fractions.end))),
        );
    let bounds = match *curve {
        Curve::Line { start, end } => IP::exact(end)
            .sub(IP::exact(start))
            .norm()
            .mul(positive_width),
        Curve::CircularArc {
            radius,
            sweep_angle,
            ..
        } => I::exact(radius)
            .mul(I::exact(sweep_angle.abs()))
            .mul(positive_width),
        Curve::Cubic { .. } => {
            let at = |fraction: f64| {
                if base.start == 0. && base.end == 1. {
                    I::exact(fraction)
                } else if fraction == 0. {
                    I::exact(base.start)
                } else if fraction == 1. {
                    I::exact(base.end)
                } else {
                    I::exact(base.start).add(base_width.mul(I::exact(fraction)))
                }
            };
            let (u, v) = (at(fractions.start), at(fractions.end));
            let p = cubic_points(curve);
            let q: [IP; 3] = std::array::from_fn(|i| p[i + 1].sub(p[i]).mul(I::exact(3.)));
            let blossom = |a: I, b: I| i_lerp(i_lerp(q[0], q[1], a), i_lerp(q[1], q[2], a), b);
            let restricted = [blossom(u, u), blossom(u, v), blossom(v, v)].map(|q| q.mul(width));
            cubic_derivative_length_with_work_limit(restricted, error_m, max_depth, 262_144)?
        }
    };
    if !bounds.finite() || bounds.lo > bounds.hi || bounds.half_width() > error_m {
        return Err(limit(
            "composed interval length roundoff",
            error_m,
            bounds.half_width(),
        ));
    }
    Ok(LengthEstimate {
        value: bounds.midpoint(),
        error_bound: bounds.half_width(),
    })
}
