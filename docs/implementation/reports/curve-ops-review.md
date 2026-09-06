# Curve operations independent review

6 September 2026. Reviewed Task 1 of `D:/codex-workspaces/atelier/garment-authoring/docs/superpowers/plans/2026-09-06-garment-construction.md` against the complete new `crates/tools-frontend-geometry/src/curve_ops.rs` and `tests/curve_ops.rs`. Both files were untracked additions over shared baseline `d4262e42eb4f54998a9f7d7b3294f09fa23640e8`; this review did not rely on `git diff`. Other in-progress boundary, correspondence, offset, construction and contract work was excluded.

**Spec verdict: accepted for Task 1's numerical module, subject to the stated numerical limits below. Quality verdict: no unresolved material finding in the final reviewed snapshot.** Two issues found during this review were corrected by the assigned worker and rechecked. A separate adversarial projection defect found by that worker during review was also inspected after correction. No source was edited or committed by the reviewer.

## Findings and resolution

### R1 — P1, resolved: shifted arc parameterizations could silently change geometry

Locations: `src/curve_ops.rs:98`, `reversed` at line 115 and `split` at line 143; regression `tests/curve_ops.rs:363`.

The initial implementations accepted `CircularArc(center=(0,0), radius=1, start_angle=1e16, sweep_angle=PI/2)` and shifted its start angle using ordinary addition. At the midpoint, the original evaluates angle `1e16`, while its reversed representation evaluates angle `1e16+2`, because the floating-point grid cannot resolve the intermediate sweep additions. The resulting positions differ by approximately 1.683 m. A finite-value check alone did not protect the advertised source parameter mapping. The worker confirmed this reproduction.

The final implementation checks the stored angle's representable spacing before arc reversal/splitting, and returns `NumericalLimit` when that spacing exceeds its declared roundoff allowance. It does not silently normalize the original arc, which would also alter the existing evaluator's meaning. `trim` inherits the guard when it reparameterizes. The regression checks reversal, split and trim refusal for the concrete case. Inspected and independently passed.

### R2 — P2, resolved: the projection visit budget was enforced only on one branch

Locations: `src/curve_ops.rs:753`, particularly the loop-entry check at line 759; regression `tests/curve_ops.rs:380`. The same correction was applied to the internal length work cap at line 440.

Independent live reproduction against the initially frozen compiled library:

```text
C = cubic((-1,1),(-1/3,-1/3),(1/3,-1/3),(1,1))
query = (0,-1)
error_m = 6, max_depth = 40
max_iterations = 1 -> NumericalLimit
max_iterations = 2 -> Ok(parameter=0.5, distance=1)
```

The root requires subdivision, and both children then certify, so the successful result uses three visits. The initial code checked the visit limit only when a node needed further subdivision; already-certified and pruned nodes bypassed it. This was a budget-contract failure, not an incorrect distance estimate.

The final implementation checks the budget before every visited projection node, including those that later prune or certify. The worker added a second red-to-green reproduction using `C=(t,t²)`, query `(-1.5,2)` and a two-visit budget. The length routine likewise enforces its 262,144-node internal cap before every visit. The public field documentation now distinguishes projection node visits from inversion bisection steps. Inspected and independently passed.

### R3 — resolved before final freeze: artificial subdivision endpoints could appear as additional minima

Locations: `src/curve_ops.rs:788`; regression `tests/curve_ops.rs:275`.

The worker's added case `C(t)=((t-0.5)^3,0)`, query `(0,2)`, exposed redundant candidate endpoints around the multiplicity-five stationary minimum. Strictly monotone subsegments had contributed their artificial endpoints as if those were minima of the original smooth curve.

The final search discards an artificial endpoint when interval Bernstein coefficients certify strict monotonicity, while retaining original-domain endpoints and regions where the sign cannot be certified. A true stationary point at a split endpoint cannot satisfy that strict sign test, so its region remains under consideration. This correction was inspected; the stationary-minimum test and three-separated-equal-minima test independently pass. Discovery/red evidence for this issue belongs to the worker, not this reviewer.

## Numerical assessment

- The API matches Task 1. Intervals are validated, may be descending, and strict endpoint splits are refused. Lines/arcs remain their original kind; cubic slicing uses de Casteljau rather than replacing authored geometry with a polyline.
- Cubic interval lengths use outward-rounded interval controls, chord lower bounds and control-polygon upper bounds. Accepted segment bounds are accumulated outward; the final achieved half-width is checked again. This is materially stronger evidence than agreement between two sampled approximations.
- Inversion obtains bounded prefix lengths and reports physical residual uncertainty. If a prefix interval straddles the target, its reserved measurement error is smaller than the acceptance tolerance, so acceptance occurs before an uncertain sign could drive a wrong bracket update. Constant curves, invalid distance, exhausted work/depth and unresolved roundoff return errors. An endpoint may be returned when its length uncertainty contains the requested distance; this explicitly documented behavior does not claim exact membership beyond the available numerical resolution.
- Cubic projection uses global hull-distance lower bounds, evaluated upper bounds and strict Bernstein derivative signs. It retains separate candidate neighborhoods when they cannot be excluded, including distinct parameters mapping to the same spatial point. The returned `error_m` bounds excess objective distance above the global minimum; it is not a parameter-coordinate or topology-resolution guarantee.
- Candidate coverage and distance certification still depend on the interval arithmetic's IEEE-754 assumptions. Analytic arc projection additionally uses a stated `128 * EPSILON` scale/angle allowance for platform transcendental calculations. This review found no concrete counterexample within its supported regime, but neither the tests nor this review prove a uniform error bound for every platform's `sin`, `cos` or `atan2`. The source's explicit platform-trigonometry qualification should remain in the shared numerical status documentation; do not describe it as a formal platform-independent libm certificate.
- A continuum of arc projection minima, such as projection of the center onto a full circle, is refused because the finite candidate API cannot represent it. Near-unresolvable angle shifts, excessive translation roundoff and exhausted budgets likewise produce explicit numerical limits.

## Verification and final snapshot

Fresh independent command in the shared garment-kernel worktree:

```text
cargo test -p tools-frontend-geometry --test curve_ops --locked
14 passed; 0 failed
```

The suite includes analytical line/quarter-circle checks, both maps of a nonuniform cubic split, a polynomial length oracle, stationary-speed inversion, reversed intervals, endpoint/out-of-domain handling, three equal projection minima, positive-distance and multiplicity-five stationary minima, full-circle endpoint identities in both directions, non-finite/unrepresentable inputs, and depth/work/roundoff refusal. The reviewer also compiled an external probe from stdin into the build-artifact directory for R2; no repository source probe was created.

The targeted suite was rerun after the final budget repair. The broader existing geometry suite was run by the worker; it was not rerun by this reviewer, and unfinished neighboring modules were not included in this verdict. Passing analytical cases supports these implemented behaviors; it is not proof over all curves or evidence of garment-construction/fit acceptance beyond Task 1.

Final SHA-256:

| File | SHA-256 |
| --- | --- |
| `crates/tools-frontend-geometry/src/curve_ops.rs` | `7be9e004eb257bea987a1dc3385e66d19512d2f012c870a7ab0bd854d6d6292e` |
| `crates/tools-frontend-geometry/tests/curve_ops.rs` | `af783339a328ed4f08fb8341611297814af0f70ffd4815061f6f2cc55d503a43` |
