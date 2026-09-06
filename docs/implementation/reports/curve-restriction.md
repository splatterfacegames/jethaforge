# Exact nested-source curve restriction checkpoint

Implemented 2026-09-07 under the original-span offset repair. This checkpoint is a prerequisite, not a completed offset or Task 5 qualification.

`curve_ops::ComposedCurveSpan` retains the original `Curve`, directed `base`, and directed `fractions`. Every float represents its exact binary value; the authoritative map is `base.start + (base.end-base.start)*(fractions.start+(fractions.end-fractions.start)*u)`. Rounded native endpoints do not replace it.

`restrict_composed_curve(&ComposedCurveSpan, error_m, max_depth) -> Result<CurveRestriction, GeometryError>` returns a native `geometry`, the unchanged `source`, original `source_length`, and supremum position/first-derivative/second-derivative errors over local `u ∈ [0,1]`. Every returned bound must fit `error_m`. Derivatives are with respect to local `u`, not original curve parameter or physical arclength.

Polynomial restriction uses outward interval Bernstein blossoms. First and second derivatives are independently restricted from the original derivative controls with the factored chain-rule width, then compared against derivatives of the materialized control points. Convexity bounds the difference over the whole interval. The method never certifies from sampled endpoint agreement. Arc restrictions retain interval start/sweep values and use the unit circle's global Lipschitz bound to enclose C, C′ and C″ differences. Exact full identity maps preserve the original native curve and return zero materialization error. The existing composed-length integration provides the original physical length enclosure with bounded work.

The certificate compares mathematical curves represented by floats. A downstream numerical evaluation still needs its own arithmetic bound. A tiny positive original span may materialize to coincident points; the result retains its positive original length and derivative discrepancy rather than redefining it as an exact zero-length source. This helper does not claim regularity or a normal. Offset consumers must separately certify speed away from zero and propagate derivative, physical-width-coordinate, and join-conditioning errors. Original offset topology is a separate proof.

Before implementation, the absent API produced E0432 in the new integration tests. A separate real behavioral red reproduced the existing double-trim gap: original unit-line base `[0.2,0.8]`, fractions `[0.3,0.3001]` has exact-binary declared length approximately `5.9999999999993395e-5` m. Measuring only the double-trimmed curve gave `5.9999999999948997e-5` m with a bound approximately `6.098637220230964e-20` m, missing the original length by approximately `4.44e-17` m. The ignored `.tools/restriction-legacy-probe.rs` retains this reproduction.

Eight analytical tests passed first in an ignored copied-source harness while the parent module was frozen for another publication, and then through the real registered Cargo module. Cases cover the independent exact-binary line oracle; native endpoints rounding together; native identities; exact dyadic quadratic-cubic position and derivative controls; reversed arc chain-rule spans; large original-control cancellation; normal garment-scale partial cubics at a `1e-10` m budget; finite/parameter/budget refusal.

Fresh real-worktree commands both exited zero:

```text
cargo test -p tools-frontend-geometry --test restriction
cargo clippy -p tools-frontend-geometry --lib --test restriction -- -D warnings
```

The allowance adapter and existing offset kernel were not changed by this checkpoint. Whole original-source offset transport, including normals and joins, remains the next owned packet. Full authored-width composition and full topology resolution remain explicit follow-ons; a resolved profile's numerical certificate must not be relabeled as a proof of the original authored profile.

Independent review reproduced a reversed full-circle `InvalidArc`: outward sweep arithmetic moved the chosen midpoint below `-TAU`. The native sweep representative is now constrained to the valid `[-TAU,TAU]` range before computing the same interval difference certificates. Both base reversal and fraction reversal are covered. The regression was observed red, then all nine restriction tests and the same strict scoped Clippy command passed. The independent reviewer subsequently passed 114 exact polynomial/high-precision arc cases; see `curve-restriction-review.md`.
