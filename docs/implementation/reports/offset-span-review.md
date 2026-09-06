# Independent original-source offset wrapper review

Coordinator integration note: the separate native mathematical review subsequently cleared the exact native hashes below; see [offset-precision-review.md](offset-precision-review.md). The historical scope distinction in this report remains applicable.

Scope: `curve_ops/offset_span.rs`, its restriction dependency and transport/join proof, the frozen wrapper tests, and the actual native-kernel decisions the wrapper reuses. The reviewer did not author this wrapper or restriction. No implementation source was edited during review. The separately evolving native precision repair requires its own proof review; this report does not substitute for that review.

## Disposition

**The wrapper review is accepted against the frozen native checkpoint recorded below; no blocking wrapper finding remains.** Both required curved precision fixtures now pass at their original budgets in the independent final gate. The native precision repair still requires its separate independent mathematical review before the combined offset packet is cleared for publication. This report clears the wrapper's transport/integration boundary, not the unreviewed internals of that separate repair.

The first independent wrapper gate observed 13 passing tests and one required failure. The spiral fixture already passed the in-progress native repair, while `ordinary_partial_cubic_variable_profile_fits_the_app_budget` failed with `NumericalLimit { operation: "offset aggregate error budget", requested: 5e-9, achievable: 3.475166287819343e-8 }`. That prerequisite was kept open until the frozen-source recheck below passed; it was not dismissed as an optional strict-budget test or cleared solely from an owner's report.

## Source identity

The assigned wrapper hashes were confirmed before review:

| File | SHA-256 |
| --- | --- |
| `src/curve_ops/offset_span.rs` | `123c0271e420a92946e5b257c5e54e9aed7b78feeb3019dfdf05f60cf03bb452` |
| `tests/offset_span.rs` | `d99b098ef233bffec838d4d3d68bb6aa470d528719d5dfc4af8ab744833dca2b` |

The native kernel was initially changing under its separately assigned repair. Review builds used a dedicated `D:/codex-build/offset-span-review/target`, avoiding artifacts from simultaneous coordinator clean-export builds. The final gate and freshly linked external probes used these hashes, reconfirmed after execution:

| Dependency file | SHA-256 |
| --- | --- |
| `src/offset.rs` | `3515e7683b3d87e41290f269862835a8b05523b02b5258fdc82ace42cfc9ac51` |
| `tests/offset.rs` | `58f516a177e0be37642bc884d113146a59e461e73f31a176b8d6635186d360b1` |
| `src/curve_ops/restriction.rs` | `5c92b3f2043f03e0b57f43b52fd75ae1e0d2cc020d9204fb15ef312f452f2687` |
| `tests/restriction.rs` | `2df00acedfdbd1ece3ae2026b05751167b4fe57aeb132c50278dc5de747eac87` |

## Whole-span proof inspection

The wrapper retains the original curve, base and fraction intervals, the materialized restriction, and separate uniform position/first-/second-derivative bounds. It does not use rounded preview native intervals as source authority. The correspondence map is affine in retained local parameter; enclosing its two exact nested endpoints bounds the whole preview-map discrepancy. Its clamped preview endpoints retain their actual discrepancy in `native_parameter_error`.

The derivative Bernstein hull is bounded away from zero before normal transport. Recursive subdivision has the supplied depth limit and one shared 131,072-node regularity allowance across the wrapper's spans. Analytic line/arc paths have fixed work. Restriction length integration and the native offset kernel retain their own documented caps: the regularity number is not a claimed global count of every operation in the wrapper. Input count is capped at 4,096, each profile at 4,096 knots, and total knots at 131,072; arithmetic overflow and exhausted refinements refuse. There is no unbounded input-driven recursion.

Writing source/materialized curves as `C,D`, the speed lower bound `mD-E1` correctly transfers restriction derivative uncertainty to original regularity. The normal difference follows normalized-vector perturbation. For normal derivatives, subtracting `(I-TT^T)C''/|C'|` and its materialized counterpart gives the reported acceleration error, projector error, and reciprocal-speed error terms. No samples supply these certificates.

The physical prefix discrepancy is bounded by integrating `abs(|C'|-|D'|) <= E1` over local parameter `[0,1]`. One constant coordinate shift per span is the explicit uncertainty model. Piecewise-affine width transport uses maximum slope; slope changes are integrated over the physical neighborhoods in which the two coordinates can straddle a knot, charging total absolute slope variation. This supports a constant origin shift, not independently perturbed authored knots. Endpoint predicates separately establish that the materialized/original endpoint coordinates use the same first or last affine slope. Extension outside endpoint knots is included in maximum-width bounds.

The resulting offset derivative estimate contains the direct derivative error, width-gradient term, slope-switch contribution, normal-derivative transport, and width perturbation times curvature. The extra `K*LD*N` term is conservative. Outward sums/products/divisions and finite checks are retained through aggregate position and length errors.

## Join and topology inspection

Endpoint boxes include both exact-profile transport and the native endpoint/profile/tangent values computed with the native kernel's actual integration budget. This prevents a tighter independent endpoint calculation from being mistaken for the branch the native kernel took.

Bevel transport uses endpoint-box diameters and triangle inequalities. Curved concave native bridges retain their unresolved findings. Nonzero-transport line clipping and collapsed-group reconnection refuse; they are not granted a small-error topology certificate.

Miter intersection boxes enclose determinant, signed ray parameters, intersection position, and reach against the width-dependent limit. A determinant containing zero refuses. Strictly accepted/rejected decisions are checked against the actual native fallback finding. The zero-ray transition covers both bevel and miter shapes using distance to the nearer endpoint and twice that distance for length. An omitted miter charges its whole possible intersection extent, so a small endpoint gap does not imply a short extension. Miter-limit uncertainty remains a refusal.

Round transport retains signed width-side checks and refuses uncertainty across the shortest-sweep semicircle branch. Its canonical outer-radius arc plus radial connectors bounds both radius orderings and the native equal/unequal-radius branches. Normal midpoint normalization uncertainty is retained. Omitted round joins charge the entire possible emerging bridge/arc, and possible concave line clipping is explicitly refused.

Structural continuity is only used for adjacent fractions of the same original curve/base with the same traversal direction and the same constant width. This establishes the original offset endpoint continuity algebraically. All nonzero transport keeps `OriginalOffsetTopology::Unresolved`. Exact identity inputs preserve the native result and findings; `SameAsMaterialized` is not a claim that the native candidate is a valid region.

## Independent probes

External harness: `D:/codex-build/offset-span-review/probe.rs`. It uses an independent analytic polygon offset construction, not the wrapper's transport or join helpers.

The source is a unit square declared through partial dyadic affine restrictions. Each side has a different positive piecewise-affine width profile with two internal slope changes. For each of three origin-error scales, all 16 independent signed endpoint shifts across four spans are evaluated under Bevel, Round, accepted Miter, and fallback Miter: **192 perimeter cases**. The oracle constructs exact affine pieces split at shifted profile knots, then explicitly computes bevel lengths, ray intersections or outer-radius arcs/radial connectors. Input floats are exact dyadic values; Euclidean lengths and arc values are evaluated independently with a `1e-13` allowance for the oracle's Float64 arithmetic.

Every actual shifted-profile perimeter was enclosed by the wrapper's returned length error. The harness additionally made **62,208 bidirectional analytic-distance probes** between the independent line/arc candidates and the returned curves; every tested distance fit the positional bound. These samples are adversarial checks, not the proof of the whole-span certificate. The proof review above remains necessary.

The harness was compiled against the freshly built review-target rlib and executed successfully. The permanent tests additionally retain literal rectangle/circle perimeter oracles, original tiny-fraction length evidence, reversed maps, exact identity preservation, zero/mixed-zero widths, unstable miter/round refusals, omitted concave clipping, and nonfinite/precision cases.

The final external harness also reconstructs the required original partial-cubic case and compares its returned curve length against the separately supplied 90-digit original-source oracle in `.tools/offset_cubic_oracle/oracle.py`. The review checked that oracle's exact binary input/profile decoding, retained nested map, physical-arclength width law, split at the resolved profile knot, signed curvature offset-speed formula, actual prepared straight-side inputs, and explicit Bevel joins. The oracle's converged quadrature is numerical evidence rather than an interval proof; the comparison retains a separate `1e-12` allowance.

```text
returned output length: 1.53969681794628954
original-source oracle: 1.53969681800745684
absolute difference:    6.11672935e-11
returned length bound:  4.77633351e-9
returned position bound:1.36109057e-9
```

Thus the now-successful curved fixture also encloses an actual independent original-source length, rather than merely returning a small claimed error. The 192 shifted-profile perimeter cases and 62,208 distance probes were rerun against the same final native checkpoint and remained green.

## Final gate

Fresh independent commands exited zero:

```text
cargo test -p tools-frontend-geometry --test offset_span --test restriction --test offset --locked --target-dir D:/codex-build/offset-span-review/target --quiet
cargo clippy -p tools-frontend-geometry --lib --test offset_span --test restriction --test offset --no-deps --locked --target-dir D:/codex-build/offset-span-review/target -- -D warnings
```

All **43 tests passed**: 14 wrapper, 9 restriction, and 20 native offset tests. Both required variable-cubic and spiral-arc precision fixtures pass at their original budgets. Strict scoped Clippy passed. Assigned wrapper source/test hashes were unchanged throughout review; no implementation edit was needed. Further changes to the native repair require the relevant integration gate to be repeated before publication.
