# Native offset precision repair

Implemented 2026-09-07. Native kernel ownership is limited to `crates/tools-frontend-geometry/src/offset.rs` and `tests/offset.rs`. The existing four `pub(crate)` endpoint/normal helper visibility changes from the composed-offset owner remain intact. No Atelier source, manifest, wire format, public offset options, or publication was changed by this packet. Independent native numerical review is pending.

## Reproduced failures

The existing variable-cubic fixture uses bottom controls `(0,0),(.1,-.05),(.3,-.05),(.4,0)`, three rectangle sides, and width `.01 -> .02 -> .01` with an interior knot at 40% of the bottom's physical length. At actual position/length budgets `1e-8`, depth 24, Bevel, it failed `offset arc-map subdivision`, requested `2.103927666646224e-11`, achievable infinity. Its independent polynomial/Simpson position and length oracle remains in the strengthened test.

A semicircle of radius `.2`, width `.01 -> .02`, closed by a diameter of width `.01`, failed `offset derivative/subdivision certificate` at position/length `5e-9`, depth 24, Round. This is the native half-budget used by the composed-offset wrapper at the application's `1e-8` profile. The new test compares against the Archimedean spiral's analytical length, the diameter, and explicit radial/round joins.

Both tests failed against the original kernel before the implementation changed; the other 16 native tests passed. No test tolerance or subdivision depth was increased.

## Arithmetic and budget changes

The old arc map repeatedly trimmed world-space cubic controls, subtracted close endpoints, and charged an absolute original-coordinate rounding guard to every cell. Its acceptance budget shrank with cell width. Cubic derivative bounds similarly subtracted trimmed controls and charged the same absolute guard to first, second, and third derivatives. Refinement eventually made the guard dominate rather than reducing uncertainty.

`CubicJet` forms the original quadratic hodograph and its derivatives before restriction. Bernstein blossoms restrict the first derivative; the original linear second derivative is evaluated at the two endpoints; the original constant third derivative is retained. Their chain-rule factors are computed as `h`, `h²`, and `h³`. Corresponding guards use `2048 * EPSILON * original_control_scale` times those factors, with the existing upward inflation/underflow allowance. These are guards on local derivative calculations, not a smaller allowance for evaluating world-space offset points. The latter retains the existing absolute guard.

An arc-map cell integrates its local quadratic hodograph to evaluate a relative displacement. Its projection axis is deliberately contractive: divide the displacement by its norm plus four local guards. The exact projected derivative is therefore no greater than speed. A derivative-control length upper bound minus the projected chord, with local arithmetic allowances, bounds every physical prefix deficit. The map also charges prefix-sum rounding explicitly; actual accumulated error and actual normal-turn bounds remain part of the final certificate.

The old approximation charged two absolute endpoint errors to each emitted edge. The new implementation retains these endpoint errors for position and joining but uses a global length perturbation bound for each independently generated continuous polyline range. If all vertex perturbations are bounded by `E`, the first variation of the edge-length sum telescopes to:

```text
2 E + E * sum(norm(adjacent unit-tangent differences))
```

For each edge, the norm Hessian adds at most `2 E² / (edge_length_lower - 2 E)`. Tangent normalization/difference rounding is separately bounded. A short edge that cannot support that denominator is charged directly and separates runs; mismatched shared endpoints refuse rather than assuming correlation. Ranges from different arc-map cells or different affine width laws are charged separately. This does not assume their rounding errors cancel. The geometric curve-to-exact-chord deficit continues to use the second-derivative certificate and positive speed projection; the removed repeated endpoint charge is replaced by the complete polyline perturbation charge.

Coordinate-map precision is now allocated to its actual width effect using the maximum physical width slope, a conservative `4π` cubic tangent-turn bound, and the number of variable cubics that need maps. Twenty percent of the relevant position/length budget is reserved by that allocation. Straight edges no longer force additional arc-map cells. This allocation is advisory: actual map error/turn, generated range bounds, joins, and the unchanged final aggregate position/length gate determine success. Large coordinates, uncertain directions, nonfinite arithmetic, and exhausted precision still refuse.

## Work and scope

The fixed `131072` work limit now counts arc-map recursive visits and approximation recursive visits together across all input curves. The depth limit remains per recursive path. A new nonuniform straight-cubic fixture at `2e-11` reaches and reports exactly `131073` visits against the `131072` cap. Existing profile/input limits are unchanged. Existing length integration, inversion, and topology/tessellation routines keep their separate bounded-work rules; this counter is not a universal arithmetic-operation quota or a new public configuration field.

The implementation still returns raw candidate geometry and topology findings. It does not resolve arbitrary offset topology, prove authored-profile transport, or certify the composed-offset wrapper by itself. No source-map projection or application assessment was changed here.

## Verification and freeze

Fresh commands exited zero:

```text
cargo test -p tools-frontend-geometry --test offset --test offset_span --test restriction --locked
cargo clippy -p tools-frontend-geometry --lib --test offset --no-deps -- -D warnings
rustfmt --edition 2024 --check crates/tools-frontend-geometry/src/offset.rs crates/tools-frontend-geometry/tests/offset.rs
```

Counts: 20 native offset tests, 14 composed-offset tests, 9 restriction tests. Both original precision failures pass at their original requested budgets. Additional native checks cover the exact piecewise-linear perimeter from a nonuniform straight cubic, bounded work refusal, prior analytic radius/joins, reversed uses, concavity/collapse findings, and existing position/length oracles.

Frozen SHA-256:

| File | SHA-256 |
| --- | --- |
| `src/offset.rs` | `3515e7683b3d87e41290f269862835a8b05523b02b5258fdc82ace42cfc9ac51` |
| `tests/offset.rs` | `58f516a177e0be37642bc884d113146a59e461e73f31a176b8d6635186d360b1` |

The independent native reviewer is `shared_curve_ops`; the composed-offset wrapper has a separate reviewer and clearance. This packet is not yet a published dependency and is not an Atelier allowance completion claim.
