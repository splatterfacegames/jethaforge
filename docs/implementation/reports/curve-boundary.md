# Curve boundary and correspondence implementation

Status: implemented for coordinator and independent review; not committed or published by this worker.

Scope: Task 2 of Atelier's `docs/superpowers/plans/2026-09-06-garment-construction.md`, plus the coordinator's explicit amendment to validate curved regions with holes. All source and tests are in the shared `tools-frontend-geometry` crate. No garment-specific records, schema changes, dependency manifests or shared module-index changes were made by this worker.

## Public API

`boundary` exports the planned `DirectedCurve`, `CurveLoop`, `LoopReport`, `CurveTopologyTolerance`, `validate_curve_loop` and `tessellate_loop` signatures. `LoopReport.area_m2` is signed: CCW positive, CW negative. Its length bound is the total loop interval half-width in metres, including outward-rounded accumulation across authored curves.

The coordinator added this region API to the task:

```rust
pub fn validate_curve_region(
    outer: &CurveLoop,
    holes: &[CurveLoop],
    tolerance: CurveTopologyTolerance,
) -> Result<Vec<LoopReport>, GeometryError>;
```

It requires a CCW outer loop and CW holes; reports place the outer loop first. Cross-loop contacts report `LoopIntersection`; crossed or nested holes report `OverlappingHoles`; separated external holes report `HoleOutside`. Hole indices are zero-based within the holes slice. Individual loop errors carry the loop index, including outer index zero.

`correspondence` exports `ArcKnot` and `MonotoneArcMap::new/evaluate/inverse` exactly as planned, plus a read-only `knots()` accessor. The map and knot types derive `Debug`, `Clone` and `PartialEq`; knots also derive `Copy`. Coordinates are nonnegative and strictly increasing on both axes by more than the supplied metre tolerance. Nonzero chain subintervals are supported. Input bounds are strict; no extrapolation or silent endpoint clamping occurs. Source/target direction belongs to the directed chain.

## Numerical behavior

- Source lengths use `curve_ops::interval_length`, not display chords. Per-curve intervals are added outward; an aggregate wider than the requested bound rejects. Analytical Green integrals measure line, cubic and circular-arc area, with translation to a nearby origin for the arithmetic.
- A cubic's derivative control vectors must certify monotonicity in a projection before that span is treated as injective. Circular spans subdivide to quarter turns and use positive-weight rational-quadratic control hulls. Unresolved injectivity refines or returns `NumericalLimit`.
- Nonincident curve spans use control-hull-to-chord envelopes. A lower distance bound must exceed `positional_m` to certify separation. A certified contact rejects. Remaining uncertainty triggers subdivision; a coarse chord that misses a cubic crossing never establishes simplicity.
- Incident spans use separating hull cones at their intended shared endpoint. The cones also bound the effect of floating endpoint discrepancies to the junction neighborhood; a near-parallel shallow crossing cannot be hidden by different endpoint evaluation values.
- Gaps larger than the floating evaluation guard are not joined automatically. Gaps beyond positional tolerance reject as a degenerate/open loop; smaller authored gaps return `NumericalLimit` and require explicit source repair or a connector. Circular endpoint evaluation roundoff remains usable.
- Region validation certifies separation for every pair of different loops. Containment uses a winding number only after refining each curve/chord capsule until it excludes the query point, establishing a homotopy that preserves winding. It does not rely on `Polygon::new` applied to a coarse display polygon.
- Tessellation returns an open vertex list, with no repeated first vertex. One- and two-curve loops receive enough subdivision to avoid collapsing a closed cubic to fewer than three vertices. Tessellation is a display approximation, not a topology certificate.
- Nonfinite intermediate distances reject explicitly. They cannot be silently discarded by floating minimum/maximum operations and become a false display error bound.

## Limits

These are conservative `f64` predicates using the supplied physical budgets, not exact-arithmetic topology. Positional tolerance defines nonincident clearance and the incident-junction neighborhood; features below that scale can reject. Coordinate precision must fit within one sixteenth of the requested positional/display budget. Very acute or ambiguous joins can exhaust bounds even when an exact-arithmetic solution might exist.

Depth is limited to 64, with 262,144 bounded subdivision/pair/containment or tessellation visits per relevant operation. Numerical-limit outcomes are explicit. The curve-length dependency also has its own bounded work and local error allocation; very tight length requests can conservatively refuse before a global optimal subdivision would have exhausted the same budget. No source geometry is mutated to avoid these outcomes.

This task does not establish offset validity, arbitrary Boolean operations, cloth readiness, source identity migration or manufacturing/fit quality.

## Verification evidence

The initial tests failed because the planned modules were absent. The region extension independently failed because `validate_curve_region` was absent. Additional adversarial tests reproduced and then fixed: a closed cubic collapsing under coarse tessellation; a shallow crossing hidden by a tiny endpoint discrepancy; nonfinite flatness being suppressed; and a 400-span square perimeter lying outside the reported total length interval because summation roundoff had been omitted.

Final owned-scope command, run in the shared feature worktree:

```text
cargo test -p tools-frontend-geometry --test boundary --test correspondence
```

Result after independent review correction: **20 boundary/region tests and 7 correspondence tests passed**. Boundary tests ran in approximately 0.19 seconds; this run produced no warnings.

The independent reviewer found that extreme finite map endpoints could overflow the interpolated output when a fraction rounded to one. The exact forward and inverse regression failed first. Interpolation now evaluates from the nearer endpoint and explicitly rejects nonfinite output. This preserves finite results inside the endpoint range without extrapolation.

Integration correction: boundary length aggregation now calls the shared `curve_ops::sum_length_estimates` helper. This removes five `f64::next_up/next_down` calls unavailable under the declared Rust 1.85 MSRV while retaining the same outward-rounded interval accumulation and final requested-budget check. The existing 400-span square regression remains green. After this change, all 20 boundary and 7 correspondence tests passed. `cargo clippy -p tools-frontend-geometry --all-targets -- -D warnings` also passed after the curve owner updated three equivalent range assertions in its own tests. Boundary source SHA-256: `28c6f71741c761f712a67ee7e76929c2a2d296adf7ba7e411c76048bdce46978`.

The last full geometry run before the final additional accumulation/intermediate guards passed the then-current 18 boundary, 6 correspondence, 14 curve-ops and 15 preexisting geometry tests, plus doc tests. The coordinator should rerun the full crate once concurrent offset work is frozen; this report does not claim that unfinished module passed.

Analytical oracles include semicircle and full-circle area/perimeter, the cubic `x=t, y=3t(1-t)` with area `1/2` and arc length `sqrt(10)/2 + asinh(3)/6`, and a unit square with 400 authored line spans. Independent topology fixtures cover curved-hole containment, holes outside/nested/crossed, true corners, reversal, nonadjacent near-contact, hidden cubic crossings, and a circle-hole clearance accepted at 2 micrometres and rejected at 20 nanometres under a 100-nanometre positional profile.
