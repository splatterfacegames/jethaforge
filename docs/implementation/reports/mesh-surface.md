# Shared mesh surface implementation evidence

Date: 2026-09-06. Owner: `shared_mesh_surface`. Worktree: `D:/codex-workspaces/tools-frontend-stack/garment-kernel`.

This implements the bounded shared numerical surface portion of body-engine plan Task 2 and `section_mesh` from Task 3. No anatomy, file parser, surface-route/geodesic solver, skinning, collision qualification, or wire schema is implemented by this unit. Root owns manifests, module registration, integration, and commits.

## Owned changes

- `crates/tools-frontend-mesh/src/types.rs`: finite Float64 mesh types, diagnostics, checked distance and signed plane distance, explicit work accounting.
- `src/validate.rs`: stable-ID and buffer admission, face degeneracy, edge incidence, vertex-link manifold checks, adjacent winding, source-connected face components, unused vertex diagnostics.
- `src/transform.rs`: checked affine transform/inverse, reflection winding correction, stable face anchors and corner-weight adapters.
- `src/bvh.rs`: bounded median-split triangle BVH, nearest point and double-sided transverse ray queries.
- `src/section.rs`: source-edge/vertex keyed sections, all contours, source support, explicit open/branch/coplanar diagnostics.
- `tests/normalization.rs`, `tests/sections.rs`, `tests/counted.rs`: 41 original numerical and failure-path tests.
- `fixtures/mesh/v1/{manifest.json,generate.py,prism-metric.json}`: original analytic fixture with deterministic LF output.

## Consumer contract

The body plan's `Mesh`, `MeshProfile`, `MeshValidation`, `SurfaceAnchor`, `SurfacePoint`, `Plane`, `Contour`, and `Section` definitions are implemented without anatomy. Position units are caller-declared and consistent; Atelier supplies meters after an explicit scale decision. All input vertices, including unused joint/helper points, survive transformation with their exact stable IDs.

`SurfaceAnchor.barycentric` follows **ascending stable vertex IDs of the referenced face**, independent of face winding or buffer order. `anchor_from_triangle_weights` converts current triangle-corner weights to that convention; `anchor_triangle_weights` reverses it. Reordering buffers and correcting winding after a reflection leave anchor identity unchanged. Invalid, negative, nonfinite, or materially non-unit-sum weights fail; no input normalization is performed. The partition-of-unity allowance is 32 Float64 machine epsilons and cannot be relaxed by a geometry tolerance profile.

All three anchor APIs reject geometrically degenerate required support as `degenerate_anchor_face` using the exact admitted mesh tolerance. An unrelated degenerate face does not invalidate an otherwise usable anchor. Surface interpolation scales each coordinate before accumulation and bounds final rounding to the source convex hull, preventing finite near-maximum coordinates from overflowing; it does not repair input weights.

`transform_mesh` accepts finite affine column-major matrices with exact last row `[0,0,0,1]`. A numerically unresolved normalized basis determinant fails as `singular_transform`. Negative determinant swaps triangle corners 1/2 while retaining face IDs. `transform::invert_affine` uses scaled partial pivoting and rejects unrepresentable inverses; no pseudoinverse or hidden repair is used.

`distance_between(a,b)` and `signed_distance_to_plane(point,plane)` are reexported with the shared types. Plane normal magnitude does not alter physical distance or section output, including finite subnormal and very large normal magnitudes. Unrepresentable arithmetic reports `numeric_range`.

`validate::mesh_tolerance(mesh,profile)` exposes the identical checked extent-based tolerance used by sectioning. Its admission checks and budget remain active. An original 3-4-5 extent fixture translated by one million units verifies that world position does not enter this tolerance.

`transform_mesh_counted` and `validate_mesh_counted` return `Counted<T> { value, work_used }`. `work_used` is read from the exact `Work` counter that enforced the supplied limit; it is the initial allowance minus remaining allowance, with no separate estimate or copied algorithm formula. The original APIs delegate to these implementations and discard only the count. Successful stage composition must subtract the reported count before constructing the next stage's profile. Errors return no partial successful result.

`TriangleBvh::build(&mesh,&profile)` borrows the exact mesh immutably. Queries are:

```rust
nearest(point: Vec3, max_distance: Option<f64>, max_work: u64)
    -> MeshResult<Option<NearestSurface>>
raycast(origin: Vec3, direction: Vec3, max_distance: f64, max_work: u64)
    -> MeshResult<Option<RayHit>>
```

Results contain an exact source face anchor, Float64 position, and mesh-unit distance. Ray directions normalize internally; maximum distances are finite and nonnegative. Degenerate input faces block BVH construction rather than disappearing from queries. Ties use stable face IDs. A bounded coplanar overlap at or before the nearest transverse hit produces `coplanar_ray`; unrelated coplanar faces or farther overlaps cannot invalidate a nearer result. Barycentric half-space clipping establishes overlap with the actual triangle, not its supporting plane or bounding box. This API does not choose an arbitrary point from a continuum of coplanar intersections.

`section_mesh` joins only equal source vertex/edge identities. Coincident disconnected surfaces remain separate. Coplanar faces produce diagnostics and source patch boundaries; they are never resolved by perturbing the plane. Degree greater than two produces `branched_section`, and separate trails stop at the branch. Open contours remain open. Short segments at or below the explicit tolerance are omitted with diagnostics. No largest-loop or anatomical selection occurs.

Closed contours do not repeat the first point. `support_faces` is sorted/deduplicated. Contour order is deterministic under face-buffer reordering; `Contour.id` is a result-local ordinal. Persisted selections must bind the exact mesh and plane revisions and cannot treat that ordinal as anatomical identity across topology changes.

## Validation and limits

Hard admission failures include invalid profiles, size limits, missing/duplicate identities, nonfinite positions, invalid indices, numerical overflow, and exhausted work. Open and nonmanifold geometry returns an inspectable validation report rather than becoming inadmissible for display.

The performed validation checks are finite positions, altitude-based degeneracy, edge incidences, vertex links, adjacent-face winding, and source-connected face components. Boundary edges list exact sorted source IDs. Unused vertices do not count as face components and have diagnostics. `edge_manifold=Pass` means at most two incident faces per edge, including admissible boundaries. `oriented` means consistent adjacent winding, not outward orientation; a nonmanifold edge prevents an unqualified orientation pass.

**`self_intersection_free` is always `NotChecked` in this implementation. No signed-interior capability is established.** BVH construction alone does not change that status. Consumers requiring collision interior or fit qualification must run the missing intersection/capability checks through a later implementation.

Every input expansion and query traversal uses an explicit work budget; exhaustion returns `work_limit`, with no partial result represented as success. Work units count visited vertices, faces, adjacency entries and nodes, plus a comparison-scale allowance before BVH sorting. They are an algorithmic limit, not a wall-clock deadline. Size limits separately bound accepted element counts. Kernels use Float64 predicates and caller tolerances, not exact arithmetic or a universal geometric error proof.

The fixture profile is position tolerance `1e-10`, relative tolerance `1e-12`, maximum 100,000 vertices, 200,000 triangles and 10,000,000 work units. Additional tests deliberately lower budgets and exercise large/subnormal finite values.

## Verification

Initial compiled behavior stubs failed all 11 normalization and all 9 section tests. The BVH, affine inverse and distance primitives then failed their additional behavior tests before implementation. During one red run another owner's new workspace manifest temporarily lacked a target; the same source/tests were compiled with standalone `rustc` to observe six intended failures. The workspace target was subsequently completed and final verification uses Cargo normally.

Regression tests observed and then resolved these failures: anchor evaluation resetting its work budget; NaN from reciprocal scaling being treated as a passing tiny-face predicate; orientation reported as passing over a nonmanifold edge; normal-scale dependent section failure; subnormal reflection losing winding correction; and geometry tolerance permitting invalid barycentric sums.

Final commands, after the last source change:

```text
cargo test -p tools-frontend-mesh
  3 counted-work tests passed
  28 normalization/BVH tests passed
  10 section tests passed
  0 failures; doc tests passed
cargo clippy -p tools-frontend-mesh --all-targets -- -D warnings
  passed
python fixtures/mesh/v1/generate.py
  passed
```

Analytic oracles include box height `1.8`, volume `0.144`, section perimeter `1.2`; two separate contour perimeters `0.6` and `0.8`; open route `1.0`; nearest distance `0.1`; ray distance `0.8`; a 3-4-5 distance; signed plane distance `-3`; and a sheared/transformed inverse point `(1.5,2,3)`. Expected constants are independent of the implementation. Array reorder, reflected anchor coordinates, original source support, branch/coplanar handling, no-welding behavior and work failures have explicit assertions.

`prism-metric.json` SHA-256: `f2d586ae1ef6afc2542a093d8971f6aece378c473d9e5cab63e935f11dc1d20d`.

No commits or publication were performed by this worker. Full BODY-01/BODY-02 acceptance remains owned by their broader engine and integration work.

## Review fixes

The body reviewer reproduced an anchor on three distinct collinear points returning a numeric height. The new required-face regression now rejects that support through every anchor API while preserving a second valid triangle in the same mesh.

The mesh reviewer reproduced a nonfinite returned ray point from a finite triangle with constant X=`f64::MAX`; scaled convex interpolation now keeps the hit and evaluated anchor finite. A second probe showed an off-ray coplanar triangle blocking a transverse hit at distance `1`; clipping now excludes it. Further regressions cover an overlapping triangle AABB that misses the actual bounded ray, and a coplanar overlap behind the first transverse hit in either face order. Each failure was observed before its fix; final tests and Clippy above were rerun after all fixes.

Structured query-local section diagnostic support remains a review integration item. Current legacy diagnostic targets use code-specific face/vertex/contour identities, and some edge diagnostics lack complete source identity; consumers must not infer relevance by comparing unrelated integer ID domains. No diagnostic schema change is included in this reviewed numerical-fix unit.

## Cumulative-budget integration

The provider review demonstrated that independent shared calls could each consume the same allowance. Root authorized the counted variants as a bounded additive fix. Three new tests first failed against explicit zero-count stubs, then passed using the real counters. They verify that each reported count is independent of unused allowance, that supplying exactly the count succeeds while one less fails, and that a transformed-and-validated chain succeeds at its summed count but fails with one unit less. Existing mesh behavior tests continue to exercise the original wrappers. The provider owner integrates these counts with its own loop charges; that application's end-to-end cumulative-budget proof belongs to its provider tests.
