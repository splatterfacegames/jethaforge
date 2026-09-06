# Independent CPU position skinning review

Date: 2026-09-07. Reviewer: independent `authoring_contract_audit` agent. Scope: the frozen generic position-skinning implementation, its complete test file, the counted affine-inverse change, `Work::remaining`, and public exports. No production or repository test source was edited during this review.

## Disposition

No blocking defect or required revision found in this bounded position-only slice. The independently rerun 28 repository skinning tests passed. Twelve additional adversarial probes, compiled directly against the frozen source modules, also passed. The exact-budget probe additionally tested every allowance from 0 through 109; each failed with `work_limit`, and allowance 110 succeeded with exactly 110 consumed units.

This disposition does not complete body-engine Task 7. Attribute conversion, quaternion/TRS decoding, import, animation, domain pose resources, wire integration, and actual viewport playback remain open as stated in `mesh-skinning.md`.

## Source and contract review

The implementation applies all weighted mesh-local morph deltas before inverse-bind and current-joint transforms. Current joint globals compose parent before child using absolute replacement pose-local matrices. Matrix multiplication uses the declared column-major, column-vector convention. Current rig and mesh frames are included as `inverse(mesh_to_world) * rig_to_world`; nonidentity mesh bind placement is retained in the inverse binds.

`rest_local` is explicitly the declared bind hierarchy. Each composed bind global and each resulting common bind map is checked for singularity, in addition to individual rest and inverse-bind matrices. Agreement is checked against a common, potentially nonidentity mesh-bind-to-rig-bind map. Its interval enclosures propagate through the hierarchy; dimensionless basis coefficients use the relative coefficient policy with floor 1, while translations use the admitted mesh extent and position tolerance. World-origin distance does not increase that translation tolerance. The uncertain cancellation probe below confirms that equal rounded products alone do not establish bind agreement.

All influence entries are validated and retained, including entries after the first four and entries with zero weight. Accepted weights are used without normalization. Zero weight skips the corresponding point arithmetic after source and rig validation. Morph arrays and finite deltas are checked even when inactive. The iterative traversal handles arbitrary joint storage and detects cycles without recursive call-stack growth. Source identities, vertex order, face IDs, and triangle corner order remain unchanged.

The existing affine inverse now returns its actual three-pivot count; its arithmetic and error paths are otherwise unchanged by the wrapper extraction. The nested call receives only the remaining skinning allowance and its successful count is charged back to the same meter. Input visits and derived stages are charged before expansion. The manual aggregate count below independently agrees with the returned count.

Current pose collapse is intentionally allowed for position evaluation. Bind and coordinate-frame collapse is rejected. No output normal, tangent, orientation, nondegeneracy, self-intersection, or physical-fit claim is inferred from success. Ordinary checked Float64 positions are not interval-certified position-error bounds. Conservative range and unresolved-bind failures remain possible for mathematically finite or consistent inputs.

## Independent numerical probes

The external harness is `D:/codex-build/mesh-skinning-review/probes.rs`. It imports the actual frozen `types.rs`, `validate.rs`, `transform.rs`, and `skin.rs` with Rust `#[path]` modules. Expected positions are literal hand-derived values, not results from a second call to the engine. Only this report was added to the repository.

For the fixtures below, `T(x,y,z)` is translation, `Sx(s)` scales only x, and `Q(a,b)` maps `(x,y,z)` to `(a-y,b+2x,z)`. All listed numbers are original fixture literals or exact powers of two.

| Probe | Exact setup and expected result | Observed |
| --- | --- | --- |
| Combined morph, nonidentity mesh bind, and noncommuting current frames | Source `(1,2,3)`; deltas `(2,0,4)` at `0.5` and `(0,4,0)` at `-0.25`; bind `T(0,2,0)`; inverse bind `Q(3,-1)`; current joint `T(0,3,0)`; rig frame `T(1,-1,0)`; mesh frame `Q(4,0)`. Morph position `(2,1,5)` becomes current mesh-local `(2.5,1,5)`. | Exact expected position |
| Aggregate budget and identity preservation | Three vertices, one face with corners `[2,0,1]`, three reverse-stored joints in one chain, IDs `a`, `bb`, `三`, two complete zero-delta morph arrays at weights `0` and `1`, and three influences per vertex at `0.25`, `0.75`, `0`. | Exact mesh retained; 110 units |
| Cancellation that cannot certify agreement | Reference bind map `T(2,0,0)`. Other root bind is `Sx(1+2^-52)` with x translation `-2^53`; inverse bind is `Sx(1-2^-52)` with x translation `2^53`. Exact other map has x basis `1-2^-104` and x translation `2`, within default coefficient tolerances. Rounded products alone also show translation `2`, but the translation enclosure spans approximately 0 to 4. | `unresolved_bind` with position tolerance `1e-10`; succeeds with tolerance `5` |
| Proven bind disagreement despite cancellation | Same construction, reference translation `0`, and other bind translation `-2^53+2`. Exact resulting translation is `4`, with enclosure approximately 2 to 6. | `inconsistent_bind` at translation tolerance `1` |
| Large common world origin | Both current frames are `T(2^53,-2^53,2^53)`, source position `(2,3,4)`, identity bind and pose. | Exact local position retained |
| Skinny nonsingular bind and current frames | Bind/current joint `Sx(2^-500)`; inverse bind `Sx(2^500)`; both current frames `Sx(2^-500)`. | Exact source `(2,3,4)` retained |
| One-joint common-map underflow | Bind and inverse bind each `Sx(1e-200)`, individually nonsingular. | `singular_transform` for the collapsed composed common map |
| Zero-weight position overflow avoidance and metadata validation | Add an identity-bound second joint with current x scale `f64::MAX`, zero influence weight, source x coordinate `2`. Then replace that unused inverse bind with `Sx(0)`. | First evaluation succeeds unchanged; invalid unused bind returns `singular_transform` |
| No weight normalization | One identity influence at weight `1-2^-52`, source x coordinate `2^50`. | Exact x result `1125899906842623.75`, preserving the supplied weight |
| Position-only current pose collapse | Current pose `Sx(0)`, source `(2,3,4)`. | Position `(0,3,4)` succeeds |
| Unrepresentable required mesh inverse | Both current frames use x scale equal to the smallest positive Float64 subnormal. | Explicit `numeric_range`; no substituted inverse |
| Inactive malformed morph source | Zero-weight target contains an infinite delta, then has the wrong vertex count. | `nonfinite_morph`, then `morph_vertex_count` |

The aggregate count was derived from the charged stages as

```text
3V + 5F + 18J - 3R + K + L + 2M + 2MV + 2E + 5
= 9 + 5 + 54 - 3 + 0 + 6 + 4 + 12 + 18 + 5
= 110
```

Here `V=3` vertices, `F=1` face, `J=3` joints, `R=1` hierarchy root, `K=0` extra stops at already-completed parents, `L=6` UTF-8 ID bytes, `M=2` morphs, and `E=9` total influences. The final constant includes current rig validation, the three inverse pivots, and current frame composition. This fixture checks source admission, topology copying, hierarchy, matrix stages, inactive morphs, zero weights, and nested inversion under one allowance.

## Reproduction and evidence

Commands executed successfully by the reviewer:

```powershell
cargo test -p tools-frontend-mesh --test skinning
rustc --edition=2024 --test D:/codex-build/mesh-skinning-review/probes.rs --crate-name mesh_skinning_review_probes -o D:/codex-build/mesh-skinning-review/probes.exe
D:/codex-build/mesh-skinning-review/probes.exe --nocapture
```

Results: repository skinning suite **28 passed, 0 failed**; external review harness **12 passed, 0 failed**. The implementation owner's separate 69-test complete mesh run and strict Clippy result are recorded in `mesh-skinning.md`; those broader checks were not redundantly rerun by this reviewer.

SHA-256 values were verified after the probes and match the frozen source checkpoint supplied for review:

| File | SHA-256 |
| --- | --- |
| `crates/tools-frontend-mesh/src/skin.rs` | `8EA4CD24735328EA3C1D11B72DC68D52E900D0A85B0A64F0D3489300CFAD5CF1` |
| `crates/tools-frontend-mesh/tests/skinning.rs` | `02A03F2E46FD60D7E9C4BF85ACD46450CE2CFF98C666F8F5829420AD0862189E` |
| `crates/tools-frontend-mesh/src/transform.rs` | `3F0725E65FDCB0D420EDA077774C54ED1D4925F9802851F2BCDB6224DFACF88F` |
| `crates/tools-frontend-mesh/src/types.rs` | `81C9A9EA6F0EC36394A3A305F10C2C561B6558666ADD9DAEB8A7B35CFBDE57D2` |
| `crates/tools-frontend-mesh/src/lib.rs` | `6CDB706D4E17C439D67FDA30039DC4C0AEE59A70641B1ECE3647485A2C4BFBE7` |
| External `probes.rs` | `6581ADF3DACF7C952923823A99675543E0F1674B3F734B77C538F9250C97CFE9` |
