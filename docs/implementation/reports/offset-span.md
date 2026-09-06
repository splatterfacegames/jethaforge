# Original nested-source offset transport

This packet extends the Task 5 numerical boundary. It does not complete offset topology/lobe resolution or authored-profile composition. The wrapper is available as both `curve_ops::offset_span` and the root-level `offset_span` module.

Coordinator integration: both independent offset reviews are clear. A clean export of candidate tree `5c60c5aff1fe1f3dea008332abff5740db5d1442` passes `cargo test --workspace --locked`: **312 tests**. The export excludes the unrelated in-progress codec-v2 archive. Complete output is retained at `D:/codex-build/shared-offset-checkpoint-20260907/cargo-verification.log`.

## Contract and retained evidence

`offset_composed_curve_chain(&[OffsetSpanInput], OffsetOptions) -> Result<ComposedOffsetResult, GeometryError>` takes one original `ComposedCurveSpan` per directed boundary segment, an exact supplied `OffsetProfile`, and nonnegative `origin_error_m`. The latter bounds **one unknown constant additive physical-coordinate shift per span**. It does not bound independently moved knots, arbitrary pointwise coordinate perturbations, or the rounding used by an earlier application to resolve an authored profile.

All supplied knots remain unchanged. The first/last affine pieces extend beyond the endpoint knots, matching the existing kernel's endpoint semantics. The kernel still requires the final knot to agree with the materialized length within its declared endpoint tolerance; this wrapper never silently changes a knot or its width to satisfy that check.

The result retains `inputs`, `restrictions`, the candidate `offset`, per-span `transports`, bounded `correspondences`, and `original_topology`. Each restriction retains the original curve/base/fractions and the original length enclosure. Each correspondence retains the kernel `local_interval` and `source_span`; compose that local interval with the exact retained nested source map. Its `native_interval` is only a rounded display/compatibility projection, enclosed by `native_parameter_error`. No rounded native endpoint replaces the original source identity or interval arithmetic.

`offset.positional_error_m` and `offset.length_error_m` include the original-source transport and authored-join transport in addition to the existing native kernel's numerical errors. Findings remain the native candidate's findings. For any nonzero materialization/profile transport, `original_topology` is `Unresolved`; a small Hausdorff/length error does not establish original boundary incidence, topology, lobe survival, or a resolved offset region. Exact identity inputs with zero origin uncertainty preserve the existing `OffsetResult` unchanged and use `SameAsMaterialized`; that enum does not override any native collapse/intersection/unresolved findings.

## Whole-span proof

Restriction provides uniform local-parameter bounds `E0`, `E1`, `E2` for position, first derivative, and second derivative. Cubic regularity is established by recursively subdividing derivative Bernstein controls and bounding each derivative control hull away from zero. Line and arc speed bounds are analytic. This stage has a shared 131,072-node work cap and the supplied depth limit. Failure to prove a positive original speed refuses.

Let materialized speed lower bound be `mD`, materialized acceleration upper bound `A`, and `m = mD - E1 > 0`. With outward interval arithmetic:

```text
normal error N <= min(2, 2*E1/m)
normal derivative error N1 <= E2/m + 2*A*N/m + A*E1/(m*mD)
prefix-coordinate discrepancy dS <= E1 + origin_error + original_length_error
width error W <= maximum_abs_slope * dS
```

The physical-prefix bound follows by integrating `||C'|| - ||D'|| <= E1` on a unit local interval. The length-estimate error in `dS` is an extra conservative enclosure used consistently by endpoint/profile calculations.

For maximum absolute width `R` (including affine extensions), maximum slope `K`, total absolute slope variation `J`, and materialized length upper bound `LD`, whole-span bounds are:

```text
position <= E0 + R*N + W
length <= E1*(1+K) + 2*dS*J + K*LD*N + R*N1 + W*A/m
```

The slope-switch term is integrated in physical coordinates: a knot can change active sides only in a neighborhood of width `2*dS`, and each derivative jump contributes its magnitude times that width. It is not inferred from endpoint agreement or finite sampling. Endpoint predicates separately require a common first/last affine slope for both the materialized and shifted original coordinates; uncertainty crossing an interior endpoint knot refuses.

All positivity, norm, finite-output, sum, product, intersection, and interval-normalization bounds use the established outward interval helpers. Stored normalized vector midpoints are not assumed to be exactly unit vectors. Arc transcendental computations retain the crate's existing explicit floating-point/platform transcendental allowance; this API does not claim correctly rounded platform trigonometry.

## Join proof and branch decisions

Bevels use endpoint-box diameters, which bound corresponding line positions by convexity and lengths by the sum of endpoint errors. Exact zero profiles remain structurally zero under a constant origin shift. Adjacent restrictions of the same original curve/base with a common fraction endpoint, matching direction, and identical constant width have exact source offset continuity.

Miters use interval endpoint positions and interval unit directions to enclose the determinant, ray parameters, intersection, and vertex reach. A determinant interval containing zero refuses. A strictly accepted miter requires certified ray signs and reach below the limit. A uniformly rejected miter can retain the bevel. Near a zero ray parameter, when reach is still strictly inside the limit, the wrapper covers both possible shapes: if `d = min(sup|P-A|, sup|P-B|)`, replacing `A-P-B` with `A-B` changes Hausdorff distance by at most `d` and length by at most `2*d`. Limit-threshold uncertainty remains an explicit refusal. For an omitted well-conditioned miter join, the entire possible intersection extent is charged; a tiny endpoint gap alone never certifies a short miter.

Round joins require stable signed normal sides and a shortest-sweep interval separated from the semicircle branch. Exact-zero widths borrow the other endpoint's side, as in the native kernel. A canonical outer-radius arc plus two possibly zero radial connectors covers both radius orderings and equal/unequal-radius decisions. Position and length transport include center, radius, angle, and connector errors. An omitted round join charges the whole possible arc/bridge, rather than assuming that omission persists. If both incident sources are lines and concave clipping could appear, this omitted-round path refuses.

The native kernel integrates endpoint profile coordinates at a different budget from restriction. Its rounded endpoint width can therefore choose a different concavity or side near cancellation. Four existing functions received only `pub(crate)` visibility—`offset::arithmetic`, `derivatives`, `endpoint_profile`, `endpoint_tangent`—with no body changes in this packet. The wrapper reuses their actual decisions, expands endpoint/direction/width boxes to include the native values, and checks native concavity against the certified exact-profile turn sign. It never treats a tighter original-source enclosure as evidence of which native branch was taken.

Curved concave native candidates retain their explicit unresolved bridge and finding. Nonzero-transport concave line clipping and collapsed-group reconnection refuse until separate interval conditioning/provenance proofs exist. Exact identity inputs retain those original native results unchanged. These are scoped limitations, not resolved region claims.

## Validation and native prerequisite repair

Genuine regressions observed before their fixes include the absent wrapper API; constant-zero/mixed-zero join rejection; zero-ray miter rejection; and the previously recorded original-fraction double-materialization length omission. The wrapper's tests retain independent rectangle perimeter, circle radius/perimeter, exact original binary-fraction length, reversed direction, origin-shift/slope-variation, unstable-miter/round, omitted-concave, collapse, and nonfinite/precision fixtures.

The wrapper suite has 14 tests. Two ordinary curved fixtures initially failed in the existing native kernel and drove a separately assigned precision repair:

- `ordinary_partial_cubic_variable_profile_fits_the_app_budget`: original cubic `(0,0),(.1,-.05),(.3,-.05),(.4,0)`, base `[.1,.9]`, fractions `[.2,.8]`, affine widths `.01 → .02 → .01`, Bevel, app budgets `1e-8`, native half budgets `5e-9`. Existing failure: `offset arc-map subdivision`.
- `partial_arc_variable_width_encloses_an_independent_spiral_length`: original full circle restricted to a radius `.2` upper semicircle, width `.01 → .02`, diameter width `.01`, Round, the same budgets. Existing failure: `offset derivative/subdivision certificate`. The independent oracle integrates `sqrt(R(theta)^2+b^2)` with `R=.21+b*theta`, `b=.01/PI`, then adds the diameter, radial connector, and quarter-round joins.

Both former failures now pass at the unchanged requested application budget against native `offset.rs` SHA256 `3515E7683B3D87E41290F269862835A8B05523B02B5258FDC82ACE42CFC9AC51`. Fresh owned validation passed all 14 wrapper, 9 restriction, and 20 native-offset tests, plus strict scoped Clippy:

```text
cargo test -p tools-frontend-geometry --test offset_span --test restriction --test offset
cargo clippy -p tools-frontend-geometry --lib --test offset_span --test restriction -- -D warnings
```

Restriction itself is independently reviewed and green; see `curve-restriction.md` and `curve-restriction-review.md`. Preliminary independent wrapper review found no soundness blocker and passed 192 shifted-profile perimeter cases plus 62,208 bidirectional geometric checks; its final gate waits for independent native-repair clearance. Exact global authored-profile knot transport and full original offset-region resolution remain follow-ons even after those gates pass.

An ignored external audit, `.tools/offset-span-origin-audit.rs`, additionally evaluates independent closed-form dyadic polygon perimeters for asymmetric width slopes `+1/16` and `-3/32`. Three origin-uncertainty scales (`2^-38`, `2^-32`, `2^-30`) and seven signed shifts per scale produced 21 actual shifted-profile perimeters, all enclosed by the wrapper's length certificate. This probe used a freshly built shared crate copied to a private rlib before linking, avoiding shared-target artifact replacement. It is evidence for the authored constant-shift contract, not for independently rounded knot transport.

The ignored `.tools/offset_cubic_oracle/` packet preserves exact original input bits, resolved knots, prepared line endpoints, and a high-precision independent physical-arclength integration script. The original-source Bevel perimeter is approximately `1.539696818007456801677261101275239615` m. At 90-digit working precision, 40- versus 64-node Gauss quadrature differs by approximately `2.97e-73` m; this is numerical convergence evidence, not an interval integration proof. `.tools/offset-cubic-output-audit.rs` uses an explicit `1e-12` m oracle allowance. The current output length is `1.53969681794628954` m, differing from the oracle by approximately `6.12e-11` m, within the returned `4.77633350505904e-9` m length bound.

Wrapper freeze: `src/curve_ops/offset_span.rs` SHA256 `123C0271E420A92946E5B257C5E54E9AED7B78FEEB3019DFDF05F60CF03BB452`; `tests/offset_span.rs` SHA256 `D99B098EF233BFFEC838D4D3D68BB6AA470D528719D5DFC4AF8AB744833DCA2B`. No wrapper source changes were needed for the native precision repair.
