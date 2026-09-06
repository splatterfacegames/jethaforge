# Generic CPU position skinning

Date: 2026-09-07. Bounded implementation of the skin-position half of body-engine plan Task 7. The complete Task 7, BODY-01 and BODY-02 acceptance remain open.

## Owned changes and contract

- `crates/tools-frontend-mesh/src/skin.rs`: pure `Influence`, `Joint`, `Rig`, `Skin`, `Pose`, `SkinSpace`; `evaluate_skin`, `evaluate_skin_counted`, `evaluate_skin_in_space`, `evaluate_skin_in_space_counted`.
- `crates/tools-frontend-mesh/tests/skinning.rs`: original literal numerical and validation fixtures.
- Authorized dependency edit in `src/transform.rs`: `invert_affine_counted` returns the actual successful existing elimination count; the existing `invert_affine` delegates without changing result/error semantics. Its affine orientation validator is reusable within the crate.
- Coordinator-owned registration: `src/lib.rs` module/reexports and `Work::remaining` in `src/types.rs`.

No dependencies, manifests, schemas, wire registrations, imported body assets, Atelier domain modules or animation adapters changed in this packet. No external application code or asset is used by the kernel.

All matrices are column-major affine Float64, acting on column vectors. All positions and translations use one consistent caller-declared length unit. `Joint.rest_local` is the declared bind hierarchy. `Pose.local` contains absolute replacement local matrices in the exact joint-array order; it is not multiplied implicitly by `rest_local` as a pose delta. Rig, skin, morph and mesh arrays must refer to the same exact caller-owned inputs; stable-ID remapping is not guessed.

Each `inverse_bind[j]` maps the source mesh's original local bind coordinates into that joint's bind-local coordinates, including any mesh-node bind placement. Therefore `bind_global[j] * inverse_bind[j]` must agree on a common mesh-bind-to-rig-bind affine transform, which may be nonidentity. Requiring each inverse bind to equal only the inverse joint global would discard legitimate mesh-node placement.

For source position `p`, full mesh-local morph delta arrays `d[k]`, morph weights `m[k]`, influences `w[j]`, and absolute pose globals `G[j]`, the evaluated position is:

```text
p_morph = p + sum_k(m[k] * d[k])
p_out = inverse(mesh_to_world) * rig_to_world
        * sum_j(w[j] * G[j] * inverse_bind[j] * p_morph)
```

`evaluate_skin` uses identity current mesh/rig frames. The `in_space` variants explicitly supply those two current frames. Their output is current mesh-local position data. The returned mesh preserves every source vertex/face ID and triangle corner order, including unused vertices. No input is mutated. A reflected or collapsed pose can deform topology; the kernel does not silently reorder triangles to claim corrected orientation.

## Validation and numerical bounds

Admission runs the existing shared mesh/profile checks with the same total work meter. The kernel additionally rejects mismatched counts, duplicate/empty joint IDs, invalid parent or influence indices, cycles, incomplete/empty weights, duplicate per-vertex joint entries, nonfinite weights/deltas/matrices and projective matrices. Every morph delta is validated even when its weight is zero. Every influence index is validated even when its weight is zero.

Skin weights must lie in [0,1] and sum to one within 32 Float64 epsilons, a fixed dimensionless encoding tolerance independent of geometric tolerances. All influences are evaluated; there is no top-four truncation, normalization, repair or fallback joint. Finite morph weights may be negative or exceed one: these are explicit authored shape coefficients rather than skin probabilities.

Bind-local transforms, inverse binds, composed bind globals, common bind maps and coordinate frames must be nonsingular under the existing scaled affine predicate. Actual current joint pose matrices only require finite affine form: a collapsing pose may produce a degenerate output and needs subsequent geometric qualification. Current mesh-to-world inversion uses checked shared affine inversion; no pseudoinverse is substituted.

Bind coherence uses outward-rounded interval matrix products accumulated through the complete bind hierarchy. Sparse exact zero/one identities are preserved. Nontrivial products/additions are enclosed with directed Float64 rounding. Differences must be bounded within the declared thresholds, including accumulated arithmetic uncertainty:

- Dimensionless basis coefficients: relative tolerance times the maximum absolute compared coefficient, with dimensionless unit scale floor 1.
- Translation coefficients: the shared admitted mesh tolerance, absolute position tolerance plus relative tolerance times the source bounding-box diagonal. World-origin distance does not inflate this threshold.

A certified disagreement returns `inconsistent_bind`; an enclosure that cannot resolve agreement within tolerance returns `unresolved_bind`. Geometric position tolerance cannot hide disagreement in a matrix basis. Intermediate nonfinite or unrepresentable results return an error. Output positions themselves use checked ordinary Float64 linear blend skinning; the result is not an interval-certified deformed surface or a physical body measurement.

One total budget covers mesh admission, joint identities, array and hierarchy visits, matrix stages, morph validation/application, influence validation/application, source vertices and copied faces. The iterative hierarchy visits do not use recursive call-stack depth. Derived array allocations follow admission charges. Nested inverse calls receive only `Work::remaining()`, and their actual returned work is debited from that same meter. `Counted<Mesh>.work_used` is actual charged work, independent of unused allowance. Work units bound algorithm visits; they are not a wall-clock deadline or count of individual floating-point instructions.

## Verification

The initial 23 behavioral tests were observed failing against the unimplemented kernel/counting stub. They cover the plan's two-joint oracle, source mesh bind placement, current mesh/rig transforms, unsorted hierarchy, identity/topology preservation, malformed inputs and total-budget boundaries. Implementation made those tests pass.

A later adversarial test exposed a missing check: two individually nonsingular tiny bind scales could compose to a singular Float64 bind global while the kernel still returned a mesh. The permanent test failed with an unexpected successful mesh; validating the composed bind globals and common bind maps corrected it. Additional meaningful coverage checks five influences, multiple weighted morphs, a 2,000-joint reversed-storage chain and work charged for inactive morph targets.

Independent literal oracles include:

| Fixture | Expected position |
| --- | --- |
| Plan two-joint, full child weight, morph before skin | `(-1, 2, 0)` |
| Same input, half root / half child | `(0, 2, 0)` |
| Rotated rig frame and translated current mesh frame | `(5, -5, 0)` |
| Nonidentity mesh bind, noncommuting current frames | `(1.5, 2, 3)`; bind pose restores `(1, 2, 3)` |
| Child stored before parent, noncommuting parent rotation, weighted result | `(-1, 2.5, 0)` |
| Two weighted morph targets followed by nonuniform skin | `(3, 2, 0)` |

Fresh verification at this source checkpoint:

- `cargo test -p tools-frontend-mesh --test skinning --locked`: 28 passed.
- `cargo test -p tools-frontend-mesh --locked`: 69 passed across all mesh tests, including 41 existing tests.
- `cargo clippy -p tools-frontend-mesh --all-targets --no-deps --locked -- -D warnings`: passed.
- `rustfmt --edition 2024` applied only to the owned source/test files.

Source checkpoint SHA-256:

| File | SHA-256 |
| --- | --- |
| `src/skin.rs` | `8EA4CD24735328EA3C1D11B72DC68D52E900D0A85B0A64F0D3489300CFAD5CF1` |
| `tests/skinning.rs` | `02A03F2E46FD60D7E9C4BF85ACD46450CE2CFF98C666F8F5829420AD0862189E` |
| `src/transform.rs` | `3F0725E65FDCB0D420EDA077774C54ED1D4925F9802851F2BCDB6224DFACF88F` |

Independent review in `mesh-skinning-review.md` found no blocking issue. The reviewer reran all 28 skin tests and 12 external probes against the frozen Rust source. An independently hand-counted fixture with three vertices, one face, three reversed-order joints, two morphs and nine influences consumed exactly 110 work units: 110 succeeded and every budget from 0 through 109 failed with `work_limit`. Additional probes exercised cancellation ambiguity, definite bind disagreement, 2^-500 frames/binds, common 2^53 world translations and zero-weight inputs. The review report retains the exact fixture and source hashes; this implementation report does not replace that evidence.

## Remaining Task 7 work

The current `Mesh` has positions, triangles and IDs only. No normal/tangent stream can be passed to or returned from this API, so normal/tangent conversion is explicitly unimplemented. Full Task 7 needs a reviewed additive attribute contract: exact vertex/corner correspondence, optional source normals and four-component tangent/handedness data, morph attribute deltas, and a declared conversion policy. That policy must distinguish geometric normals recomputed from deformed triangles from authored attribute directions transformed through an appropriate normal matrix, handle nonuniform/reflected transformations and tangent handedness, and report singular/degenerate cases. No synthetic normal/tangent data is inserted here, and no new wire field is guessed.

Also open: glTF/GLB scene/skin/morph import and its basis/bind adapters, quaternion/TRS validation before matrix production, keyframe interpolation and discontinuities, body pose/reference resources, immutable artifact/wire integration, retargeting, collision readiness and actual pose playback in the editor. This packet establishes reusable CPU position authority only. Neither successful skinning nor an invertible bind proves nondegeneracy, orientation, self-intersection freedom, cloth readiness, inclusive fitting or physical calibration.
