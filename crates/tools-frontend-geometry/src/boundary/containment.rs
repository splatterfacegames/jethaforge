//! Open-chain containment with explicit, native boundary endpoint incidence.

use super::*;

/// Certifies a connected open chain in the material of a validated curve region.
///
/// Only the two overall chain endpoints may attach to outer or hole boundaries.
/// Attachments use the same coordinate-roundoff endpoint equivalence as loop
/// validation, never the caller's wider positional band. Native boundary spans
/// are split at those incidences, and separating control hulls certify that the
/// exception does not extend along either curve. All other span pairs require
/// the existing positional clearance proof. Thus near contact or a tangency
/// that cannot be separated may conservatively return `NumericalLimit`.
///
/// Full region validity is required. Chain self-intersections wholly in material
/// are permitted: this operation proves containment, not chain simplicity.
/// Invalid/open-chain structure, rejected containment, and unresolved geometry
/// return errors; no display polygon or sampled-only certificate is used.
/// Work is bounded by the region validator and a further shared 262,144 visits
/// for chain preparation, endpoint inversion, pair refinement and winding.
pub fn validate_curve_chain_in_region(
    outer: &CurveLoop,
    holes: &[CurveLoop],
    chain: &[DirectedCurve],
    tolerance: CurveTopologyTolerance,
) -> Result<()> {
    if chain.is_empty() {
        return Err(GeometryError::DegenerateCurve);
    }
    if chain.len() > WORK_LIMIT {
        return Err(limit(
            "curve chain size",
            WORK_LIMIT as f64,
            chain.len() as f64,
        ));
    }
    // Malformed finite data must not be hidden behind expensive region work.
    let curves = chain
        .iter()
        .map(|directed| {
            directed.curve.validate()?;
            if directed.reversed {
                reversed(&directed.curve)
            } else {
                Ok(directed.curve.clone())
            }
        })
        .collect::<Result<Vec<_>>>()?;
    validate_limits(
        tolerance.positional_m,
        tolerance.length_m,
        tolerance.max_depth,
    )?;
    validate_curve_region(outer, holes, tolerance)?;
    let mut guard = coordinate_guard(&curves)?;
    let boundaries = std::iter::once(outer)
        .chain(holes.iter())
        .map(directed_curves)
        .collect::<Result<Vec<_>>>()?;
    for boundary in &boundaries {
        guard = guard.max(coordinate_guard(boundary)?);
    }
    if guard > tolerance.positional_m / 16.0 {
        return Err(limit(
            "curve chain coordinate precision",
            tolerance.positional_m / 16.0,
            guard,
        ));
    }
    for pair in curves.windows(2) {
        let gap = pair[0].evaluate(1.)?.distance_to(pair[1].evaluate(0.)?);
        if gap > guard {
            return Err(limit("curve chain endpoint gap", guard, gap));
        }
    }
    let endpoints = [
        curves[0].evaluate(0.)?,
        curves.last().unwrap().evaluate(1.)?,
    ];
    if endpoints[0].distance_to(endpoints[1]) <= guard {
        return Err(GeometryError::DegenerateCurve);
    }
    let mut budget = Budget {
        remaining: WORK_LIMIT,
    };
    let mut chain_spans = Vec::new();
    for curve in &curves {
        injective_spans(
            Span {
                curve: curve.clone(),
                depth: 0,
            },
            tolerance,
            guard,
            &mut budget,
            &mut chain_spans,
        )?;
    }
    let mut loops = Vec::with_capacity(boundaries.len());
    for boundary in boundaries {
        let mut spans = Vec::new();
        for curve in boundary {
            injective_spans(
                Span { curve, depth: 0 },
                tolerance,
                guard,
                &mut budget,
                &mut spans,
            )?;
        }
        for endpoint in endpoints {
            let mut divided = Vec::new();
            for span in spans {
                split_at_attachment(span, endpoint, tolerance, guard, &mut budget, &mut divided)?;
            }
            spans = divided;
        }
        loops.push(spans);
    }
    let context = Proof { tolerance, guard };
    for (index, span) in chain_spans.iter().enumerate() {
        let allowed = [index == 0, index + 1 == chain_spans.len()];
        for boundary in loops.iter().flatten() {
            context.pair(span, boundary, allowed, &mut budget)?;
        }
    }
    // The connected chain interior is now disjoint from all physical boundaries.
    // A single native interior point therefore fixes its material component.
    let point = curves[0].evaluate(0.5)?;
    if !contains_point(&loops[0], point, tolerance, guard, &mut budget)? {
        return Err(limit("curve chain outside outer boundary", 1., 0.));
    }
    for hole in loops.iter().skip(1) {
        if contains_point(hole, point, tolerance, guard, &mut budget)? {
            return Err(limit("curve chain inside excluded hole", 0., 1.));
        }
    }
    Ok(())
}

/// Injective spans have a monotone projection on their endpoint chord. Invert
/// that projection with at most 64 bisections; only a native evaluated point
/// within the coordinate guard establishes an attachment. Projection agreement
/// alone, a nearest-distance objective bound, or positional-band contact cannot.
fn attachment_parameter(
    span: &Span,
    point: Point2,
    guard: f64,
    budget: &mut Budget,
) -> Result<Option<f64>> {
    let start = span.curve.evaluate(0.)?;
    let end = span.curve.evaluate(1.)?;
    if point.distance_to(start) <= guard {
        return Ok(Some(0.));
    }
    if point.distance_to(end) <= guard {
        return Ok(Some(1.));
    }
    let direction = end - start;
    let length = direction.norm();
    if !length.is_finite() || length <= guard {
        return Err(limit("curve chain attachment chord", guard, length));
    }
    let axis = direction * (1. / length);
    let target = (point - start).dot(axis);
    if !target.is_finite() {
        return Err(GeometryError::NonFinite {
            context: "curve chain attachment projection",
        });
    }
    if target < -guard || target > length + guard {
        return Ok(None);
    }
    let (mut lower, mut upper) = (0., 1.);
    for _ in 0..64 {
        budget.spend(
            "curve chain attachment work",
            guard,
            length * (upper - lower),
        )?;
        let parameter = lower + (upper - lower) * 0.5;
        let candidate = span.curve.evaluate(parameter)?;
        if candidate.distance_to(point) <= guard {
            return Ok(Some(parameter));
        }
        let scalar = (candidate - start).dot(axis);
        if !scalar.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "curve chain attachment inversion",
            });
        }
        if parameter == lower || parameter == upper {
            break;
        }
        if scalar < target {
            lower = parameter;
        } else {
            upper = parameter;
        }
    }
    Ok(None)
}

fn split_at_attachment(
    span: Span,
    point: Point2,
    tolerance: CurveTopologyTolerance,
    guard: f64,
    budget: &mut Budget,
    output: &mut Vec<Span>,
) -> Result<()> {
    budget.spend(
        "curve chain attachment preparation",
        tolerance.positional_m,
        chord_length(&span.curve),
    )?;
    let parameter = attachment_parameter(&span, point, guard, budget)?;
    if let Some(parameter) = parameter.filter(|value| *value > 0. && *value < 1.) {
        if span.depth >= tolerance.max_depth {
            return Err(limit(
                "curve chain attachment split depth",
                tolerance.positional_m,
                chord_length(&span.curve),
            ));
        }
        let (left, right) = split(&span.curve, parameter)?;
        output.push(Span {
            curve: left,
            depth: span.depth + 1,
        });
        output.push(Span {
            curve: right,
            depth: span.depth + 1,
        });
    } else {
        output.push(span);
    }
    Ok(())
}

struct Proof {
    tolerance: CurveTopologyTolerance,
    guard: f64,
}
impl Proof {
    fn pair(
        &self,
        chain: &Span,
        boundary: &Span,
        allowed: [bool; 2],
        budget: &mut Budget,
    ) -> Result<()> {
        budget.spend(
            "curve chain pair preparation",
            self.tolerance.positional_m,
            chord_length(&chain.curve),
        )?;
        let chain_ends = [chain.curve.evaluate(0.)?, chain.curve.evaluate(1.)?];
        let boundary_ends = [boundary.curve.evaluate(0.)?, boundary.curve.evaluate(1.)?];
        let mut incidents = Vec::new();
        for (i, &point) in chain_ends.iter().enumerate() {
            if allowed[i] {
                for (j, &other) in boundary_ends.iter().enumerate() {
                    if point.distance_to(other) <= self.guard {
                        incidents.push((i, j));
                    }
                }
            }
        }
        if incidents.len() > 1 {
            let (left, right) = split_span(chain, self.tolerance, chord_length(&chain.curve))?;
            self.pair(&left, boundary, [allowed[0], false], budget)?;
            return self.pair(&right, boundary, [false, allowed[1]], budget);
        }
        let result = if let Some(&(a, b)) = incidents.first() {
            let a = Span {
                curve: if a == 0 {
                    reversed(&chain.curve)?
                } else {
                    chain.curve.clone()
                },
                depth: chain.depth,
            };
            let b = Span {
                curve: if b == 1 {
                    reversed(&boundary.curve)?
                } else {
                    boundary.curve.clone()
                },
                depth: boundary.depth,
            };
            prove_pair(&a, &b, true, self.tolerance, self.guard, budget)
        } else {
            prove_pair(chain, boundary, false, self.tolerance, self.guard, budget)
        };
        result.map_err(|error| match error {
            GeometryError::SelfIntersection { .. } => limit(
                "curve chain boundary contact or unresolved clearance",
                self.tolerance.positional_m,
                0.,
            ),
            other => other,
        })
    }
}
