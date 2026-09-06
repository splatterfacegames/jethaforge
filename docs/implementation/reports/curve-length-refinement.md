# Global cubic length refinement and native endpoint certificates

Scope: shared `curve_ops.rs`, its scoped tests, and this report. This extends the
previous curve foundation; it does not establish sewn fit or complete garment
construction. Independent review of this extension is required separately from
the earlier correspondence-helper review.

## Reproduced failure

The cubic with controls `(0.25,0.5)`, `(0.24,0.55)`, `(0.16,0.55)`, `(0.15,0.5)`,
full interval, requested half-width `1.5625e-10` metres and depth 24 failed with
`NumericalLimit`, reporting a leaf uncertainty `3.233329900461578e-15`. A second
regression, the exact polynomial `C(t)=(3t,3t²)` at `1e-10`, also failed. Both
failures were observed before production edits. The old traversal halved an
error allocation at every depth; an individual leaf's allocation could become
unattainable even when the whole curve's requested bound was achievable.

## Certificate and allocation

Length uses the quadratic Bernstein controls of the derivative, `Di=3(Pi+1-Pi)`.
For each parameter interval, the norm of `(D0+D1+D2)/3` bounds length below, and
`(|D0|+|D1|+|D2|)/3` bounds it above. These follow from integrating the Bernstein
basis and the triangle inequality; they are not sampled estimates.

Subdivision applies de Casteljau to those derivative controls and multiplies
each child's controls by one half for its normalized parameter. Uncertainty
therefore scales with interval length, avoiding repeated subtraction of
uncertain world-space endpoints. Initial trimming and derivative construction
still use outward arithmetic on the original stored curve, so source-coordinate
roundoff remains included.

A priority queue refines the leaf with the largest bound width. A cached binary
tree aggregates every leaf with outward additions. Each parent intersects its
previous certificate with its newly aggregated certificate; both enclose the
same mathematical length. Success requires the root's half-width to meet the
unchanged requested tolerance. A leaf at the depth limit stays in that global
certificate while other leaves may still improve it.

The existing hard cap of 262,144 computed bounds remains. Root computation costs
one; a split costs two additional bounds, checked before allocation. Depth and
work exhaustion report the current global uncertainty. Arithmetic failures and
unattainable precision remain explicit errors. The cached tree and queue avoid
rescanning the entire leaf collection after each subdivision.

## Endpoint API

```rust
pub fn endpoint_distance_bound(
    a: &Curve, ta: f64,
    b: &Curve, tb: f64,
    search: LengthSearch,
) -> Result<f64, GeometryError>;
```

This returns an upper bound on the distance at the two original parameters. The
gap between its upper and lower certificates is at most `search.error_m`; callers
compare the returned upper bound with their own positional tolerance. Parameters
may be endpoints or interior points. All line/cubic/arc combinations are allowed.

Polynomial endpoints use the original stored point, interior polynomial points
use outward de Casteljau, and arcs use the existing certified Taylor/Lagrange
trigonometric enclosures. Structurally identical curves at identical parameters
have exact distance zero. Equality of rounded evaluated coordinates is never
used as a shortcut. One work item and no subdivision depth are consumed; zero
work budget, invalid input and unresolved numerical uncertainty reject.

## Validation

The added intake regression uses the independent 90-digit integral of the exact
input f64 values:
`0.13585450887550015353104078691031205170666487383897106032392159372036322892886092708320702`.
The analytical parabola oracle uses
`F(t)=1.5*t*sqrt(1+4*t²)+0.75*asinh(2*t)` and checks directed trimming and inversion.
Only the separately stated oracle conversion rounding is added when comparing
the independent numerical oracle to a returned certificate.

Additional tests cover a strict root-plus-two-children work budget, finite
unattainable-precision failure, mixed line/semicircle/cubic joins, changed endpoint
geometry, exact identical source parameters, tiny gaps at large coordinates,
invalid parameters, zero work, and unresolvable arc angles. The exact collinear
cubic with controls `0, 0.5, -0.5, 0` has two stationary points and coincident
endpoints; its independently known total variation `sqrt(3)/3` is also enclosed
at requested half-width `1e-11`.

Fresh final gates:

- `cargo test -p tools-frontend-geometry --test curve_ops --lib`: 26 integration
  tests and 2 work-budget unit tests passed. The integration suite ran in 12.08 s.
- `cargo clippy -p tools-frontend-geometry --lib --test curve_ops -- -D warnings`:
  passed.
- An external Rust harness evaluated 225 mixed line/cubic/arc parameter pairs and
  12 cubic intervals. A separate Python `mpmath` calculation at 80 decimal digits
  recomputed the original mathematical curves using exact input f64 values.
  Every returned endpoint upper bound enclosed the independent distance, every
  upper-bound excess was within its `1e-11` request, and every length interval
  enclosed its independent integral with half-width at most `1e-9`. Maximum
  endpoint upper-bound excess was approximately `1.4650353057e-14` metres.
  These numerical oracle checks supplement the analytical certificate argument;
  high-precision quadrature is not itself the production certificate.

Scratch oracle harness, verifier and captured data are
`D:/codex-build/review-probes/curve-length-endpoint-oracles.{rs,py,txt}`. The harness
linked the current shared worktree build
`D:/codex-build/atelier-stack/target/debug/deps/libtools_frontend_geometry-2ac1b3f97c171da7.rlib`.

Frozen SHA-256 readset for independent review:

- `src/curve_ops.rs`:
  `0BF330EB1F47CDDD2DB0270A4911CA37C41919532F6D500109345DC74E5CF57D`
- `tests/curve_ops.rs`:
  `A98D0E0C128BDE69953604016B07E8E86351C8CC4C2ABA7EDB9A135C12A9192A`

Atelier's feature and component acceptance gates must use the subsequent
published shared Git revision through the normal consumer dependency. This
task does not introduce dependency path overrides or establish those consumer
gates before that publication. Independent review is in progress.
