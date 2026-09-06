# Independent native offset precision review

Reviewed 2026-09-07. **Accepted in the bounded native-kernel scope; no blocking
defect was identified.** The review covers the precision repair in
`crates/tools-frontend-geometry/src/offset.rs`, its complete surrounding native
algorithm, and `tests/offset.rs`. The independently frozen composed-offset wrapper
and application allowance adapters are separate review scopes. No implementation,
manifest, export, or test file in the repository was edited by this reviewer.

Frozen SHA-256 inputs, independently checked before and after the probe run:

| File | SHA-256 |
| --- | --- |
| `src/offset.rs` | `3515E7683B3D87E41290F269862835A8B05523B02B5258FDC82ACE42CFC9AC51` |
| `tests/offset.rs` | `58F516A177E0BE37642BC884D113146A59E461E73F31A176B8D6635186D360B1` |

The author's proof and red-to-green record are in `offset-precision.md`. This
review independently read the full source, the changed tests, the prior offset
review, and the complete native diff; acceptance was not inferred from the
composed-wrapper review or its passing tests.

## Mathematical review

The new cubic jets restrict the original quadratic derivative polynomial before
applying local-parameter factors `h`, `h²`, and `h³`. The first derivative's three
Bernstein blossoms, the linear second derivative's two endpoint values, and the
constant third derivative agree with the chain rule. Local error allowances have
the corresponding factors; world-coordinate point evaluation retains its
absolute-scale allowance. This avoids the old fixed roundoff floor caused by
subtracting nearly coincident trimmed world-space controls.

For a source cell, the integral of the quadratic Bernstein derivative is the
average of its three controls. Integrating its power form gives the new relative
displacement evaluator. The derivative-control norm average is an upper bound on
source length. The deliberately contracted projection axis and positive
derivative-control projections support a monotone projected source coordinate;
the norm-integral minus projected displacement bounds its prefix deficit. Local
jet allowances and explicit running-prefix addition allowances are included in
the map error. The normal-turn estimate is accumulated from the cell's certified
speed lower bound, acceleration upper bound, and source-length upper bound.

The `4π` turn quantity chooses a source-map budget; it is not substituted for the
actual charged `map.turn`. Actual map error, profile slope/knots, turn, geometric
approximation, endpoint perturbation, joins, and the final aggregate tolerance
gate still determine success. Dividing by the number of mapped cubics therefore
changes allocation and attainable work, without eliminating a certificate term.

The polyline perturbation argument was checked independently. If the nominal
edge directions are `t_i` and every vertex perturbation has norm at most `E`,
the linear variation telescopes to two endpoint terms plus adjacent direction
differences. Its absolute value is bounded by
`2E + E * sum(norm(t_i - t_(i-1)))`. Along an edge perturbation, the norm Hessian
is bounded by the reciprocal of `edge_length_lower - 2E`; the quadratic remainder
is at most `2E² / (edge_length_lower - 2E)`. The implementation includes computed
tangent uncertainty, uses the maximum endpoint error of the generated range, and
checks stored shared-endpoint equality. Separate generation ranges receive
separate endpoint charges. Short-edge fallback is conservative: each short edge
costs at most `2E` directly and can introduce at most two extra run endpoints,
which the added `4E` per short edge covers. This proof uses shared vertices; it
does not assume independent arithmetic errors happen to cancel.

The geometric interpolation/length-deficit bounds remain separate from that
endpoint perturbation bound. Positive derivative projections and positive offset
speed margins remain admission requirements. The probe results below include
honest refusals for backtracking, stationary endpoints, a nearly stationary
tangent, and insufficient aggregate precision. Joins still consume the stored
endpoint errors, including the cubic source-map contribution.

These remain conservative floating-point engineering bounds with the module's
existing arithmetic inflation and platform transcendental assumptions. This is
not a new exact-arithmetic or correctly-rounded transcendental guarantee, nor a
formal proof for every finite binary64 input.

## Work and fresh gates

The fixed `131072` counter now spans both arc-map and approximation recursive
visits across source curves. Each visit is charged before its arithmetic; work
passes from the prior certificate into the next map and back after successful
map construction. Failure returns immediately. Depth remains bounded on every
recursive path. The focused test verifies refusal at exactly `131073` visits.
Length integration, inversion, input/profile admission and topology retain their
separate existing bounds. This is not a universal arithmetic-operation meter.

Fresh commands, both exit zero, using an isolated target to avoid concurrent
publication/export artifacts:

```text
cargo test -p tools-frontend-geometry --test offset --locked --target-dir D:/codex-build/offset-precision-review/target
cargo clippy -p tools-frontend-geometry --lib --test offset --no-deps --locked --target-dir D:/codex-build/offset-precision-review/target -- -D warnings
```

All **20 native tests** passed. This includes the original cubic at `1e-8`, the
semicircle at `5e-9`, the exact nonuniform straight-cubic perimeter, the exact
work-cap refusal, and the previous radius, join, reversal and collapse controls.

## Independent external oracles

The public API harness links the freshly built isolated
`libtools_frontend_geometry-2ac1b3f97c171da7.rlib`. It emits original input and
output binary64 bit patterns; the separate Python verifier reconstructs those
numbers exactly and uses 70-digit arithmetic. No production offset, normal,
projection, derivative, or source-prefix implementation supplies oracle geometry.
Production source length supplies profile-knot declarations only; the verifier
then treats those stored declarations as exact inputs to its own width law.

The main **52 cases** produced **38 numerical successes and 14 explicit
refusals**. All **2,280 point comparisons** and **30 whole-source offset-length
comparisons** were enclosed by the returned bounds. Cases cover variable-radius
semicircles of both orientations, positive and negative widths, decreasing
original-parameter correspondences, a quadratic represented as a cubic, the
original curved cubic, a nonuniform straight cubic, coordinates translated by
`(1024,-1024)`, and scales `1/1024`, `1`, and `1024`.

Point probes use source endpoints and interior fractions of independently chosen
output spans. The oracle evaluates the original polynomial or trigonometric
curve, integrates its physical source length, and applies the exact declared
piecewise affine width law along its independently computed right normal.
Length probes sum output edge lengths in high precision and compare against the
original source's offset-speed integral. Arc and quadratic source coordinates
use analytic formulas; straight-source lengths are analytic. The general cubic
uses independent high-precision prefix quadrature for point checks and is not
counted among these whole-length oracles. The largest observed length
error/reported-bound ratio was about `0.963`; no unreported slack was added to
these comparisons.

A further pair of forward/reversed inflection cases at `1e-6` passes another
**120 point comparisons** on an accepted S-shaped cubic with changing curvature
sign. Separate adversarial Rust tests
cover **14 invalid/nonregular/overflow cases** and one explicit topology finding:
stationary and backtracking curves; widths through `1e308`; nonfinite width
inputs; zero, negative and nonfinite tolerances; and an overflowing slope over a
minimum-subnormal profile interval. All three adversarial test functions pass.

Reproducible external evidence is under `D:/codex-build/review-probes/`:

- `offset-precision-review.rs`, `offset-precision-review.py`, the main
  `offset-precision-review-output.txt` and `offset-precision-review-oracles.txt`;
- `offset-precision-inflection-output.txt` and
  `offset-precision-inflection-oracles.txt`;
- `offset-precision-adversarial.rs` and its compiled test executable.

## Practical limits retained

The repair does not guarantee every regular variable profile reaches `1e-8`.
For example, the tested steeper quadratic profile returns an explicit aggregate
limit around `1.30e-8` at a `1e-8` request. The S-shaped control likewise requires
a looser budget than the tight test. Such refusal is part of the bounded API,
not evidence of an accepted precision certificate.

A high-resolution native candidate can meet its offset error bounds while its
separate topology validation exhausts work. Independently reproduced: radius
`.25` semicircle, widths `.0078125 -> .015625`, a constant-width diameter, Bevel,
both budgets `1e-8`, depth 24. Its 16,387-span result contains
`TopologyUnresolved` from `curve loop pair work`, with requested `1e-9` and
achievable `4.944531872162171e-5`. This finding is explicitly returned. Consumers
requiring verified regions must retain or reject it according to their contract;
they cannot promote the numerical candidate to a topology-verified allowance.

Publication, composed-profile transport, application allowance acceptance, and
sewn garment fit are not established by this native-kernel review.
