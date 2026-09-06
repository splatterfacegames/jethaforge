//! Certified overlap of two exact nested affine parameter intervals.
use super::*;

/// Length of the original curve over the intersection of two declared nested
/// affine intervals. For each pair `(base, fractions)`, its endpoints are the
/// exact binary-rational values `base.start + (base.end-base.start)*fraction`.
/// Interval directions do not affect the intersection. No endpoint is rounded
/// before deciding overlap, touching, or separation.
///
/// Exact fixed-width integer arithmetic establishes endpoint ordering and the
/// overlap width, including products below binary64's smallest subnormal. The
/// numerical length enclosure then includes conversion and integration error.
/// Cubics use the original derivative blossom with the independently enclosed
/// exact width; they do not subtract rounded endpoints or materialize a trim.
///
/// Only a proven empty/touching parameter intersection returns `(0, 0)`.
/// A nonempty intersection of a constant curve is rejected as degenerate.
/// Invalid inputs or unattainable precision/depth/work budgets return an error.
/// Work is bounded by fixed-size arithmetic plus 262,144 derivative-bound nodes.
pub fn composed_overlap_length(
    curve: &Curve,
    base_a: ParameterInterval,
    fractions_a: ParameterInterval,
    base_b: ParameterInterval,
    fractions_b: ParameterInterval,
    error_m: f64,
    max_depth: u32,
) -> Result<LengthEstimate> {
    curve.validate()?;
    valid_interval(base_a)?;
    valid_interval(fractions_a)?;
    valid_interval(base_b)?;
    valid_interval(fractions_b)?;
    valid_error(error_m)?;
    let (a0, a1) = exact_interval(base_a, fractions_a);
    let (b0, b1) = exact_interval(base_b, fractions_b);
    let start = if a0.compare(&b0).is_gt() { a0 } else { b0 };
    let end = if a1.compare(&b1).is_lt() { a1 } else { b1 };
    if !start.compare(&end).is_lt() {
        return Ok(LengthEstimate {
            value: 0.,
            error_bound: 0.,
        });
    }
    if is_constant(curve) {
        return Err(GeometryError::DegenerateCurve);
    }

    // Subtract the exact numerators first. Subtracting outward endpoint floats
    // instead could erase a positive width or swamp it with endpoint uncertainty.
    let width = end.sub(&start).enclosure();
    let mut bounds = match *curve {
        Curve::Line { start, end } => IP::exact(end).sub(IP::exact(start)).norm().mul(width),
        Curve::CircularArc {
            radius,
            sweep_angle,
            ..
        } => I::exact(radius).mul(I::exact(sweep_angle.abs())).mul(width),
        Curve::Cubic { .. } => {
            let (u, v) = (start.enclosure(), end.enclosure());
            let p = cubic_points(curve);
            let q: [IP; 3] = std::array::from_fn(|i| p[i + 1].sub(p[i]).mul(I::exact(3.)));
            let blossom = |a: I, b: I| i_lerp(i_lerp(q[0], q[1], a), i_lerp(q[1], q[2], a), b);
            let restricted = [blossom(u, u), blossom(u, v), blossom(v, v)].map(|q| q.mul(width));
            cubic_derivative_length_with_work_limit(restricted, error_m, max_depth, 262_144)?
        }
    };
    bounds.lo = bounds.lo.max(0.);
    if !bounds.finite() || bounds.lo > bounds.hi || bounds.half_width() > error_m {
        return Err(limit(
            "composed overlap length roundoff",
            error_m,
            bounds.half_width(),
        ));
    }
    Ok(LengthEstimate {
        value: bounds.midpoint(),
        error_bound: bounds.half_width(),
    })
}

// Valid binary64 parameters belong to [0,1] and are exact integer multiples of
// 2^-1074. Their numerators need 1075 bits (17 limbs). Convex affine products
// A*(1-F)+B*F need 2149 bits (34 limbs) on the 2^-2148 grid. These sizes follow
// from the binary64 format and public domain, not an input magnitude cutoff.
const PARAM_LIMBS: usize = 17;
const LIMBS: usize = 34;
const PRODUCT_SCALE: usize = 2148;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Dyadic([u64; LIMBS]);

impl Dyadic {
    /// Integer numerator on the 2^-1074 grid; input is already validated.
    fn parameter(value: f64) -> Self {
        let bits = value.to_bits();
        let exponent = ((bits >> 52) & 0x7ff) as usize;
        let fraction = bits & ((1_u64 << 52) - 1);
        let (significand, shift) = if exponent == 0 {
            (fraction, 0)
        } else {
            (fraction | (1_u64 << 52), exponent - 1)
        };
        let mut result = Self([0; LIMBS]);
        let (limb, offset) = (shift / 64, shift % 64);
        result.0[limb] = significand << offset;
        if offset != 0 {
            result.0[limb + 1] = significand >> (64 - offset);
        }
        result
    }

    fn compare(&self, other: &Self) -> Ordering {
        self.0.iter().rev().cmp(other.0.iter().rev())
    }

    fn sub(&self, other: &Self) -> Self {
        debug_assert!(!self.compare(other).is_lt());
        let mut result = Self([0; LIMBS]);
        let mut borrow = false;
        for ((out, a), b) in result.0.iter_mut().zip(self.0).zip(other.0) {
            let (difference, first) = a.overflowing_sub(b);
            let (difference, second) = difference.overflowing_sub(u64::from(borrow));
            *out = difference;
            borrow = first || second;
        }
        debug_assert!(!borrow);
        result
    }

    fn add(&self, other: &Self) -> Self {
        let mut result = Self([0; LIMBS]);
        let mut carry = 0_u128;
        for ((out, a), b) in result.0.iter_mut().zip(self.0).zip(other.0) {
            let sum = a as u128 + b as u128 + carry;
            *out = sum as u64;
            carry = sum >> 64;
        }
        debug_assert_eq!(carry, 0);
        result
    }

    /// Multiply two 17-limb parameter numerators onto the 2^-2148 grid.
    fn product(&self, other: &Self) -> Self {
        debug_assert!(self.0[PARAM_LIMBS..].iter().all(|x| *x == 0));
        debug_assert!(other.0[PARAM_LIMBS..].iter().all(|x| *x == 0));
        let mut result = Self([0; LIMBS]);
        for (i, a) in self.0[..PARAM_LIMBS].iter().enumerate() {
            let mut carry = 0_u128;
            for (j, b) in other.0[..PARAM_LIMBS].iter().enumerate() {
                // At most (2^64-1)^2 + 2*(2^64-1) = 2^128-1.
                let sum = *a as u128 * *b as u128 + result.0[i + j] as u128 + carry;
                result.0[i + j] = sum as u64;
                carry = sum >> 64;
            }
            result.0[i + PARAM_LIMBS] = carry as u64;
        }
        result
    }

    /// Tight adjacent-float enclosure of this nonnegative 2^-2148 numerator.
    fn enclosure(&self) -> I {
        let Some(top_limb) = self.0.iter().rposition(|x| *x != 0) else {
            return I::exact(0.);
        };
        let highest = top_limb * 64 + (63 - self.0[top_limb].leading_zeros() as usize);
        // Keep at most 53 bits, but never use a grid finer than a binary64
        // subnormal. The retained integer and power-of-two product are exact.
        let shift = highest.saturating_sub(52).max(1074);
        let (limb, offset) = (shift / 64, shift % 64);
        let mut significand = self.0[limb] >> offset;
        if offset != 0 && limb + 1 < LIMBS {
            significand |= self.0[limb + 1] << (64 - offset);
        }
        let exponent = shift as i32 - PRODUCT_SCALE as i32;
        let power = if exponent >= -1022 {
            f64::from_bits(((exponent + 1023) as u64) << 52)
        } else {
            f64::from_bits(1_u64 << (exponent + 1074))
        };
        let low = significand as f64 * power;
        let remainder = self.0[..limb].iter().any(|x| *x != 0)
            || (offset != 0 && self.0[limb] & ((1_u64 << offset) - 1) != 0);
        I {
            lo: low,
            hi: if remainder { up(low) } else { low },
        }
    }
}

fn exact_interval(base: ParameterInterval, fractions: ParameterInterval) -> (Dyadic, Dyadic) {
    let a = Dyadic::parameter(base.start);
    let b = Dyadic::parameter(base.end);
    let one = Dyadic::parameter(1.);
    let at = |f: f64| {
        let f = Dyadic::parameter(f);
        // Convex form avoids a signed intermediate when the base is reversed.
        a.product(&one.sub(&f)).add(&b.product(&f))
    };
    let start = at(fractions.start);
    let end = at(fractions.end);
    if start.compare(&end).is_gt() {
        (end, start)
    } else {
        (start, end)
    }
}
