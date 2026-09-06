# Independent exact-line width-step offset review

**Accepted at the frozen hashes below. No blocking finding remains in this bounded line-width-step repair.** This review covers the new structural case and its native-branch/transport integration. It does not clear new native-kernel changes, the separate aggregate-budget refusals, original-offset topology, or the Atelier installed-consumer gate.

## Frozen source and scope

| File | SHA-256 |
| --- | --- |
| `crates/tools-frontend-geometry/src/curve_ops/offset_span.rs` | `29E9ABB33403B796366D4E357A991AC44F0F495D627B638817B331E4C5A5E1A1` |
| `crates/tools-frontend-geometry/tests/offset_span.rs` | `3C60C8D93ABFA5F469CA5A9B62637A82E0A15FD580F968BC6BDE0A05C4109EAC` |
| Native `src/offset.rs` | `3515E7683B3D87E41290F269862835A8B05523B02B5258FDC82ACE42CFC9AC51` |
| Restriction `src/curve_ops/restriction.rs` | `5C92B3F2043F03E0B57F43B52FD75AE1E0D2CC020D9204FB15EF312F452F2687` |

Hashes were confirmed before and after independent execution. Native and restriction hashes match the prior accepted wrapper review. Relevant previous whole-span, endpoint-box, join, and topology arguments were read in `offset-span-review.md`; the native proof closure is recorded separately in `offset-precision-review.md`. No implementation source, manifests, APIs, or native kernel changed during this review.

## Structural proof

`shared_source_junction` requires equal original curves and directed bases, exact equality of the authored shared fraction endpoint, nonzero fraction intervals, and equal fraction traversal signs. `structural_line_step` additionally requires an original `Curve::Line` and every profile knot on each participant to carry its own constant width. Equality is applied to declared source records, not rounded evaluated points or approximate tangent directions.

These premises establish an exact common original source point and a common constant oriented unit normal. At that point, offset endpoints differ by `(wa - wb) N`; the prescribed straight connector has length `abs(wa - wb)`. Original-base reversal and fraction reversal are already carried by each restriction and do not invalidate the common-orientation proof. Constant origin shifts of a constant profile cannot alter these widths. Finite/range/profile validation runs before this predicate. A changed original curve, changed base, opposite traversal or nonconstant profile is not admitted by the new exception.

## Actual native branch and error transport

The existing clipping check runs before the new case. Any nonzero native source-interval clipping still refuses, and missing/collapsed groups are checked before join transport. Thus the exception does not legitimize concave trimming or reconnection.

For a non-omitted Miter, the code requires either the native `MiterLimit` finding for that source or the actual native concavity expression replayed using native endpoint-profile values and derivatives. Those values were computed with the same reserved native integration options. It then requires exactly one Join mapping, a Line, and endpoints equal to the unchanged adjacent actual native offset endpoints. The latter equality verifies candidate shape; it is not mistaken for original-source continuity. A nonconcave accepted miter with no fallback finding returns `offset span line-step native bridge unresolved` even if its output happens to contain one line. Bevel likewise must match the actual single bridge. This guard was inspected directly; no dynamic claim is made that the separate unexpected-miter rejection branch was forced successfully by the probe search.

For verified bridges, the existing endpoint boxes contain the exact original and actual native endpoints. Twice the largest endpoint radius bounds their maximum displacement, and twice the sum bounds connector-length change. If the native kernel omitted the join, the full outward-rounded `abs(wa - wb)` is additionally charged to both position and length. This prevents a small or rounded-away native gap from silently deleting part of the exact original offset.

For Round, same-sign widths or one exact zero have the same signed radial direction on the exact original line. The existing round transport bound is therefore applicable. Opposite nonzero signs still reject the ambiguous half-turn. A reversed diagonal native candidate can contain a minute arc caused by native angle rounding; the independent oracle allowed its full arc-length excursion and verified that it fits the returned position certificate, rather than assuming every Round output is literally one line.

All resulting errors still pass outward accumulation, finite checks and the aggregate position/length budget. Nonzero original transport still produces `OriginalOffsetTopology::Unresolved`; the repair grants no original topology or sewn-fit qualification.

## Independent geometric probes

External source: `D:/codex-build/offset-line-step-review/probes/lib.rs`; standalone scratch manifest in the same directory. It depends directly on the frozen shared geometry source and does not edit a repository manifest.

The primary oracle constructs the six source offset segments independently for a rectangle and a Pythagorean diagonal square. The literal rectangle retains the actual exported profile endpoints `.10000000000000005`, `.2000000000000001`, `.10000000000000005`, `.6000000000000001`, `.40000000000000013`, `.6000000000000001` from the Atelier partial-hem input. Its intended cut/fold widths are `.04`, `.03`, and `.01`.

**192 cases** cover two geometries, four curve/base/fraction direction encodings, widths `0`, `.04`, `.03`, `.01`, `-.01`, and `2^-46`, and Bevel, Round, Miter limit 1, and Miter limit 4. The oracle perimeter is `2*(length(first edge)+length(side))+2*abs(width)`. Offset source mapping intervals remain complete; actual Line endpoints are compared to the independent original-source construction. For a Round arc, start-to-ideal-segment distance plus its whole arc length bounds every arc point. A separate `2e-14` Float64 oracle allowance covers independent arithmetic; it is not added to the production certificate. All returned perimeters and checked native curve extents were enclosed. Every case retained its exact inputs and unresolved original topology.

Additional probes verify:

- Each non-omitted Miter bridge in the family has the corresponding native fallback finding or the replayed concave branch; its geometry connects the expected adjacent offset endpoints.
- Omitted `2^-46` steps retain at least the whole step in the positional bound and both missing steps in the total-length bound.
- Opposite signed `.01` / `-.01` widths under Bevel and Miter produce full `.02` connectors and enclose the independent `2.06` metre perimeter.
- A near-collinear but different original line and a distinct-base representation do not enter the new exact structural exception; the tested cases refuse numerically.
- A nonconstant interior profile and opposite-sign Round half-turn remain explicit numerical refusals.

An exploratory attempt to force a nonconcave native accepted miter at large translations was rejected by native source-loop validation before that wrapper branch. It was not counted as passing branch coverage or reported as an implementation defect. The guard against that shape is established by the explicit boolean/geometry checks above.

## Fresh focused gates

```text
cargo test -p tools-frontend-geometry --test offset_span --locked --target-dir D:/codex-build/offset-line-step-review/target
cargo clippy -p tools-frontend-geometry --lib --test offset_span --no-deps --locked --target-dir D:/codex-build/offset-line-step-review/target -- -D warnings
cargo test --manifest-path D:/codex-build/offset-line-step-review/probes/Cargo.toml --target-dir D:/codex-build/offset-line-step-review/probes/target
```

All commands exited zero: **18 owned wrapper tests**, **4 independent tests** containing the 192-case geometric matrix and additional positive/negative probes, and strict scoped Clippy. No whole-workspace test/build was run against unrelated Store/worker work in progress.

The two previously documented native aggregate-budget refusals remain outside this repair: approximately `1.3821e-8` against `1e-8`, and `8.6676e-9` against the wrapper's reserved `5e-9`. This review does not claim either is fixed. Published pinning and the actual Atelier partial-hem cut/fold recheck remain coordinator-owned follow-up gates.
