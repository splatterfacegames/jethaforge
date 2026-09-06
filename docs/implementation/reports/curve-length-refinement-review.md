# Independent length refinement and endpoint-bound review

Reviewed 2026-09-07. Scope: global cubic length refinement and `endpoint_distance_bound` in `crates/tools-frontend-geometry/src/curve_ops.rs`, their tests, and `curve-length-refinement.md`. Read the derivative interval construction, trimming, norm arithmetic, queue/tree aggregation, length-to-parameter inversion, native point/trigonometric enclosures, and changed tests. No implementation, manifest, or dependency edits were made. Containment and garment integration are separate reviews.

## Verdict

**Specification verdict: acceptable for the stated extension. Quality verdict: no blocking correctness finding identified.** The requested precision remains an acceptance condition; the new priority traversal does not substitute a looser error allowance. The endpoint helper establishes a distance certificate for original source parameters and supports mixed native curve kinds without comparing rounded materialized points for equality.

The mathematical length construction is consistent: the norm of the integrated quadratic derivative is a lower bound, and the integral of the weighted derivative-control norms is an upper bound. Outward arithmetic encloses both. Subdivision scales child derivative controls by one half for their normalized parameter, and outward parent sums enclose the complete curve. Intersecting a parent's prior bound with the refined sum is valid because both enclose that same length. Depth-limited leaves remain in the root certificate; inability to meet the global request returns a limit. Root and both child computations count toward the hard work cap before allocation.

The endpoint helper validates both curves, parameters, tolerance, and work budget before the exact structural same-curve/same-parameter shortcut. Stored polynomial endpoints are used directly; interior polynomial points use interval de Casteljau. Arc points use interval angle arithmetic and Taylor/Lagrange enclosures. The returned upper/lower gap must meet the requested error. Equal rounded evaluations are not accepted as proof of zero distance. Unresolved arithmetic or trigonometric uncertainty returns an error.

## Fresh verification

- `cargo test -p tools-frontend-geometry --test curve_ops`: **26 passed**.
- `cargo test -p tools-frontend-geometry --lib`: **2 passed**, including the root-plus-two-children work accounting and bounded impossible-precision failure.
- `cargo clippy -p tools-frontend-geometry --lib --test curve_ops -- -D warnings`: **passed**.

The exact intake cubic `(0.25,0.5), (0.24,0.55), (0.16,0.55), (0.15,0.5)`, interval `[0,1]`, depth 24, request `1.5625e-10` returned value `0.135854508875500157` and error bound `1.56241630744347075e-10`. The independent integral of the exact stored binary64 coordinates lies inside that certificate.

## Independent probes

Reviewer-owned external source and oracle driver:

- `D:/codex-build/review-probes/independent_length_endpoint.rs`
- `D:/codex-build/review-probes/independent_length_endpoint.py`

The driver passes exact binary64 inputs to an executable linked to the current local shared geometry artifact, computes reference values with 90-digit mpmath arithmetic, and checks the actual reported bounds without adding an arbitrary comparison epsilon. These numerical reference checks complement the bound-construction review; numerical quadrature alone is not a proof for every input.

`python D:/codex-build/review-probes/independent_length_endpoint.py` passed **95 cases**:

- **12 cubic lengths:** the intake curve, exact polynomial `C(t)=(3t,3t²)`, a translated intake-shaped curve near `(17,-20)`, and the polynomial translated to `(1e10,1e10)`. Each uses full, `[0.1875,0.8125]`, and reversed partial intervals. The large translated partial case uses an explicitly achievable `1e-3` request; all other requests remain `1e-8` or the intake `1.5625e-10`. Reference lengths integrate the independently evaluated polynomial derivative using exact stored inputs.
- **2 directed inversions:** polynomial intervals `[0.125,0.875]` and its reverse, with distances independently integrated to parameter `0.375`. The independently recomputed physical residual at the returned parameter is within the reported arclength error and requested `1e-8`.
- **76 endpoint bounds:** deterministic mixed line/cubic/arc pairs at endpoints and interior parameters, scales `1`, `1e-150`, and `1e-280`, plus world origin `1e8`. Each returned upper bound encloses the independent polynomial/trigonometric distance and exceeds it by no more than the requested error.
- **5 explicit refusals:** impossible cubic precision, exhausted cubic depth, distinct parameters whose tiny separation is hidden by world-coordinate materialization, an unresolvable huge arc angle, and a tight request for an arc endpoint whose radius addition rounds in world coordinates.

Particularly relevant endpoint probes:

1. A line from `(1e8,0)` to `(1e8+1,0)` evaluated at `0.3` and `0.30000000000001` has a nonzero exact source separation. The loose certificate encloses it; a `1e-16` request refuses rather than returning zero.
2. A stored line endpoint at `1e8` and a cubic endpoint at `nextafter(1e8,+∞)` retain their one-ULP separation even with a `1e-20` error request.
3. An arc centered at `(1e8,0)`, radius `0.3`, start angle zero is compared with a line starting at the rounded stored value `1e8+0.3`. The independent exact radius-sum residual is enclosed with error request `1e-5`; request `1e-12` refuses. Shared rounded coordinates never become a false exact join.
4. Structurally identical huge-angle arcs at the same parameter return zero legitimately, while comparison against different source geometry with unresolved angle precision refuses.

No source edits or additional implementation regressions were needed. The review does not claim complete geometry coverage or downstream component/dart acceptance.

## Frozen snapshot

SHA-256 was checked again after verification:

- `src/curve_ops.rs`: `0BF330EB1F47CDDD2DB0270A4911CA37C41919532F6D500109345DC74E5CF57D`
- `tests/curve_ops.rs`: `A98D0E0C128BDE69953604016B07E8E86351C8CC4C2ABA7EDB9A135C12A9192A`

No open findings with a reproducing failure remain in this review scope.
