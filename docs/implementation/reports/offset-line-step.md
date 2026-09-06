# Exact original-line width steps

Bounded follow-up to the published original-span offset wrapper. No public API, schema, native-kernel, manifest, or application implementation changes are part of this packet.

## Actual consumer regression

Atelier's `partial_hem_is_inspectable_but_never_whole_piece_valid` selects fractions `[.25,.75]` of the first edge of a `.4` by `.6` metre rectangle. A `.01` allowance plus a double turn of `.01` and `.02` produces a selected cut width `.04`; the two fold candidates use `.03` and `.01`. The other prepared spans have zero width. All six inputs retain the original curves and exact base/fraction maps.

The first original line `(0,0) → (.4,0)` becomes fractions `[0,.25]`, `[.25,.75]`, `[.75,1]` of base `[0,1]`. The exported profile-end coordinates are `.10000000000000005`, `.2000000000000001`, `.10000000000000005`, `.6000000000000001`, `.40000000000000013`, `.6000000000000001`. Tests retain those actual values. Options remain Miter limit `4`, position/length `1e-5`, depth `24`.

Before this repair, the generic interval turn enclosure straddled zero and refused with `offset span miter concavity unresolved`. Reversed diagonal originals reproduced the same refusal. An omitted tiny width step separately reproduced `offset span join determinant`. All were observed red before implementation.

## Exact structural proof and native verification

The new case requires the same original **Line**, identical directed base, an exactly shared fraction endpoint, the same nonzero fraction traversal direction, and a constant profile on each span. The two constants may differ. No sampled, approximately collinear, rounded-endpoint, variable-slope, or opposite-traversal substitute satisfies this predicate.

The original spans then have an exactly common source point, tangent direction, and unit normal. For constant widths `wa` and `wb`, their offset tangents are parallel. Their connector endpoints differ by `(wa-wb)*normal`, so the exact connector length is `|wa-wb|`. A miter between the separated parallel offset rays has no finite intersection and uses the straight bevel fallback. Equal widths give a degenerate connector.

The existing clipping rejection still runs first. A non-omitted Miter connector is accepted only when the native result has either the corresponding `MiterLimit` finding or the replayed native concave-line fallback branch, **and** the actual join is exactly one line between the unchanged adjacent native offset endpoints. An unexpected accepted nonconcave miter remains an explicit refusal. The concave fallback qualification matters for reversed diagonal sources: native rounding can make a mathematically zero original turn slightly negative, producing the same unclipped bridge without a `MiterLimit` finding. The test asserts that actual branch and line geometry.

Verified bevels use the existing endpoint-box diameter bounds for position and length. If native arithmetic omitted the connector, the full outward-rounded `|wa-wb|` is additionally charged to both position and length; the candidate never gets a certificate merely because its stored endpoints look close.

For Round, matching signs or an exact zero give identical signed rays, so the ideal join is radial. The existing interval round-join transport remains applicable after the exact original nonconcavity proof. Opposite nonzero width signs retain the half-turn ambiguity refusal.

Nonzero original transport still yields `OriginalOffsetTopology::Unresolved`. Native findings, exact source maps, resolved profiles, and all existing per-span/aggregate bounds remain intact. This repair does not resolve offset topology or expand the authored-profile uncertainty contract.

## Focused validation

All 18 wrapper tests pass, including the actual cut/fold width family under Miter, Bevel, and Round; native bridge/finding assertions; independent rectangular and diagonal polyline perimeter oracles; reversed originals; omitted tiny connectors; variable-profile and half-turn refusals; and all prior curved/profile/normal fixtures. Strict scoped Clippy passes.

```text
cargo test -p tools-frontend-geometry --test offset_span
cargo clippy -p tools-frontend-geometry --lib --test offset_span -- -D warnings
```

Actual consumer export/reproduction is retained outside the repositories at `D:/codex-build/allowance-adapter-checkpoint/partial-hem-inputs.log` and its `src/lib.rs::export_partial_hem_prepared_inputs`. It uses the application's published Git dependency, with no override. The shared regression copies its precise input values. Application installation/recheck follows reviewed publication; no app pin was changed by this packet.

## Separate native aggregate refusals

Two additional adapter examples fail honestly inside the native kernel before an original-source candidate is returned:

- Full identity cubic `(0,0),(.1,-.05),(.3,-.05),(.4,0)`, width knots `(0,.01),(.2,.015),(.3,.012)`, default Miter: the native aggregate bound is `1.3821051801978203e-8` against the `1e-8` application/native budget.
- Original cubic base `[.1,.9]`, Bevel, width knots `(0,.01),(.1,.02),(.2,.01)`: the native aggregate bound is `8.667613041056623e-9` against the wrapper's reserved native budget `5e-9` within the `1e-8` application budget.

These are native aggregate allocation/certification refusals, not missing original-source/normal transport or this structural line-step case. They are reproduced by `D:/codex-build/allowance-adapter-checkpoint/src/lib.rs::reproduce_two_native_aggregate_limits`, with output in `native-aggregate-cases.log`. No budget or numerical bound was relaxed to make them succeed.
