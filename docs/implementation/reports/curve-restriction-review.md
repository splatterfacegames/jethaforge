# Independent composed-curve restriction review

Reviewed `crates/tools-frontend-geometry/src/curve_ops/restriction.rs` at SHA256 `759DD4330488456E6A3ECB3033A729255FBF6F168CFB69C8ADA0A8D650E8F53A` and its tests at `12BD024983AD79074E8DD0DD68A776CFBA12DDB118A89B2F1A3F6715ECFB142B`. Scope is the `ComposedCurveSpan` / `restrict_composed_curve` API and its whole-interval position, first/second derivative and original-length guarantees. Unfinished offset-span work is excluded.

## Initial verdict

The mathematical enclosure construction is consistent with the stated contract and passed the independent whole-interval oracles below. One P2 valid-input failure remains: ordinary reversal of a full circle returns `InvalidArc` because materialized sweep rounding leaves the native arc's permitted range.

**Final verdict:** the P2 finding is closed in the repaired snapshot below. No remaining demonstrated correctness or certificate defect in this scoped restriction API review.

## P2: full-circle reversal fails despite a representable result

Construct `Curve::circular_arc(Point2(0, 0), 1, 0, TAU)`, use `base = [1, 0]`, `fractions = [0, 1]`, `error_m = 1e-5`, and `max_depth = 32`. The source and intervals are valid; the requested reverse full-circle sweep is the exactly representable float `-TAU`. The frozen implementation returns `Err(InvalidArc)`.

The outward sweep interval's midpoint can lie just below `-TAU`; passing that midpoint directly to `Curve::circular_arc` rejects the materialized geometry. This is not an unattainable precision request. Select a valid representable sweep and compute the certificate against that selected value; do not weaken the source interval or discard its error. The owner received the reproduction.

External regression `full_circle_reversal_is_representable` in `D:/codex-build/review-probes/restriction-limits.rs` is independently red on this snapshot.

## Mathematical checks

- Exact original endpoints and directed width are retained separately. Polynomial materialization uses cubic blossoms; original first and second derivatives use the corresponding derivative blossoms and the factored width / width squared. The difference of matching Bernstein controls bounds the entire local interval by convexity. Original-length measurement does not use materialized endpoint subtraction.
- Arc error compares the exact original affine angle to the stored materialized angle. The maximum endpoint angle discrepancy bounds the affine discrepancy over the full interval. The unit-circle displacement is bounded by the lesser of angle discrepancy and 2. First-derivative error includes sweep discrepancy and materialized sweep times the circle displacement; second-derivative error uses the corresponding squared-sweep terms. Center cancellation is valid because the center is unchanged.
- Exact full identity shortcuts are algebraically safe, including the double reversal. The error guarantee compares mathematical native curves; it does not claim a rounded point evaluation, regularity, a normal or offset validity. These limitations are documented in the public API.
- All returned errors must be finite and fit the requested positive budget. Depth greater than 64 rejects before integration. Integration retains the shared bounded-work implementation; fixed restriction work does not conceal another adaptive search.

## Independent evidence

Fresh `cargo test -p tools-frontend-geometry --test restriction` in the specified shared worktree: **8 passed**. Cargo compiler-artifact metadata verified that the external probes linked the library built from this worktree, not a clean-export checkout.

Fresh `cargo clippy -p tools-frontend-geometry --lib --test restriction -- -D warnings`: **passed**. The implementation and test hashes still matched the assigned frozen snapshot after these gates.

An independent 114-case matrix includes directed and reversed nested intervals, nearly coincident composed endpoints, scales `1e-300`, `1e-160`, 1 and `1e120`, subnormal line coordinates, large translations, cancellation-prone translated cubic controls, and arc start angles up to `1e100`. It produced **113 successful certificates and the full-circle reversal failure above**.

For every successful polynomial restriction, Python `Fraction` computes exact binary-input Bernstein restriction controls and their exact first/second derivative controls. Each control residual's squared Euclidean norm is compared directly with the exact square of the reported bound. This proves the tested polynomial bounds over the whole interval, rather than checking sampled points. All **36 line and 30 cubic cases** pass.

For all **47 successful arc cases**, an independent 420-digit mpmath oracle finds the minimum cosine over the exact affine angle-discrepancy interval, including any enclosed odd multiple of pi. That gives the analytic supremum position and first/second derivative differences. All three reported bounds enclose these extrema. The line and arc original-length enclosures also contain independent exact/high-precision lengths.

An external finite-limit test verifies explicit rejection without panic for minimum-subnormal requested precision, opposite-sign `1e308` cubic controls, maximal finite start-angle arithmetic, subnormal materialization beyond requested precision, insufficient cubic depth, and depth 65. It passes. Existing owner tests additionally cover invalid parameters/budgets and a large original-control cancellation refusal.

External artifacts: `D:/codex-build/review-probes/restriction-review.rs`, `restriction-matrix.csv`, `restriction-oracle.py`, and `restriction-limits.rs`. No implementation, manifest or unfinished offset file was modified by this reviewer.

## Final repair recheck

Repaired implementation SHA256 `5C92B3F2043F03E0B57F43B52FD75AE1E0D2CC020D9204FB15EF312F452F2687`; tests SHA256 `2DF00ACEDFDBD1ECE3AE2026B05751167B4FE57AEB132C50278DC5DE747EAC87`. Both hashes were independently checked before and after the final gates.

The materialized sweep representative is now constrained to the native legal interval `[-TAU, TAU]` **before** the position and both derivative bounds are computed. The exact source sweep interval is unchanged. Every error formula compares that interval with the actual chosen representative, so selecting a legal sweep does not discard its materialization discrepancy or weaken the certificate.

Fresh `cargo test -p tools-frontend-geometry --test restriction`: **9 passed**, including both base reversal and fraction reversal of a full circle. Fresh `cargo clippy -p tools-frontend-geometry --lib --test restriction -- -D warnings`: **passed**.

The unchanged external `full_circle_reversal_is_representable` regression is now green, and the extreme finite/subnormal/precision/depth refusal test remains green: **2 passed**. After rebuilding and confirming the specified worktree in Cargo's compiler-artifact metadata, the unchanged matrix now yields **114 successful certificates, zero refusals**. The independent whole-interval oracle passes all **36 lines, 30 cubics and 48 arcs**, including the repaired full-circle reversal. Original line/arc length bounds also remain enclosed.

This clears the reviewed restriction API for the coordinator's integration gate. It does not clear unfinished offset-span transport, downstream evaluated-point arithmetic, regularity/normal predicates or topology, and it does not substitute for the later clean-export/publication/installed-consumer checks.
