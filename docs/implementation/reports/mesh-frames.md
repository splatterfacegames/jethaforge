# Generic affine composition and oriented frames

Bounded shared dependency for a consuming application's rig adapter. No body assets, anatomy, provider conventions, hierarchy semantics, manifests, dependencies, or serialization changed. This packet is separate from the reviewed geometry overlap/restriction packet.

## API

```rust
Frame { matrix: Mat4, transverse_sine: f64 }
SegmentFrame {
    matrix: Mat4,
    length: f64,
    plane_altitude: f64,
    transverse_sine: f64,
}

frame_from_y_x_counted(
    origin: Vec3, y_direction: Vec3, x_hint: Vec3, profile: &MeshProfile,
) -> MeshResult<Counted<Frame>>

segment_frame_counted(
    head: Vec3, tail: Vec3, plane: [Vec3; 3], profile: &MeshProfile,
) -> MeshResult<Counted<SegmentFrame>>

compose_affine_counted(
    a: &Mat4, b: &Mat4, profile: &MeshProfile,
) -> MeshResult<Counted<Mat4>>
```

These APIs live in `tools_frontend_mesh::frames`; coordinator-owned root reexports expose the same functions/types. All matrices remain column-major affine matrices acting on column vectors. All outputs are checked ordinary Float64 values, **not** rigorous physical or coefficient error enclosures. Success is not a physical calibration, source roll-parity, valid skeleton, bind coherence, collision readiness, or anatomy claim.

`compose_affine_counted(a,b)` means `a*b`, applying `b` first. Both operands must have finite coefficients and exact affine last row `[0,0,0,1]`. Finite singular matrices are accepted, matching current joint-pose semantics. Product arithmetic is checked for finite affine output; no invertibility or numerical-accuracy certificate is implied. Callers needing an inverse continue using the existing checked `invert_affine_counted`; there is no new inversion implementation.

## Frame convention

The direction API places the original `origin` in the translation column. +Y aligns with `y_direction`. +X aligns with the normalized projection of the signed `x_hint` onto Y's perpendicular plane. Z is X cross Y. All three basis columns are normalized and the final basis is checked for positive handedness and orthonormality within ordinary floating-point encoding error.

Direction magnitudes are scale-free: normalization divides by the largest absolute component before taking a norm. Finite subnormal and maximum-magnitude directions are admitted when their orientation is resolved, even if the unscaled direction length would overflow. The physical position tolerance is not applied to direction magnitudes or world-origin distance.

The hint and Y are normalized first. Their cross-product norm supplies the approximate transverse sine. It must exceed `max(profile.relative_tolerance, 128*f64::EPSILON)`. The algorithm computes `Z = normalize(hint cross Y)`, then `X = normalize(Y cross Z)` and refreshes `Z = normalize(X cross Y)`. This implements the signed orthogonal projection without subtracting nearly equal parallel vectors. Zero or unresolved near-parallel hints return an error; no axis is guessed. Final unit-length and pairwise-dot residuals must be within 256 Float64 epsilons, with positive orientation from the existing shared affine predicate.

## Segment and plane admission

The segment wrapper supplies `tail-head` as Y and the ordered plane normal `(p1-p0) cross (p2-p0)` as the X hint. Swapping two plane points reverses X and Z while preserving Y. Reflections of source coordinates retain the explicit ordered-cross convention; no external application's roll convention is inferred. An oblique plane normal is orthogonalized, rather than being required to start perpendicular to the segment. There is no requirement that one segment's head meet another segment's tail.

All five input points are validated before geometry. The physical admission threshold is

```text
position_tolerance + relative_tolerance * diagonal(bbox(head, tail, p0, p1, p2)).
```

Segment length and the plane triangle's minimum altitude must exceed this threshold. The threshold depends on point-set extent, not absolute world coordinates. Nonrepresentable differences, lengths, or threshold arithmetic fail explicitly.

For plane edges `a = p1-p0`, `b = p2-p0`, use their independently normalized directions to compute the ordered normal and plane-angle sine. Let `L` be the longest of the three triangle edge lengths. The minimum altitude is computed as

```text
min(|a|,|b|) * (max(|a|,|b|)/L) * sin(angle(a,b)).
```

This equals `|a cross b|/L`; arranging the calculation this way avoids multiplying two world-unit edge lengths. The ratio is mathematically in `[1/2,1]`, preventing an unnecessary extreme edge-length division. Tests exercise both raw-cross underflow and overflow scales. The plane sine must also exceed the same dimensionless angular floor. Repeated/collinear or unresolved plane points are refused. Returned length, altitude, and sine are approximate geometric metadata, not certified lower/upper bounds.

## Reuse and work

`skin::affine` and `skin::matrix_product` were moved to `transform` as crate-private helpers. Their bodies, arithmetic order, accepted singular-pose behavior, and product charge are unchanged. Skinning imports them from that module. Existing inversion and iterative hierarchy traversal remain unchanged. No second hierarchy evaluator or matrix multiplication kernel was added.

A single `Work` meter charges before each admitted vector and bounded vector/matrix stage. No nested frame call resets the allowance. Successful fixed counts are independently asserted:

| Operation | Work |
| --- | --- |
| Direction frame | 13: 3 vector admissions + 10 normalization/cross/norm/final-basis stages |
| Segment frame | 31: 5 point admissions + 16 extent/segment/plane stages + 10 shared frame stages |
| Affine composition | 3: 2 matrix admissions + 1 shared product |

Zero and every tested one-less budget fail with `work_limit`; each exact reported budget succeeds. Work counts bound fixed algorithm stages rather than individual floating-point instructions or wall time. `MeshProfile` is validated consistently with existing shared APIs; these fixed-input operations allocate no input-sized derived arrays.

## Verification and review freeze

The first active API stubs produced **eight intended behavioral failures** in nine tests. Implementation made all nine green. Independent literal/analytic oracles cover noncommuting matrix order, a finite singular pose, origin preservation, signed plane ordering, reflected input coordinates, oblique projection, unit axes, non-axis direction normalization at subnormal/maximum scales, physical extent translation invariance, minimum triangle altitude, tiny well-conditioned geometry, near-parallel/collinear refusal, nonfinite input, overflow, and exact work boundaries.

Fresh verification uses an isolated target directory because a simultaneous root clean-export build shares the usual target and can leave a same-package artifact from the exported source snapshot:

```text
cargo test -p tools-frontend-mesh --locked --target-dir D:/codex-build/mesh-frames/target
cargo clippy -p tools-frontend-mesh --all-targets --no-deps --locked --target-dir D:/codex-build/mesh-frames/target -- -D warnings
```

**78 tests passed**: all 69 existing mesh tests, including all 28 skinning regressions, plus 9 frame tests. Strict Clippy passed. Scoped rustfmt checks cover only the four owned source/test files; coordinator-owned `lib.rs` formatting is left to the coordinator.

Frozen SHA-256:

| File | SHA-256 |
| --- | --- |
| `src/frames.rs` | `f4590b1856870b638c4ef8ab6cc8342c07c9b3a109fd4020cc138c3e54c25841` |
| `tests/frames.rs` | `606c1bd2b6468a9b0bdca266788cbb0abd3c4166f3886591d1ad4707ba8782f0` |
| `src/skin.rs` | `208fbc2d99286f36579d9eafe13de0a724b5f7777d7c4337312df7ba530b8217` |
| `src/transform.rs` | `de011addfdc32f8ed8914327253db115f86a392b09c80be970c9a993de416c8a` |

## Addendum: counted mesh tolerance

The coordinator separately approved an accounting-only addition to `validate.rs` while the four frame/extraction files remained frozen:

```rust
mesh_tolerance_counted(&Mesh, &MeshProfile) -> MeshResult<Counted<f64>>
```

It creates one `Work`, calls the unchanged `check_mesh` once, and returns that meter's actual successful count with the existing tolerance value. `mesh_tolerance` delegates and discards the count. Admission, numerical arithmetic, thresholds, and errors are unchanged; no second validation traversal is used. Consumers can debit this result before a subsequent stage instead of silently spending a fresh full budget.

Two original tests in `tests/counted.rs` were observed red against a stub that correctly computed the tolerance but reported zero work: the independent admission count was 0 instead of 7, and composed normalization+tolerance reported 11 instead of 18. The final wrapper made both green. The three-vertex/one-face fixture independently charges three vertex visits, one face visit, and three corner visits. Its tolerance oracle is `1e-10 + 1e-12*sqrt(2)`. Exactly seven units succeed; six and zero fail. Reflection costs eleven units, so the composed eighteen-unit budget succeeds and seventeen fails. Results/counts remain identical with 7, 10,000, or `u64::MAX` allowance; wrapper errors and malformed-index errors agree.

Fresh additive gate: `cargo test -p tools-frontend-mesh --test counted --test normalization --locked --target-dir D:/codex-build/mesh-frames/target` passed all **33 tests**, including the two new tests. Strict all-target mesh Clippy and scoped rustfmt passed. No frame/extraction file changed.

| Additive file | SHA-256 |
| --- | --- |
| `src/validate.rs` | `dabad602a2a1cfda8d57683ab4328017f0ff5e3d1e5228ee9df414f6723a8f2f` |
| `tests/counted.rs` | `a8b967f7a7efeb25ae552f7213b6a3816bbac3fd20912fa1126a49136d6f3a51` |
