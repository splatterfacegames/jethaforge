# Curve boundary, region and correspondence independent review

6 September 2026. Scope: complete new `crates/tools-frontend-geometry/src/boundary.rs`, `src/correspondence.rs` and their two integration test files, in the shared garment-kernel worktree over baseline `d4262e42eb4f54998a9f7d7b3294f09fa23640e8`. These untracked additions were read in full. Requirements: construction plan Task 2 and the coordinator's curved-region amendment recorded in `curve-boundary.md`: CCW outer loop, CW holes, separated boundaries, containment and nested/overlapping-hole rejection. Unfinished offset, mesh and garment modules were excluded.

**Spec verdict: accepted for the stated conservative numerical Task 2/region scope. Quality verdict: no unresolved material finding in the reviewed snapshot.** One finite-output defect in correspondence was independently reproduced, fixed by the owner and rechecked. The reviewer made no source edits or commits.

## Finding C1 — P2, resolved: finite correspondence inputs could return `Ok(inf)`

Location: `src/correspondence.rs:64`, `MonotoneArcMap::interpolate`.

Exact independent Rust reproduction against the initially frozen library:

```rust
let map = MonotoneArcMap::new(
    vec![
        ArcKnot { source_m: 9.9792015476736e291, target_m: 5.556863229197532e307 },
        ArcKnot { source_m: f64::MAX, target_m: f64::MAX },
    ],
    Tolerance::new(1e-10, 0.0, 32).unwrap(),
).unwrap();
let query = f64::from_bits(f64::MAX.to_bits() - 1);
println!("{:?}", map.evaluate(query)); // originally Ok(inf)
```

Every supplied value is finite and the query is inside the source interval. Subtraction rounding makes its source fraction equal to one; adding the rounded complete target difference to the target start then overflows. The original comment that nonnegative ordered coordinates avoid subtraction overflow did not guarantee finite interpolation output.

The fix evaluates from the nearer output endpoint and checks the final value for finiteness. The owner added exact forward/inverse regressions that require finite in-range results. The repaired code and tests were inspected; the complete targeted suite passed independently. No arbitrary-scale interpolation accuracy certificate is inferred from the finite-result check.

## Boundary and region assessment

- Native curves are subdivided into spans with a certified monotone projection; circular spans are restricted to quarter turns before positive-weight rational hulls are used. A same-span crossing therefore cannot be hidden by treating an arbitrary cubic as its endpoint chord.
- Nonincident pairs are accepted only when chord distance minus both hull-envelope deviations and floating guard exceeds the positional clearance. Unresolved pairs subdivide; contact or exhaustion returns an error. The minimum/maximum operations now reject non-finite distance intermediates before they could suppress NaN into an apparently valid bound.
- Adjacent pairs are not categorically exempt from topology checks. `incident_hulls_separate` at line 646 requires separating hull cones. Recursive pair splitting preserves the exception only for the subpair containing the original join; the other pair receives the full nonincident clearance test. This was tested independently with both a cubic crossing its immediately preceding line and exact adjacent retracing.
- The endpoint policy is explicitly tolerance-qualified: gaps beyond the coordinate-evaluation guard reject even when smaller than user positional tolerance; discrepancies within that guard are interpreted inside a bounded junction neighborhood. Accordingly, acceptance is not a claim of exact-arithmetic simplicity for every tiny raw endpoint discrepancy. Preserve this qualification in status/API claims.
- Length comes from the bounded native-curve measurement API. The loop accumulates lower and upper lengths outward and checks the final aggregate half-width. Area is an analytical signed Green integral translated to a nearby origin, not the area of the display polygon. Winding is refused when the signed area is too small relative to positional and arithmetic guards. `area_m2` is not itself an exported interval certificate.
- Region validation checks individual winding and all inter-loop pairs before containment. `point_angle` at line 456 refines until the query is outside every curve/chord capsule, supporting a winding-preserving homotopy; it does not assume that an arbitrary coarse polygon has the source curve's containment. Outside and nested holes are tested after pair separation. Returned reports preserve outer-first order and signed hole areas.
- Correspondence has strict finite/nonnegative and increasing-knot checks, exact knot returns and strict query-domain refusal. It uses explicit chain coordinates and does not introduce an implicit direction reversal or hidden translation.
- Depth and work limits return explicit errors; the implementation may conservatively refuse valid but unresolved acute/near-contact geometry. These are guarded f64 predicates, including platform trigonometric calculations, not an exact-arithmetic topology proof for all inputs.

## Independent probes

The reviewer compiled probes from stdin to the external build-artifact directory; no probe source was added to the repository. Alongside the finite-overflow reproduction above:

1. **Adjacent cubic crossing:** loop `(0,0)→(1,0)`, then cubic controls `[(1,0),(1.5,1),(-0.5,-2),(1,1)]`, followed by `(1,1)→(0,1)→(0,0)`. The cubic's y polynomial is `3t-12t²+10t³`, with two interior zero crossings; it crosses its preceding line away from their intended join. Result: `SelfIntersection { loop_index: 0 }`.
2. **Concave containment:** outer L polygon `[(0,0),(3,0),(3,1),(1,1),(1,3),(0,3)]`; clockwise square hole `[(1.8,1.8),(1.8,2.2),(2.2,2.2),(2.2,1.8)]`. It is inside the outer bounding box but outside the region. Result: `HoleOutside { hole_index: 0 }`.
3. **Adjacent retracing:** polygon `[(0,0),(1,0),(0,0),(0,1)]`. Result: `SelfIntersection { loop_index: 0 }`.

All topology probes used `positional_m=1e-7`, `length_m=1e-8`, `max_depth=32`.

## Verification

Fresh independent command after the correspondence repair:

```text
cargo test -p tools-frontend-geometry --test boundary --test correspondence --locked
20 boundary/region tests passed
7 correspondence tests passed
0 failures
```

An earlier attempt was blocked by a transient syntax error in the unowned, concurrently edited offset module; it was not counted as a boundary failure. The later command completed successfully. Existing test coverage also includes analytical curved area/length, full-circle and arc-line loops, reversal, hidden nonadjacent cubic crossings, near-tangent curved holes, outside/nested/crossed holes, endpoint-gap refusal, large-coordinate precision refusal, nonfinite flatness refusal and a 400-span perimeter accumulation oracle.

These checks support the implemented cases and rejection paths, not every possible topology or a downstream manufacturing/fit claim. The full repository, unfinished neighboring modules and garment-domain acceptance were not reviewed.

Reviewed SHA-256:

| File | SHA-256 |
| --- | --- |
| `src/boundary.rs` | `702fcd05056ba9df2e63fa4fcc31cb5f1af92d8095572916a3339fe72f3b9d3f` |
| `src/correspondence.rs` | `2c3d8176e1b6f27d8937177034525f80e2bbdd648b50c7659cadea71e9eac01b` |
| `tests/boundary.rs` | `f9c50bd51aa7920b4f0489e91092b864f585bfd8c7f5b0f7e87d7702c68229ce` |
| `tests/correspondence.rs` | `6b93bd7c4898349976ff531adf024c8a92ee9a1601f52c3b7a44c3cea9c17df1` |
