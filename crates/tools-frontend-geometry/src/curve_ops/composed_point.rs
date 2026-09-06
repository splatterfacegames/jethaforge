//! Certified locations on an original curve under a nested affine parameter map.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComposedPointEstimate {
    /// Rounded parameter on the original curve. It is not clamped to rounded
    /// declared-span endpoints; its signed-traversal residual is certified below.
    pub parameter: f64,
    /// Midpoint of a certified original-curve evaluation enclosure at parameter.
    pub point: Point2,
    /// Absolute directed arclength residual of the rounded native parameter,
    /// measured from the exact nested start against the requested distance.
    pub arclength_error_m: f64,
    /// Distance bound from point to the exact requested arclength location,
    /// including original-curve evaluation error.
    pub position_error_m: f64,
}

const WORK_LIMIT: usize = 262_144;

struct Query<'a> {
    curve: &'a Curve,
    base: ParameterInterval,
    fractions: ParameterInterval,
    search: LengthSearch,
    remaining: usize,
}
impl Query<'_> {
    fn charge(&mut self, work: usize) -> Result<()> {
        self.remaining = self.remaining.checked_sub(work).ok_or_else(|| {
            limit(
                "composed point work budget",
                self.search.error_m,
                f64::INFINITY,
            )
        })?;
        Ok(())
    }

    /// Enclosure of the exact declared affine composition, with exact identities
    /// retained at full source maps and declared base endpoints.
    fn parameter(&self, fraction: f64) -> I {
        if self.base.start == 0. && self.base.end == 1. {
            I::exact(fraction)
        } else if fraction == 0. {
            I::exact(self.base.start)
        } else if fraction == 1. {
            I::exact(self.base.end)
        } else {
            I::exact(self.base.start).add(
                I::exact(self.base.end)
                    .sub(I::exact(self.base.start))
                    .mul(I::exact(fraction)),
            )
        }
    }

    /// Prefix of the exact declared map, using the same original-derivative
    /// blossom as composed_interval_length. No rounded source trim is measured.
    fn prefix(&mut self, fraction: f64) -> Result<I> {
        if fraction == self.fractions.start {
            return Ok(I::exact(0.));
        }
        let error = self.search.error_m * 0.125;
        if error == 0. {
            return Err(limit(
                "composed point integration precision",
                self.search.error_m,
                f64::MIN_POSITIVE,
            ));
        }
        let base_width = I::exact(self.base.end).sub(I::exact(self.base.start));
        let width = base_width.mul(I::exact(fraction).sub(I::exact(self.fractions.start)));
        let positive_width = I::exact(self.base.start.max(self.base.end))
            .sub(I::exact(self.base.start.min(self.base.end)))
            .mul(
                I::exact(fraction.max(self.fractions.start))
                    .sub(I::exact(fraction.min(self.fractions.start))),
            );
        let bounds = match *self.curve {
            Curve::Line { start, end } => {
                self.charge(1)?;
                IP::exact(end)
                    .sub(IP::exact(start))
                    .norm()
                    .mul(positive_width)
            }
            Curve::CircularArc {
                radius,
                sweep_angle,
                ..
            } => {
                self.charge(1)?;
                I::exact(radius)
                    .mul(I::exact(sweep_angle.abs()))
                    .mul(positive_width)
            }
            Curve::Cubic { .. } => {
                let (u, v) = (
                    self.parameter(self.fractions.start),
                    self.parameter(fraction),
                );
                let points = cubic_points(self.curve);
                let derivative: [IP; 3] =
                    std::array::from_fn(|i| points[i + 1].sub(points[i]).mul(I::exact(3.)));
                let blossom = |a: I, b: I| {
                    i_lerp(
                        i_lerp(derivative[0], derivative[1], a),
                        i_lerp(derivative[1], derivative[2], a),
                        b,
                    )
                };
                let restricted =
                    [blossom(u, u), blossom(u, v), blossom(v, v)].map(|p| p.mul(width));
                let (bounds, work) = cubic_derivative_length_counted(
                    restricted,
                    error,
                    self.search.max_depth,
                    self.remaining,
                )?;
                self.charge(work)?;
                bounds
            }
        };
        if !bounds.finite() || bounds.lo > bounds.hi || bounds.half_width() > error {
            return Err(limit(
                "composed point prefix roundoff",
                error,
                bounds.half_width(),
            ));
        }
        Ok(bounds)
    }

    fn candidate(
        &mut self,
        fraction: f64,
        prefix: I,
        distance: f64,
    ) -> Result<ComposedPointEstimate> {
        self.charge(1)?;
        let exact_parameter = self.parameter(fraction);
        // The mathematical composition lies in [0,1]. Select a representable
        // source parameter there; do not clamp to the declared tiny span.
        let parameter = exact_parameter.midpoint().clamp(0., 1.);
        if !exact_parameter.finite() || !parameter.is_finite() {
            return Err(limit(
                "composed point parameter arithmetic",
                self.search.error_m,
                f64::INFINITY,
            ));
        }
        let parameter_error = if exact_parameter.lo == parameter && exact_parameter.hi == parameter
        {
            0.
        } else {
            let delta = I::exact(parameter).sub(exact_parameter);
            delta.lo.abs().max(delta.hi.abs())
        };
        // The original derivative hull bounds length between exact composed and
        // rounded native parameters, including points outside the declared span.
        let rounding_error = if parameter_error == 0. {
            0.
        } else {
            match *self.curve {
                Curve::Line { start, end } => {
                    IP::exact(end)
                        .sub(IP::exact(start))
                        .mul(I::exact(parameter_error))
                        .norm()
                        .hi
                }
                Curve::CircularArc {
                    radius,
                    sweep_angle,
                    ..
                } => {
                    I::exact(radius)
                        .mul(I::exact(sweep_angle.abs()))
                        .mul(I::exact(parameter_error))
                        .hi
                }
                Curve::Cubic { .. } => {
                    let points = cubic_points(self.curve);
                    (0..3)
                        .map(|i| {
                            points[i + 1]
                                .sub(points[i])
                                .mul(I::exact(3.))
                                .mul(I::exact(parameter_error))
                                .norm()
                                .hi
                        })
                        .fold(0., f64::max)
                }
            }
        };
        let prefix_error = if prefix.lo == distance && prefix.hi == distance {
            0.
        } else {
            let delta = prefix.sub(I::exact(distance));
            delta.lo.abs().max(delta.hi.abs())
        };
        let arclength_error_m = add_error(prefix_error, rounding_error);
        let enclosure = certified_curve_point(self.curve, parameter)
            .filter(|point| point.x.finite() && point.y.finite())
            .ok_or_else(|| {
                limit(
                    "composed point evaluation arithmetic",
                    self.search.error_m,
                    f64::INFINITY,
                )
            })?;
        let point = Point2::new(enclosure.x.midpoint(), enclosure.y.midpoint())?;
        let evaluation_error = if enclosure.x.lo == point.x
            && enclosure.x.hi == point.x
            && enclosure.y.lo == point.y
            && enclosure.y.hi == point.y
        {
            0.
        } else {
            enclosure.sub(IP::exact(point)).norm().hi
        };
        let position_error_m = add_error(arclength_error_m, evaluation_error);
        if !arclength_error_m.is_finite() || !position_error_m.is_finite() {
            return Err(limit(
                "composed point certificate arithmetic",
                self.search.error_m,
                f64::INFINITY,
            ));
        }
        Ok(ComposedPointEstimate {
            parameter,
            point,
            arclength_error_m,
            position_error_m,
        })
    }
}

fn add_error(a: f64, b: f64) -> f64 {
    if a == 0. {
        b
    } else if b == 0. {
        a
    } else {
        up(a + b)
    }
}
fn fits(estimate: ComposedPointEstimate, error: f64) -> bool {
    estimate.arclength_error_m <= error && estimate.position_error_m <= error
}

/// Resolve an exact declared nested-map distance to a rounded native parameter
/// and a point, certifying both native arclength residual and spatial error.
/// All input floats denote exact binary values. Both reported bounds fit error_m.
/// Request either exact declared endpoint with distance zero (reverse fractions
/// for the other endpoint). Positive distances must be certified inside the total
/// length; overlap with uncertain total length returns NumericalLimit.
///
/// One aggregate cap of 262144 derivative bounds/candidate evaluations covers all
/// prefix refinements and inversion trials. LengthSearch limits depth per prefix
/// and bisection iterations. The search never certifies by sampling alone.
pub fn composed_point_at_length(
    curve: &Curve,
    base: ParameterInterval,
    fractions: ParameterInterval,
    distance_m: f64,
    search: LengthSearch,
) -> Result<ComposedPointEstimate> {
    curve.validate()?;
    valid_interval(base)?;
    valid_interval(fractions)?;
    valid_search(search)?;
    if !distance_m.is_finite() {
        return Err(GeometryError::NonFinite {
            context: "composed arc-length distance",
        });
    }
    if distance_m < 0. {
        return Err(GeometryError::InvalidParameter { value: distance_m });
    }
    if is_constant(curve) {
        return Err(GeometryError::DegenerateCurve);
    }
    let mut query = Query {
        curve,
        base,
        fractions,
        search,
        remaining: WORK_LIMIT,
    };
    if distance_m == 0. {
        let estimate = query.candidate(fractions.start, I::exact(0.), 0.)?;
        return if fits(estimate, search.error_m) {
            Ok(estimate)
        } else {
            Err(limit(
                "composed point endpoint precision",
                search.error_m,
                estimate.position_error_m,
            ))
        };
    }
    let total = query.prefix(fractions.end)?;
    if distance_m > total.hi {
        return Err(GeometryError::InvalidParameter { value: distance_m });
    }
    if distance_m > total.lo {
        return Err(limit(
            "composed point uncertain distance domain",
            search.error_m,
            total.half_width(),
        ));
    }
    for (fraction, prefix) in [(fractions.start, I::exact(0.)), (fractions.end, total)] {
        let estimate = query.candidate(fraction, prefix, distance_m)?;
        if fits(estimate, search.error_m) {
            return Ok(estimate);
        }
    }
    let (mut lower, mut upper) = (fractions.start, fractions.end);
    let mut achievable = f64::INFINITY;
    for iteration in 0..search.max_iterations {
        let fraction = if iteration == 0 && !matches!(curve, Curve::Cubic { .. }) {
            let ratio = distance_m / total.midpoint();
            fractions.start * (1. - ratio) + fractions.end * ratio
        } else {
            lower * 0.5 + upper * 0.5
        };
        if !(lower.min(upper)..=lower.max(upper)).contains(&fraction) {
            break;
        }
        if fraction == lower || fraction == upper {
            break;
        }
        let prefix = query.prefix(fraction)?;
        let estimate = query.candidate(fraction, prefix, distance_m)?;
        achievable = estimate.position_error_m;
        if fits(estimate, search.error_m) {
            return Ok(estimate);
        }
        if prefix.hi < distance_m {
            lower = fraction;
        } else if prefix.lo > distance_m {
            upper = fraction;
        } else {
            break;
        }
    }
    Err(limit(
        "composed point inversion precision or iteration budget",
        search.error_m,
        achievable,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completed_prefixes_and_candidates_share_actual_remaining_node_budget() {
        let curve = Curve::cubic(
            Point2 { x: 0., y: 0. },
            Point2 { x: 0., y: 0. },
            Point2 { x: 0., y: 0. },
            Point2 { x: 1., y: 0. },
        );
        let mut query = Query {
            curve: &curve,
            base: ParameterInterval { start: 0., end: 1. },
            fractions: ParameterInterval {
                start: 0.25,
                end: 0.875,
            },
            search: LengthSearch {
                error_m: 1e-6,
                max_depth: 24,
                max_iterations: 1000,
            },
            remaining: 3,
        };
        let prefix = query.prefix(0.75).unwrap();
        assert_eq!(query.remaining, 2, "one exact-collinear derivative bound");
        query.candidate(0.75, prefix, 0.4).unwrap();
        assert_eq!(query.remaining, 1, "one certified evaluation");
        query.prefix(0.625).unwrap();
        assert_eq!(
            query.remaining, 0,
            "the second successful prefix cannot reset budget"
        );
        assert!(matches!(
            query.candidate(0.625, I::exact(0.), 0.),
            Err(GeometryError::NumericalLimit {
                operation: "composed point work budget",
                ..
            })
        ));
    }

    #[test]
    fn cubic_refinement_cannot_spend_more_than_the_remaining_aggregate_budget() {
        let curve = Curve::cubic(
            Point2 { x: 0., y: 0. },
            Point2 { x: 0., y: 1. },
            Point2 { x: 1., y: 1. },
            Point2 { x: 1., y: 0. },
        );
        let mut query = Query {
            curve: &curve,
            base: ParameterInterval { start: 0., end: 1. },
            fractions: ParameterInterval { start: 0., end: 1. },
            search: LengthSearch {
                error_m: 1e-12,
                max_depth: 32,
                max_iterations: 1000,
            },
            remaining: 2,
        };
        query.candidate(0., I::exact(0.), 0.).unwrap();
        assert_eq!(query.remaining, 1);
        assert!(matches!(
            query.prefix(1.),
            Err(GeometryError::NumericalLimit {
                operation: "cubic interval length work budget",
                ..
            })
        ));
    }
}
