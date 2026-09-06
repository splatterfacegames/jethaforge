# Independent curve correspondence helper review

Reviewed 2026-09-06 by `plan_body_engine`. **Disposition: accepted for the bounded helper contract; no material defect found.** This review covers the new `parameterized_distance_bound` and `sum_length_estimates` functions in `crates/tools-frontend-geometry/src/curve_ops.rs`, their seven additional repository tests, and the interval primitives these functions call. It does not repeat or extend the earlier review of projection, inversion, splitting, or boundary topology as independent operations.

The consumer requirement is Atelier construction plan Task 3: prove that an original source interval corresponds to its materialized successor under the declared parameter direction, and preserve numerical bounds when summing physical lengths. This review does not clear the separate construction source admission findings or its integration.

## Exact API and consumer contract

```rust
pub fn parameterized_distance_bound(
    a: &Curve,
    interval_a: ParameterInterval,
    b: &Curve,
    interval_b: ParameterInterval,
    search: LengthSearch,
) -> Result<f64, GeometryError>;

pub fn sum_length_estimates(
    values: &[LengthEstimate],
) -> Result<LengthEstimate, GeometryError>;
```

`ParameterInterval { start, end }` uses finite, unequal endpoints in `[0,1]`; descending endpoints reverse traversal. `LengthSearch { error_m, max_depth, max_iterations }` requires a finite positive error and a nonzero work limit. The first result is an upper bound on

```text
max over 0 <= t <= 1 of
  || a(ia.start + t * (ia.end - ia.start))
   - b(ib.start + t * (ib.end - ib.start)) ||.
```

Its gap above a certified lower bound is at most `error_m`. The mathematical curves are defined by the exact stored floating-point coefficients, before additional rounding during materialization or evaluation. Source admission must compare the returned upper bound with its separate positional tolerance. `error_m` is certificate resolution, not permission to accept an upper bound beyond that positional tolerance. Errors must leave correspondence unresolved or rejected.

Line/line, cubic/cubic, and circular-arc/circular-arc pairs are supported. Mixed kinds, invalid domains, nonfinite data, unresolved arithmetic and exhausted depth/work return errors. An exact identical curve and identical interval can return zero after argument validation. The helper preserves parameter correspondence; it cannot be replaced by nearest points, endpoint coincidence, or display samples.

`LengthEstimate { value, error_bound }` denotes a nonnegative physical length within its supplied interval. Summation rejects nonfinite or negative fields, clips each lower endpoint to the physical nonnegative domain, encloses each addition, and returns a midpoint plus conservative half-width. Empty input returns exact zero. Overflow rejects.

## Proof review

- Original line intervals are restricted with outward arithmetic and degree-elevated into cubic Bernstein controls. Original cubic intervals use outward De Casteljau restriction, with reversal applied to the restricted controls. The original input is not first replaced by a rounded `trim` result. Subtraction therefore encloses the actual source-to-successor control differences, including materialization error.
- For a difference Bezier segment, the maximum control-vector norm is a valid upper bound by the Bernstein convex hull. Endpoint and midpoint interval norms provide attained-point lower bounds. Subdivision preserves coverage of the whole declared parameter domain.
- Arc differences use exact trigonometric identities expressed with outward intervals. Equal centers use the chord identity, retaining angular correlation and avoiding subtraction of large translated coordinates. Distinct centers use the mean angle, half angular difference, sum/difference of radii, and center displacement.
- The new arc helper does not depend on the older projection API's platform-trigonometry allowance. Argument reduction encloses real pi between adjacent floating-point values and multiplies by an exactly represented integer. The sine polynomial has degree 33 with a degree-34 Lagrange remainder; cosine has degree 32 with a degree-33 remainder. Interval recurrence encloses every polynomial operation, and the derivative magnitude bound of one justifies each remainder. Wide reduced intervals conservatively become `[-1,1]`; excessive reduction magnitude produces a numerical-limit error.
- A global attained lower bound is monotone across visited segments. A leaf is accepted only when its upper bound exceeds that lower bound by at most the requested error. Final accepted leaves cover the domain, so their maximum upper bound is conservative and its gap from the final global lower bound meets the request. Unvisited or unresolved leaves cannot silently disappear: work, depth and arithmetic failures return an error.
- The node counter checks before every visited segment, including segments already certifiable without subdivision. Depth checks precede child creation. The reused outward arithmetic, scaled vector norm and midpoint/half-width operations preserve interval bounds under the crate's ordinary IEEE-754 floating-point assumptions.
- Summation outward-rounds both input endpoints and every addition. The final midpoint/half-width includes accumulation rounding, including subnormal additions and heterogeneous magnitudes. It does not mistake a caller-supplied zero uncertainty for exact floating-point accumulation.

These are numerical enclosure arguments from the reviewed implementation, not formal machine-checked proofs. High-precision probes below are independent checks of those arguments; sampled probes alone do not establish the full-domain certificate.

## Independent execution

Fresh repository command:

```text
CARGO_TARGET_DIR=D:/codex-build/atelier-stack/target
cargo test -p tools-frontend-geometry --test curve_ops
21 passed, 0 failed
```

An isolated path-dependent Rust caller and Python/mpmath 1.3.0 oracle are retained at `D:/codex-build/curve-correspondence-review/`. No repository implementation or test source was changed. Reproduce with:

```text
python D:/codex-build/curve-correspondence-review/probe.py
135 checks passed, 0 failed
```

The harness evaluates original curves at 100 decimal digits from their stored binary64 values. Its evidence comprises:

| Check | Count | Result |
| --- | ---: | --- |
| Analytical maximum enclosed, with upper-bound excess within requested error | 55 | Passed |
| General pointwise comparisons against 257 high-precision lower probes each | 28 | All probes enclosed |
| Exact-input physical sum intervals at 100-digit precision | 17 | Enclosed |
| Invalid input, exhausted budget, overflow, or deliberately unresolved precision | 20 | Explicitly rejected |
| Valid comparisons allowed to report a numerical/work limit | 15 | Explicit limits retained |

Fixtures include reverse traversal, identical cubic identity, changed cubic interiors with identical endpoints, constant-curve displacement, a source line near `1e8` versus its rounded successor, a cubic interval adjacent to parameter one, subnormal and very large finite lengths, arbitrary directed cubics, opposite arc sweeps with an interior maximum, almost-full-turn phase differences, different radii and centers, and 24 materialized arc successor comparisons with both traversal directions. All 24 materialized arc cases certified at `1e-10 m` requested resolution. Summation cases include 400 hundredths, 400 subnormal addends, zero-only inputs, nonnegative-domain clipping, uncertain random lengths across 200 orders of magnitude, and real overflow.

## Observed limits

At 4,096 visited nodes, five of 24 arbitrary same-center arc comparisons requested at `1e-7 m` and nine of 12 distinct-center arc comparisons requested at `1e-6 m` exhausted the work budget. A separate `1e16`-radian starting-angle case also returned a numerical limit. Those outcomes are permitted by the API and were not false certificates. The original/successor comparisons relevant to the immediate construction consumer passed, but these results do not promise interactive performance or successful certification for arbitrary arc pairs at tight tolerances. Increasing a caller's budget is a deliberate cost choice; a caller must never turn these errors into acceptance.

The initial external harness incorrectly assumed that every arbitrary arc case would certify at that fixed budget, and that a finite extreme line comparison must overflow. The final harness records explicit permitted refusals and checks the finite extreme result against its analytical maximum. No implementation change was made to obtain the final results.

## Reviewed snapshot

| File | SHA-256 |
| --- | --- |
| `crates/tools-frontend-geometry/src/curve_ops.rs` | `7c6f0430f7bb5d1ac60fa76bc2812570819c0c155ae68e8d0a6575bc7b5496b9` |
| `crates/tools-frontend-geometry/tests/curve_ops.rs` | `18aae2ed491c29cb54baf0380996c39086941f5dc9443570d933cf4a72dd6681` |

The earlier 14 operations tests were rerun incidentally in the targeted test binary; this review's disposition applies only to the two follow-up helpers and their required interval dependencies. No garment fit, topology validity, seam mechanics, simulation, UI, persistence, or wire-contract acceptance follows from this result.
