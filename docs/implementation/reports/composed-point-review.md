# Independent composed point-at-length review

Disposition: **accepted for the bounded shared API**. No blocking defect was found
in the frozen implementation. App sample qualification, restriction/offset
helpers, skinning and later consumer integrations are outside this review.

## Readset and independence

Read the complete `src/curve_ops/composed_point.rs`, its nine integration tests,
two internal aggregate-budget tests, the implementation proof in
`composed-point.md`, and the narrow parent extraction/reexport diff. The reviewer
did not implement this point adapter. The underlying interval and global-length
machinery was previously implemented by this reviewer and independently reviewed
by another agent; this review concerns its new composition, location, separate
bound propagation and aggregate-work adapter.

Frozen SHA-256 inputs relative to `crates/tools-frontend-geometry`:

- `src/curve_ops.rs`:
  `34F8EBEFBEDCAF1F9B58C05B7482D49D2AA4387BBBA7EA354EBEB685686A535A`.
- `src/curve_ops/composed_point.rs`:
  `2A3E211804E74AF75674D5E3A47C7C8330DFD6F3E8A01514D72F117C55277BDF`.
- `tests/composed_point.rs`:
  `01344AEBC57F329C6986335BBEE018C7F80A35774249E5E3A209405DC8E51687`.
- Unchanged `src/curve_ops/composed.rs`:
  `3F0A84D3BAD500C86FF521FC5F904A1D78C8B8CF38F1CDF8CA60093672A3F54F`.

## Certificate review

The API retains exact binary input values in the two directed affine maps. Each
candidate prefix measures that declared map using factored widths and, for
cubics, the original derivative blossom. It does not measure a materialized trim
or infer length from sample spacing.

The parameter returned to callers is necessarily a representable native curve
parameter. The implementation encloses its separation from the exact composed
candidate and multiplies it by a global native derivative-speed bound. Together
with the certified prefix residual, this bounds the signed arclength residual
from the exact declared start. The argument remains valid when parameter rounding
places the returned parameter outside a tiny declared span; the original native
parameter domain remains `[0,1]`.

The returned point is separately enclosed at that native parameter by the
certified polynomial/arc evaluation. Euclidean distance along a curve cannot
exceed traversed arclength, so adding the evaluation-enclosure radius gives a
valid spatial bound against the requested exact location. The implementation
checks both bounds, finite arithmetic and the caller's unchanged tolerance before
success. Native endpoint identities preserve exact stored polynomial endpoints;
rounded coordinate equality is not a substitute for a certificate.

Positive distances are admitted only at or below the certified total lower bound.
Requests above the total upper bound reject as outside the domain, and requests
overlapping total uncertainty return a numerical limit. Exact declared endpoints
use zero distance, with fraction reversal for the opposite endpoint. This is an
explicit API convention, not evidence that a rounded measured total is exact.

## Aggregate work review

The counted private length helper returns its actual computed node count.
Successful prefixes debit the query's single remaining counter, as do analytic
prefixes and candidate evaluations. A failed prefix immediately ends the query;
it cannot retry with a reset allowance. The existing child-allocation check
continues to charge the root and both children before a split. The independent
read found no path that grants a fresh allowance to an inversion trial.

Besides the two internal tests, a public-API probe used the exact parabola
`C(t)=(0.75t,0.75t²)`, full maps, distance `0.23456789` and error `1e-10`.
Standalone prefixes at parameters `1`, `0.5`, `0.25` and `0.375` each attained
half-width `1.25e-11`. The aggregate point inversion correctly exhausted its
shared budget with `cubic interval length work budget`, reporting current
uncertainty approximately `1.5245804618757578e-11`. Thus successful standalone
prefixes do not imply an unlimited combined query.

## Executed verification

Fresh checks on the frozen source:

- `cargo test -p tools-frontend-geometry --test composed_point --test
  composed_interval --lib`: **9 point tests, 7 composed-length tests and 4 budget
  unit tests passed**.
- `cargo clippy -p tools-frontend-geometry --test composed_point --test
  composed_interval --lib -- -D warnings`: **passed**.

An independently authored Rust harness produced 96 query cases. A separate
Python `mpmath` verifier used 100 decimal digits, exact input f64 values and
independent analytic cumulative-length/curve formulas. Its fixtures include:

- `C(t)=1-t` with reverse base maps and one/five-ULP fractional spans, including
  collapsed rounded endpoints and strict `1e-20` precision refusal;
- an arbitrary line with independently calculated speed and a `2^40` native line
  whose small declared span has much coarser native parameter resolution;
- an arc with nonzero start angle, negative sweep and translated center;
- `x=t³`, an exact parabola, a translated parabola, and a collinear cubic with
  two stationary points and backtracking;
- independently reversed base/fraction maps, endpoints and interior distances.

**84 successful results** enclosed both their independently calculated signed
native arclength residual and spatial distance to the requested target, with both
reported bounds within the unchanged requested tolerance. **12 cases returned
explicit precision limits**, covering the deliberately unrepresentable tiny and
large-native-line cases. Independent assertions also checked refusal of a positive
distance overlapping uncertain total length and a distance outside that domain.

These high-precision calculations supplement the certificate argument; they are
not the production numerical proof. Scratch evidence is:

- `D:/codex-build/review-probes/composed-point-review.{rs,py,txt}`.
- `D:/codex-build/review-probes/composed-point-budget-review.rs`.

The harness linked the frozen shared worktree artifact
`D:/codex-build/atelier-stack/target/debug/deps/libtools_frontend_geometry-2ac1b3f97c171da7.rlib`.
No implementation, manifest, generated schema or commit was changed by the
reviewer. Publication and actual app consumer verification remain separate gates.
