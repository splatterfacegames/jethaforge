# Independent curve-region point classification review

Disposition: **accepted for the documented bounded API; no material defect found**. This review covers the new `PointLocation` and `classify_point_in_region` capability, not downstream dart semantics or the complete garment feature set.

Reviewed frozen inputs:

- `crates/tools-frontend-geometry/src/boundary.rs`, SHA256 `0B62FBA47ABC4067EED9345AA2E55135EE1C73CACFF96FB33EA5236A9208DC73`.
- `crates/tools-frontend-geometry/tests/boundary_point.rs`, SHA256 `7FE803D28FF4503743CA33F4EC83905DD7EAAD9D5CAFBCB9F114E1DCD77ACCA8`.
- `docs/implementation/reports/curve-point-classification.md`, plus the reused region validation, native-span preparation, chord-envelope and winding helpers.

Both source/test hashes were checked again after verification and remained unchanged. No implementation, test, manifest or index edits were made by the reviewer.

## Contract and implementation assessment

The implementation validates the complete region before admitting a location, including when the query is apparently outside or already on an edge. A nonfinite query is rejected before region work. Thus a known contact cannot hide invalid outer/hole topology.

`Boundary` requires a demonstrated point-to-native-curve distance inside the caller's positional band. Conservative chord envelopes establish either contact or clearance; ambiguous threshold comparisons refine or return a numerical limit. A later known contact can establish `Boundary` when another boundary's threshold remains uncertain, while the absence of a contact retains the earlier error. This does not turn uncertainty into a qualified inside/outside result.

After boundary clearance, the existing refined curve/chord winding proof determines material membership. Concavity and hole winding remain meaningful. The query participates in the coordinate guard, projection intermediates are checked before clamping, and the new phases share a finite work budget with the caller's depth bound.

These remain conservative floating-point predicates with the documented coordinate guard. This review does not reinterpret them as arbitrary-precision exact arithmetic, a cached query index, or a constant-time algorithm.

## Fresh verification

`cargo test -p tools-frontend-geometry --test boundary_point`: **11 passed, 0 failed**.

An independently compiled external harness at `D:/codex-build/review-probes/curve-point-classification.rs` added five test groups containing **245 classification calls**, all passing:

- **64** points against a concave axis-aligned L region, checked with an independent union-of-rectangles membership predicate.
- **119** noncardinal circular queries across 17 angles and seven radii: deep inside/outside, clear points four band widths away, exact radial boundary points, and contact from both sides at one quarter of the band width.
- **42** cubic queries across seven noncentral abscissae using the independent polynomial oracle `y = 3x(1-x)`: interior, exterior and known contact points. The curve is not replaced by its endpoint chord.
- **13** queries against two disjoint circular holes and a translated/rotated line region, including hole interiors, material, contacts, exterior and bands on both sides of an oblique edge.
- **7** threshold/topology/limit cases: exact band threshold remains a numerical limit at bounded depth; resolvable values just below/above it classify correctly; nested holes, touching holes, an unresolved endpoint gap and excessive requested depth reject.

The external groups completed in 10.26 seconds in the shared debug environment. This is observed verification time, not a performance guarantee. The external harness imports the owned fixture helpers but supplies its own query construction and analytical expected results.

## Scope limits retained

Exactly-at-threshold and precision-limited queries may return `NumericalLimit`; callers must preserve that result rather than treating it as material or boundary. Complete region validation is repeated for each call; reuse/caching is outside this addition. The separate cubic arc-length local-budget refinement issue reported by the construction feature owner remains a future measurement task and is not a defect demonstrated in this point-classification addition.

## Deferred measurement follow-up reproduction

The coordinator requested preserving the separate local-budget issue without changing implementation before the current shared checkpoint publishes. A minimal independent reproduction against the current shared library is:

```rust
let curve = Curve::cubic(
    p(0.25, 0.5), p(0.24, 0.55), p(0.16, 0.55), p(0.15, 0.5),
);
interval_length(&curve, ParameterInterval { start: 0.0, end: 1.0 },
                1.5625e-10, 24)
// Err(NumericalLimit {
//     operation: "cubic interval length",
//     requested: 1.5625e-10,
//     achievable: 3.233329900461578e-15,
// })
```

This is the cubic intake path from Atelier `tests/features.rs::explicit_boundary_intake_is_measured_separately_from_mouth_chord`; the feature search reserves `min(curve_length_m, positional_m) / 64` for the length/inversion budget. The feature owner also reported the same limitation in `congruent_curved_legs_close_after_one_leg_is_split`, whose congruent cubic legs are split at parameter 0.4. The failing local interval width is not the aggregate achievable error: recursive budget halving can demand an unattainable leaf budget before exhausting the requested global precision. A future global-budget refinement must retain conservative bounds, finite work/depth limits and real failures at unattainable precision.

The minimal scratch reproducer is `D:/codex-build/review-probes/cubic-length-local-budget.rs`. No measurement implementation changes were made during this classification review.
