# Curve operations implementation report

Scope: Task 1 of Atelier's `2026-09-06-garment-construction.md`. This adds shared curve mathematics; it does not establish garment construction, scan reconstruction, inclusive fit, or cloth simulation readiness.

## Files and API

- `crates/tools-frontend-geometry/src/curve_ops.rs`
- `crates/tools-frontend-geometry/tests/curve_ops.rs`
- Coordinator-owned `src/lib.rs` registers `pub mod curve_ops`.

Public names and fields match the plan: `ParameterInterval`, `LengthSearch`, `ParameterEstimate`, `ProjectionCandidate`, `ProjectionResult`, and `reversed`, `split`, `trim`, `interval_length`, `parameter_at_length`, `project`.

Intervals accept either direction, reject equal endpoints, and remain in `[0,1]`. Length is unsigned; inversion measures from the interval's start and returns the original curve parameter. Split requires a strict interior parameter. Line, cubic and circular-arc kinds remain native. Cubics use de Casteljau subdivision.

## Numerical contract

Length measurements enclose floating-point arithmetic outward. Cubic lower bounds use endpoint chords, upper bounds use control polygons, and adaptive subdivision assigns explicit error budgets. The traversal has a 262,144-node hard cap in addition to the caller's depth limit. Bounds are not inferred from sampled convergence. Line and arc lengths are analytical, with floating-point interval bounds.

Inversion uses analytical line/arc parameterization and bounded prefix lengths for cubic bisection. `arclength_error_m` reports the physical residual bound. A requested distance definitely outside the measured interval rejects. An endpoint whose bounded length contains the requested distance may be returned with that uncertainty; an estimated total length is not treated as exact. Constant curves reject inversion.

Cubic projection searches the whole curve. Outward-rounded Bernstein coefficients certify strict monotonicity of squared distance; interval control hulls provide lower distance bounds and spatial localization. A strictly monotone subsegment's artificial endpoint is not admitted as a stationary minimum of the original curve. Separated equal minima remain separate, including three coincident spatial points at different parameters. Connected unresolved neighborhoods are represented once at the requested physical resolution. `ProjectionResult.error_m` bounds candidate distance in excess of the global minimum; it is not a parameter error.

`max_iterations` counts visited projection nodes or cubic inversion bisection steps. Unmet error bounds, exhausted work/depth, nonfinite intermediates and unresolved representability return errors. A circle projected from its center has infinitely many equally close parameters; this finite candidate API returns an explicit numerical-limit result. Constant line/cubic projection rejects as degenerate.

Analytical arc projection includes a conservative floating-point/transcendental allowance and refuses an error request below that allowance. Platform trigonometry is not asserted to be correctly rounded; arbitrary-precision transcendental certification is not provided. Arc reparameterization refuses stored start angles whose floating grid is too coarse to preserve a shifted sweep. It does not silently normalize an existing source arc, which could itself change that source's evaluated geometry.

## Verification

Red gates were observed for the absent module, large-angle source remapping, and a projection work-budget overrun found during independent review. Each has a corresponding green gate.

`cargo test -p tools-frontend-geometry --test curve_ops`: **14 passed**. Independent fixtures cover line and quarter-circle lengths, directed slicing, nonuniform cubic successor parameter maps, the analytical length of `(t,t²)`, stationary-speed inversion of `(t³,0)`, three separated equal projection minima, positive-distance and multiplicity-five stationary minima, full-circle endpoint identities, and finite/depth/work/roundoff failures.

`cargo test -p tools-frontend-geometry --test geometry`: **15 existing tests passed** after the initial implementation. The expanded targeted suite was rerun after review repairs. The earlier combined full-crate command encountered the concurrent boundary owner's deliberately missing `validate_curve_region` red gate. A final full-crate attempt encountered the concurrently scaffolded `tools-frontend-runtime-contracts` workspace member before its library target existed. The coordinator should rerun the complete crate after integration.

Only the owned source/test files were formatted. No manifest changes or commits were made by this worker.

## Follow-up: topology correspondence and shared length aggregation

The coordinator authorized two additional generic APIs after the initial Task 1 review:

```rust
pub fn parameterized_distance_bound(
    a: &Curve, interval_a: ParameterInterval,
    b: &Curve, interval_b: ParameterInterval,
    search: LengthSearch,
) -> Result<f64, GeometryError>;
pub fn sum_length_estimates(values: &[LengthEstimate])
    -> Result<LengthEstimate, GeometryError>;
```

The first returns an upper bound on maximum pointwise separation at corresponding normalized parameters. Its established upper/lower gap is at most `search.error_m`; source validation compares the returned upper bound against its separate positional tolerance. It does not compare nearest points or sample spacing. Original intervals are restricted using outward interval arithmetic, so differences introduced by materializing rounded successor curves remain in the certificate. Descending intervals preserve declared direction. Same-kind line, cubic and circular-arc pairs are supported; mixed kinds and unresolved arithmetic/depth/work limits return errors.

Cubic certificates bound the norm of the difference curve through its Bernstein control hull. Arc certificates use outward Taylor-polynomial enclosures with Lagrange remainders and bounded argument reduction, independent of platform trigonometric accuracy. Equal centers use the chord identity to preserve angular correlation. These arc certificates are stronger than the separately documented transcendental allowance used by the older projection API.

The summation helper validates finite nonnegative length/error inputs, encloses input intervals and each accumulated addition, returns exactly zero for an empty slice, and rejects overflow. Its lower interval is intersected with the physical nonnegative-length domain. Source, boundary and seam owners were notified to reuse the API instead of introducing separate aggregation implementations.

New missing-API red gates were observed before implementation. Final targeted gate at this checkpoint: **21 curve-operation tests passed**, including the original 14. Additional fixtures cover exact identity, original/successor split maps, reversed direction, a changed cubic interior with identical endpoints, large-coordinate materialization error, arc phase/center/radius changes, work/depth/domain rejection, and the 400-span length-sum regression with uncertainty/empty/nonfinite/overflow cases.

The follow-up helpers require a new independent review; the earlier Task 1 review did not cover them. A clippy attempt encountered the concurrent boundary owner's use of `next_up`/`next_down` beyond the workspace's Rust 1.85 minimum. That owner was notified and is replacing its local accumulator with the compatible shared helper.
