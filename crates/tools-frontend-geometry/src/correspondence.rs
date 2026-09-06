//! Strictly monotone, measured piecewise-linear correspondence between directed chains.

use crate::{GeometryError, Result, Tolerance};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArcKnot {
    pub source_m: f64,
    pub target_m: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonotoneArcMap {
    knots: Vec<ArcKnot>,
}

impl MonotoneArcMap {
    /// Knots have nonnegative chain coordinates; both axes must increase by more
    /// than their physical tolerance. A map may describe a nonzero subinterval.
    pub fn new(knots: Vec<ArcKnot>, tolerance: Tolerance) -> Result<Self> {
        tolerance.validate()?;
        if knots.len() < 2 {
            return Err(GeometryError::InvalidTolerance {
                context: "arc correspondence requires at least two knots",
            });
        }
        for knot in &knots {
            for coordinate in [knot.source_m, knot.target_m] {
                if !coordinate.is_finite() {
                    return Err(GeometryError::NonFinite {
                        context: "arc correspondence knot",
                    });
                }
                if coordinate < 0.0 {
                    return Err(GeometryError::InvalidParameter { value: coordinate });
                }
            }
        }
        for pair in knots.windows(2) {
            for (start, end) in [
                (pair[0].source_m, pair[1].source_m),
                (pair[0].target_m, pair[1].target_m),
            ] {
                if end - start <= tolerance.for_scale(start.max(end)) {
                    return Err(GeometryError::InvalidParameter { value: end });
                }
            }
        }
        Ok(Self { knots })
    }

    pub fn knots(&self) -> &[ArcKnot] {
        &self.knots
    }

    /// Out-of-domain values reject, including values only slightly beyond a knot.
    pub fn evaluate(&self, source_m: f64) -> Result<f64> {
        self.interpolate(source_m, false)
    }

    pub fn inverse(&self, target_m: f64) -> Result<f64> {
        self.interpolate(target_m, true)
    }

    fn interpolate(&self, value: f64, inverse: bool) -> Result<f64> {
        if !value.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "arc correspondence query",
            });
        }
        let input = |k: &ArcKnot| if inverse { k.target_m } else { k.source_m };
        let output = |k: &ArcKnot| if inverse { k.source_m } else { k.target_m };
        if value < input(&self.knots[0]) || value > input(self.knots.last().unwrap()) {
            return Err(GeometryError::InvalidParameter { value });
        }
        let index = self.knots.partition_point(|k| input(k) < value);
        let end = &self.knots[index];
        if input(end) == value {
            return Ok(output(end));
        }
        let start = &self.knots[index - 1];
        let fraction = (value - input(start)) / (input(end) - input(start));
        // Evaluate from the nearer endpoint: adding a nearly complete rounded
        // difference to a large start can overflow even though both endpoints
        // are finite. Ordered nonnegative coordinates keep this difference finite.
        let difference = output(end) - output(start);
        let mapped = if fraction <= 0.5 {
            output(start) + difference * fraction
        } else {
            output(end) - difference * (1.0 - fraction)
        };
        if !mapped.is_finite() {
            return Err(GeometryError::NonFinite {
                context: "arc correspondence interpolation",
            });
        }
        Ok(mapped)
    }
}
