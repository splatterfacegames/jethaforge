# Independent mesh frame review

Disposition: **accepted for the frozen frame/composition packet and the narrow
counted-tolerance addendum below**. No blocking defect was found. The addendum
does not change the four frozen frame files.

## Readset and scope

Read the complete new `src/frames.rs`, all nine tests, the API/numerical/work
contract in `mesh-frames.md`, the `skin.rs`/`transform.rs` extraction diff, and the
existing vector, profile, orientation and work-meter helpers used by the packet.
The reviewer did not implement these mesh helpers.

SHA-256 paths relative to `crates/tools-frontend-mesh`:

- `src/frames.rs`:
  `F4590B1856870B638C4EF8AB6CC8342C07C9B3A109FD4020CC138C3E54C25841`.
- `tests/frames.rs`:
  `606C1BD2B6468A9B0BDCA266788CBB0ABD3C4166F3886591D1AD4707BA8782F0`.
- `src/skin.rs`:
  `208FBC2D99286F36579D9EAFE13DE0A724B5F7777D7C4337312DF7BA530B8217`.
- `src/transform.rs`:
  `DE011ADDFDC32F8ED8914327253DB115F86A392B09C80BE970C9A993DE416C8A`.

The extraction preserves the old finite-affine admission and multiplication
bodies, arithmetic order, singular-pose acceptance and product charge. Inversion
and hierarchy algorithms are unchanged. All existing skinning tests were rerun.

## Reviewed behavior

Direction frames retain the supplied origin, align +Y with the supplied direction,
and align +X with the signed transverse projection of the hint. The cross order
and refreshed Z column establish a proper right-handed column basis. Scaled
normalization avoids requiring a representable unscaled direction norm. The
dimensionless sine floor rejects unresolved orientation rather than selecting a
fallback axis. The final ordinary Float64 orthonormality/orientation checks are
consistent with the documented output contract.

Segment frames use the ordered plane normal. Reversing that plane order reverses
X and Z while retaining Y; reflected inputs preserve the declared cross-product
sign convention. Oblique hints are projected. The physical threshold uses the
extent of all five input points, independent of distance from the world origin.
Minimum plane altitude is correctly `|a cross b| / longest_edge`. The arranged
factorization keeps the longest-edge ratio between one half and one before
multiplying by the smaller edge and sine, avoiding a squared world-length
intermediate. Nonrepresentable differences, lengths and thresholds reject.

Affine composition computes `a*b` for column vectors, admitting finite singular
poses and rejecting nonaffine/nonfinite results. It makes no inversion claim.

These APIs return **checked ordinary Float64 results**, not interval-certified
physical measurements or an exact mathematical frame. Independent high-precision
comparisons below are numerical tests, not additional production error bounds.
The review does not establish anatomy, roll conventions for a provider, complete
skeleton validity, bind coherence, collision readiness or app rig qualification.

## Executed verification

Used a separate target to avoid concurrent clean-export artifacts:

- `cargo test -p tools-frontend-mesh --locked --target-dir
  D:/codex-build/mesh-frames-review/target`: **78 tests passed**, including all
  69 prior mesh tests, 28 skinning regressions, and 9 new frame tests.
- `cargo clippy -p tools-frontend-mesh --all-targets --no-deps --locked
  --target-dir D:/codex-build/mesh-frames-review/target -- -D warnings`: **passed**.

An independently authored generator/harness exercised **143 additional cases**.
A separate Python verifier used 100-digit arithmetic on exact input f64 values,
constructing the reference X direction by dot-product projection and the reference
triangle altitude from its original area and side lengths.

- **88 direction frames** matched their signed reference basis/origin/sine.
- **18 segment frames** matched their reference basis, segment length and minimum
  plane altitude, including plane-order changes, reflections, oblique planes,
  large translations and scales from `2^-1000` through `2^500`.
- **20 arbitrary affine products** matched independently computed exact integer
  coefficient products, including noncommuting and singular matrices.
- **17 unresolved direction cases** refused as expected, including underflowed
  hints and near-parallel configurations. Classification at the precise rounded
  sine boundary was assessed under the documented ordinary Float64 semantics.

Accepted bases were compared at absolute `1e-12` axis error and `3e-15` sine error;
segment physical metadata was compared at relative `1e-12`. Every admitted output
preserved the exact origin and affine last row and had positive handedness.
The direction generator spans normal scales through approximately `2^1000`, with
additional subnormal, `1e-200`, `1e200` and `1e308` fixtures.

The external Rust harness separately tested **all 50 budgets from zero through
the exact successful counts**: 0–13 for direction frames, 0–31 for segment frames,
and 0–3 for affine composition. Every lower allowance returned `work_limit`, and
each exact allowance returned the stated consumed count. This checks the one
shared meter across nested segment/frame stages.

Scratch evidence:

- `D:/codex-build/review-probes/mesh-frames-prepare.py`.
- `D:/codex-build/review-probes/mesh-frames-review.{rs,py}`.
- `D:/codex-build/review-probes/mesh-frames-review-{input,output}.txt`.

The harness linked
`D:/codex-build/mesh-frames-review/target/debug/deps/libtools_frontend_mesh-9dbd0de4275013bf.rlib`.
No implementation, manifest, dependency, schema or commit was changed by the
reviewer. Publication and actual app consumption remain coordinator gates.

## Counted-tolerance addendum

Independently reviewed the coordinator-approved `mesh_tolerance_counted` wrapper,
its two new tests and the delegation change in the existing `mesh_tolerance`.
The old `check_mesh` admission and tolerance arithmetic are unchanged. The new
entry creates one meter, calls that admission once, and reports the resulting
value plus actual consumption. The compatibility wrapper discards only the count.
There is no second traversal and no reset inside the operation.

Additional frozen SHA-256 inputs:

- `src/validate.rs`:
  `DABAD602A2A1CFDA8D57683AB4328017F0FF5E3D1E5228EE9DF414F6723A8F2F`.
- `tests/counted.rs`:
  `A8B967F7A7EFEB25AE552F7213B6A3816BBAC3FD20912FA1126A49136D6F3A51`.

Fresh focused recheck passed all **5 counted and 28 normalization tests**, followed
by strict all-target Clippy in the same isolated review target. A final whole-mesh
gate including the addendum passed **80 tests**.

An independent external harness added **21 checks**: every budget 0–12 for a
four-vertex/two-face mesh whose admission requires exactly 12 visits; a known
13-unit box diagonal; translation invariance; zero-work empty admission; parity
of error results for invalid coordinates, vertex IDs, face IDs and indices; and
a tolerance-plus-frame composition requiring exactly 25 total units, with 24
refused. The empty input legitimately consumes zero because unchanged admission
has no entities to visit.

Evidence is
`D:/codex-build/review-probes/mesh-tolerance-counted-review.rs`, linked against the
rebuilt isolated artifact identified above. No implementation edits were made by
the reviewer. This addendum establishes shared accounting only; an app must still
debit reported counts from its own enclosing operation budget.
