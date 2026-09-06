# Independent mesh surface review

Reviewer: `shared_curve_boundary`. Scope: the complete shared `tools-frontend-mesh` numerical surface files `types.rs`, `validate.rs`, `transform.rs`, `bvh.rs`, `section.rs`, their normalization/section tests, implementation report, and the body plan's Task 2 plus section portion of Task 3. No production or test source was edited by this reviewer.

Status: **both reproduced BVH findings are independently verified resolved**. The subsequent counted-work API also passed its separate review recorded below. A query-local diagnostic integration requirement is still recorded below. This is not a whole BODY-01/BODY-02 acceptance review.

## M1 — resolved: finite ray input could return an infinite surface position

Location: `crates/tools-frontend-mesh/src/bvh.rs`, `TriangleBvh::surface_point` (currently line 293) and its unchecked use in `raycast`.

The surface point is accumulated as three weighted coordinates without checking the final position. Even a convex combination of finite coordinates can overflow because of intermediate rounding. `nearest` subsequently calls checked `distance_between`, but `raycast` returns the unchecked position directly.

Exact reproduction against the current compiled shared library:

```rust
let max = f64::MAX;
let previous = f64::from_bits(max.to_bits() - 1);
let mesh = Mesh {
    positions: vec![[max, 0., 0.], [max, 1., 0.], [max, 0., 1.]],
    triangles: vec![[0, 1, 2]],
    vertex_ids: vec![0, 1, 2],
    face_ids: vec![0],
};
let tree = TriangleBvh::build(&mesh, &profile).unwrap();
let result = tree.raycast(
    [previous, 0.48885045431813845, 0.01595230668702792],
    [1., 0., 0.], 3e292, 10000,
);
```

Profile: position tolerance `1e-10`, relative tolerance `1e-12`, maximum 1000 vertices/triangles, work 100000.

Observed:

```text
Ok(Some(RayHit {
  point.position: [inf, 0.48885045431813845, 0.01595230668702792],
  point.anchor.barycentric: [0.49519723899483364, 0.48885045431813845, 0.01595230668702792],
  distance: 1.99584030953472e292
}))
```

Resolution: surface interpolation now scales each coordinate into a bounded convex range, checks finite output, and propagates errors from the BVH's checked surface-point helper. The exact independent probe now returns X equal to finite `f64::MAX`; the owner also added the exact regression. Anchor evaluation uses the same checked interpolation.

## M2 — resolved: an unrelated coplanar triangle blocked a valid bounded ray hit

Location: `bvh.rs`, the leaf loop in `raycast` (currently line 270) and `ray_triangle`'s unconditional coplanar-plane error (currently line 367).

A leaf's aggregate box intersects the ray, so every face in that leaf is tested. A triangle merely sharing the ray's plane triggers `coplanar_ray`, even when that triangle misses the ray and lies beyond the maximum distance or an already found nearer hit. Therefore unrelated geometry can disable picking or distance queries.

Exact reproduction:

```rust
let mesh = Mesh {
    positions: vec![
        [1., -1., -1.], [1., 1., -1.], [1., 0., 1.],
        [3., 3., 0.], [4., 3., 0.], [3., 4., 0.],
    ],
    triangles: vec![[0, 1, 2], [3, 4, 5]],
    vertex_ids: (0..6).collect(),
    face_ids: vec![0, 1],
};
let tree = TriangleBvh::build(&mesh, &profile).unwrap();
let result = tree.raycast([0., 0., 0.], [1., 0., 0.], 2., 10000);
```

Expected: the unambiguous transverse face-0 hit at distance `1`. The second triangle is at `x >= 3`, `y >= 3`, while the ray segment has `0 <= x <= 2` and `y = 0`.

Observed: `Err(MeshError { code: "coplanar_ray", target: None, ... })`.

Resolution: the implementation now clips the finite ray interval against the three barycentric half-spaces of a coplanar triangle, records the earliest actual overlap, and compares that overlap with the final nearest transverse hit. The exact independent probe now returns face 0 at distance `1`. Owner regressions additionally verify an off-triangle ray that intersects the triangle's box, and an actual coplanar overlap behind the nearest hit in both face orders. Actual preceding or coincident coplanar overlap remains an explicit refusal.

## Query-local section diagnostic support

The coordinator requires an intact selected contour to remain measurable when unrelated components are open or ambiguous. The current `MeshError.target: Option<u64>` is not uniformly a source entity: `open_contour` targets the result-local contour ordinal, several other codes target a face, and `branched_section` can target a vertex. More importantly, an edge-intersection branch and a nonmanifold coplanar edge both erase their source identity with `target: None` (`section.rs`, currently lines 200 and 216).

For those two cases a consumer cannot establish whether the diagnostic affects its selected contour from `Section` alone. Comparing raw target IDs to `support_faces` would mix identity spaces; rejecting every selected contour whenever such a global diagnostic exists would invalidate unrelated intact geometry. `closed` alone also does not identify all ambiguity: a trail can return to a branch start and be marked closed.

Provide explicit section-local diagnostic support while source graph keys are available: typed source vertex/edge/face references and/or affected contour ordinals, with an explicit global/unknown scope when localization cannot be established. This is a concrete integration requirement rather than a request to infer anatomical meaning in the shared library.

## Verified behavior and review limits

The reviewed code preserves stable face IDs and canonical barycentric ordering by ascending stable vertex IDs. Reflections correct triangle winding while keeping anchor identity. Transforms reject non-affine or unresolved bases and finite-output overflow. Validation distinguishes edge/vertex manifoldness, boundary edges, adjacent winding and source-connected face components; it leaves self-intersection status `NotChecked` and establishes no signed interior.

Sections key joins by exact source vertex/edge identity and preserve coincident disconnected surfaces, all contours, coplanar diagnostics, branches and open paths. No proximity weld or largest-contour selection was found. BVH construction/traversal and section input expansion have explicit work accounting; exhausted budgets do not return a partial success.

The two independent probes were compiled from stdin with `rustc --edition 2024`, linked against the current shared mesh rlib, and executed from the ignored `.tools` directory. No probe code was added to production or checked-in tests. The exact inputs above are sufficient to reproduce both findings as owner regression tests.

Independent `cargo test -p tools-frontend-mesh` during review observed 23 normalization tests passing and the owner's newly added `collapsed_anchor_support_fails_without_rejecting_an_unrelated_valid_face` regression intentionally red. The owner reported this narrowly authorized fix in progress before the run; it is not counted as a newly discovered finding here. Full-suite success must be re-established after that fix and the BVH findings are resolved.

Independent `cargo test -p tools-frontend-mesh --test sections` subsequently passed all 10 section tests. No production or checked-in test changes were made by the reviewer.

### Independent resolution verification

After the owner froze the BVH and anchor corrections, the reviewer read the changed interpolation, surface-point, bounded coplanar-clipping and required-anchor-face checks, reran both original external probes with assertions, and ran:

```text
cargo test -p tools-frontend-mesh --test normalization --test sections
28 normalization tests passed
10 section tests passed
```

Both probes passed: the extreme finite ray returned a finite position at `f64::MAX`, and the unrelated-coplanar fixture returned face 0 at distance 1. The separately added degenerate-anchor regression also passed. Verified `bvh.rs` SHA-256 is `990b969539f271d36af12cd5dd2fcc404107f6ff575eaba54d6d7fdc26d58cd6`.

A full crate run initially encountered the owner's three intentionally red `counted.rs` work-reporting stubs. Those APIs were introduced after the original review freeze and have not been approved by the findings closure above. Their work-accounting semantics and final gate belong to a distinct follow-up review once frozen.

### Separate counted-work API review

After the counted API freeze, this reviewer read the complete `Counted<T>`, `Work` counter change, both counted implementations, compatibility wrappers and three added tests. No material finding remains in this narrow addition. The reported consumption comes from the same `Work` instance that enforces the operation limit; the compatibility wrappers invoke it once and discard only the counter. Successful counters do not depend on unused allowance. Failure still returns an error rather than a partial value; callers that intend to continue after a failed stage must define their own failure-budget policy, since this API reports successful consumption only.

An additional independent external probe used hand-counted constants for a single triangle: identity transform consumes `10`, reflected transform consumes `11`, and validation consumes `31` work units. These values remained exact with an initial `u64::MAX` allowance. Sequential identity transformation and validation succeeded with exactly `41` units; validation with `30` units returned `work_limit`. This avoids relying only on a counter's own value as its test oracle.

Final independent gates after that freeze:

```text
cargo test -p tools-frontend-mesh
3 counted + 28 normalization + 10 section tests passed; doc tests passed
cargo clippy -p tools-frontend-mesh --all-targets -- -D warnings
passed
```

Counted review snapshot SHA-256 values:

- `types.rs`: `30612c5630857d3ad0c8bc2e7d2cb5049ba1252f0c400213f7b771ff1e27c990`
- `transform.rs`: `ecfff7c3fd35a8e71743986b3852888a55b70b165f04c911cc7381db39f21cd8`
- `validate.rs`: `7095679afb702ea69e0d794684e4680651e032bc66982e1e31cdad05847b9b32`
- `tests/counted.rs`: `4152782274c23b2e7fe9a8ec975ecf4854d842bf14fc3121349de6a94fd099d5`
