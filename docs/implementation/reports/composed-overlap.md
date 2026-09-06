# Exact nested-interval overlap length

Scope: new `curve_ops/composed_overlap.rs`, its integration tests, and the two-line parent module registration/reexport. Existing composed length/point, restriction, and offset implementations are unchanged by this task. No Atelier source, manifests, dependencies, or wire contracts change.

## Public contract

```rust
composed_overlap_length(
    curve: &Curve,
    base_a: ParameterInterval,
    fractions_a: ParameterInterval,
    base_b: ParameterInterval,
    fractions_b: ParameterInterval,
    error_m: f64,
    max_depth: u32,
) -> Result<LengthEstimate, GeometryError>
```

Each input float denotes its exact binary value. A declared interval has endpoints `base.start + (base.end-base.start)*fractions.start/end`, computed mathematically before rounding. The query encloses the original curve's arclength over the intersection of the two parameter sets. Either base or fraction direction is supported; swapping the two declared intervals does not change the result. This helper does not decide application seam policy or materialize a new curve.

`LengthEstimate.value +/- error_bound` encloses the exact overlap length. Both quantities are finite and nonnegative, and `error_bound <= error_m`. Only an exactly proven empty or touching parameter intersection returns `(0, 0)`. A nonempty intersection of a constant polynomial curve returns `DegenerateCurve`. Inputs follow the existing interval contract: every parameter must be finite and in `[0,1]`, each declared base/fraction interval must be nonempty, and the error budget must be positive and finite. Validation also precedes the empty-intersection fast result.

Arithmetic, depth, or work limits remain explicit `NumericalLimit` failures. A positive interval narrower than representable binary64 parameters is never mistaken for an empty interval; if its numerical length cannot meet the requested error budget, it is refused.

## Exact intersection proof

Let `G = 2^1074`. Every binary64 value in `[0,1]` is exactly an integer numerator divided by `G`. A raw numerator needs at most 1075 bits, hence 17 `u64` limbs. Subnormal numerators are their fraction bits; normal numerators are their 53-bit significand shifted by `exponent_bits - 1`. Both signs of zero denote the same integer zero.

For base numerators `A,B` and fraction numerator `F`, the composed endpoint is

```text
[A*(G-F) + B*F] / G^2.
```

This nonnegative convex form avoids signed intermediate values for reversed bases. Products and sums are exact, and the final numerator is at most `G^2`, requiring 2149 bits. The private fixed representation has 34 limbs (2176 bits), covering every valid binary64 input without a magnitude cutoff or an external bigint dependency. Schoolbook multiplication uses `u128` accumulators; each accumulator is at most `(2^64-1)^2 + 2*(2^64-1) = 2^128-1`. Addition and subtraction propagate exact carry/borrow across all limbs.

The four endpoint numerators are sorted and intersected by exact integer comparison. `start >= end` therefore proves separation/touching; rounded endpoints never decide clearance. For a positive intersection, the width numerator is **subtracted exactly before conversion**. This preserves low product bits that would disappear when subtracting rounded native endpoints, including distinct affine bases.

## Conversion and arclength certificate

An exact numerator on the `2^-2148` grid is converted to an adjacent-float enclosure. If its highest set bit is `h`, discard `max(h-52, 1074)` low bits (with saturating subtraction). The retained integer has at most 53 bits. Multiplication by the directly constructed binary power gives the exact representable floor, including the subnormal grid. If any discarded bit was nonzero, the immediate successor is the upper bound; otherwise both bounds are equal. A positive value below the smallest subnormal produces `[0, min_subnormal]`, not exact zero.

Lines use the original endpoint displacement's outward norm times the independently enclosed exact width. Arcs use outward `radius * abs(sweep_angle) * width`; their center and phase do not affect arclength.

For cubics, the original derivative's three Bernstein controls are restricted with the quadratic blossom at the outward enclosures of the exact intersection endpoints. Each restricted derivative control is multiplied by the separately enclosed exact width. The exact derivative of the original restricted curve belongs to these interval controls, even when both representable endpoint enclosures coincide. Existing bounded Bernstein derivative-length integration then encloses its norm integral. This includes composition, coefficient arithmetic, and integration uncertainty; neither sampled point spacing nor a rounded trim supplies the certificate.

The nonnegative-length invariant allows clamping the final interval's lower bound to zero. Existing outward midpoint-radius arithmetic supplies the final `LengthEstimate`. Nonfinite bounds or an error radius exceeding the requested budget are refused.

## Bounded work

Exact intersection has fixed work: eight 17-by-17-limb products plus bounded 34-limb additions, subtractions, comparisons, and conversions. A cubic uses one existing length-integration call with at most **262,144** computed derivative-bound nodes and the caller's subdivision-depth limit. There is no repeated integration allowance or unbounded arbitrary-precision arithmetic. Analytic line/arc paths have constant work. No parent numerical helper changed.

## Verification

The API stub first produced four intended behavioral failures: the original tiny overlap, distinct-base overlap/touch/gap, ordinary reversed distinct bases, and analytic original-curve lengths. Implementation made these green.

Ten integration tests now cover:

- The original `.2..8` base with fractions `[0,.10000000000000002]` and `[.1,.3]`, whose exact positive overlap is about `8.326672684688675e-18` while both rounded boundaries equal `.26`.
- Distinct bases `[.2,.8]` and `[.1,.9]`: exact gap, exact touch, and tiny overlap; swapped operands and reversed fraction traversal. Independent signed `i128` arithmetic computes these exact endpoint numerators on a `2^-112` grid.
- Ordinary distinct bases with both base/fraction reversals and known exact dyadic intersection.
- Independent line, arc, monotone cubic, curved quadratic-cubic, and backtracking-cubic arclength oracles. A 220-digit `Decimal.from_float` cubic oracle confirms the tiny original overlap without subtracting rounded curve evaluations.
- Every normal binary64 exponent, subnormal endpoints/products, negative zero, cross-limb borrow near one, and exact near-one overlap width `2^-106` whose endpoints both round to one.
- Finite very large original coordinates, invalid inputs even for empty results, degenerate curves, and explicit precision/depth failures.

The existing geometry suites plus this helper and the concurrently reviewed restriction suite passed: **154 tests** (the first broad run had 153, followed by the final added cubic-oracle test in the ten-test helper suite). Command:

```text
cargo test -p tools-frontend-geometry --lib --test composed_overlap --test composed_interval --test composed_point --test curve_ops --test geometry --test offset --test containment --test correspondence --test boundary --test boundary_point --test restriction
```

Strict Clippy passed over the same targets with `--no-deps -- -D warnings`. The concurrent `offset_span` implementation/test target was unfinished and deliberately excluded from this scoped gate; the existing `offset` suite is included. Scoped rustfmt verification covers this new source/test and the parent file without recursively changing sibling modules.

Frozen SHA-256 for independent review:

| File | SHA-256 |
| --- | --- |
| `src/curve_ops/composed_overlap.rs` | `0c75f62b79b91559bde82ef07eec5edef1f46de823c16fecceceaf4645e11587` |
| `tests/composed_overlap.rs` | `4856c839936f42d290fe13ec71bda310226b62985d62f96c8ceda563df737f52` |

The parent change owned here is exactly `mod composed_overlap;` and `pub use composed_overlap::composed_overlap_length;`. Other owners may register their modules in that parent during review. Read-only sibling hashes remain `3f0a84d3bad500c86ff521fc5f904a1d78c8b8cf38f1cdf8ca60093672a3f54f` for `composed.rs` and `2a3e211804e74af75674d5e3a47c7c8330dfd6f3e8a01514d72f117c55277bdf` for `composed_point.rs`.
