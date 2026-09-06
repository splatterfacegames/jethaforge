# Independent composed interval length review

Disposition: **accepted for the bounded shared API**. No blocking numerical or
API defect was found. This does not clear Atelier's protection admission until
the app consumes the reviewed published helper and its original regressions are
rechecked through the actual consumer dependency.

## Readset and independence

Read the complete new `src/curve_ops/composed.rs`, all seven new integration
tests, and the parent `curve_ops.rs` diff. The reviewer previously implemented
the underlying interval/global-length machinery but did not implement this new
composition adapter. The underlying machinery has its own independent review;
this review focuses on preservation of the exact nested affine map and the new
derivative restriction, plus the regression exposed in the separate Atelier
protection review.

Frozen SHA-256 inputs, relative to `crates/tools-frontend-geometry`:

- `src/curve_ops.rs`:
  `2B16A1C757EDC216F37431E64416690618C4DFF3EF1F9377E7A807D074F85A85`.
- `src/curve_ops/composed.rs`:
  `3F0A84D3BAD500C86FF521FC5F904A1D78C8B8CF38F1CDF8CA60093672A3F54F`.
- `tests/composed_interval.rs`:
  `AB27DEFC0593AD76EC0B4AB4508E6C6C12B733745B010704DD844ED3417505E4`.

No implementation or manifest was changed by the reviewer.

## Mathematical review

The public API accepts an original curve, a directed base interval, and a directed
fraction interval. Every input f64 denotes its exact binary value. The actual
parameter map is `u + w*t`, where
`u = base.start + (base.end-base.start)*fractions.start` and
`w = (base.end-base.start)*(fractions.end-fractions.start)` in real arithmetic.

Line and arc length use the factored absolute width directly. They do not obtain
that width by subtracting two independently rounded composed endpoints. Cubics
first enclose the original quadratic derivative controls. Their quadratic blossom
evaluated at `(u,u)`, `(u,v)` and `(v,v)`, with `v` the exact other composed
endpoint, gives the derivative restriction's Bernstein controls. Multiplying each
by the independently enclosed signed width applies the chain rule. This is valid
for either direction of either interval. Interval dependencies can widen the
certificate but do not invalidate it.

The existing global length certificate then bounds the restricted derivative's
norm integral. Its work cap, outward aggregation, global half-width test and
depth limits remain unchanged by the extracted private entry point. The only
identity shortcut is the exact full fraction interval in either direction; it
retains the existing original-interval path and its honest numerical limits.
No broad equality of rounded coordinates or composed parameters is used.

## Executed checks

Fresh checks on the frozen source:

- `cargo test -p tools-frontend-geometry --test composed_interval --test curve_ops
  --lib`: **7 new tests, 26 prior curve tests and 2 budget unit tests passed**.
- `cargo clippy -p tools-frontend-geometry --test composed_interval --test
  curve_ops --lib -- -D warnings`: **passed**.

An independently authored Rust harness exercised 294 nested maps across ordinary
and large-coordinate lines, an analytic arc, `x=t³`, a collinear cubic with two
stationary points, a nontrivial 2D cubic, and a translated exact parabola. Base and
fraction intervals independently reverse; cases include full fractions, partial
fractions, adjacent representable base endpoints, tiny fractions near 0.1, and a
minimum-subnormal fraction width.

A separate Python `mpmath` verifier used 100 decimal digits and the exact input
f64 values. It evaluated original affine maps without first rounding their
endpoints. Line/arc and `x=t³` oracles use independent closed forms; other cubics
integrate their original analytic derivative, with stationary roots used as
integration breakpoints where appropriate.

- **274 successful certificates** enclosed their independent oracle and met the
  unchanged requested half-width.
- **20 explicit precision limits** were returned. These predominantly involve
  the intentionally retained original-interval path for full fractions on tiny
  intervals. They were not treated as successful certificates.
- **27 additional extreme finite overflow probes** returned explicit numerical
  limits, including alternating `±1e308` cubic controls and tiny nested widths.

High-precision quadrature supplements the interval proof; it is not the production
certificate or a claim that quadrature itself is exact.

The original Atelier reproduction was also checked at this API: a 0.3 m line,
base `[1,0]`, fractions `a=0.1` through the fifth next f64 after `a`, and a later
explicit multiplier `1e14`. The helper encloses the correct quantity,
approximately `0.0020816681711721685` m after amplification. It excludes the prior
rounded-endpoint quantity `0.00333066907387547` by more than the app's `1e-4` m
sewing tolerance. No coefficient cap or tolerance change was used.

Scratch evidence:

- `D:/codex-build/review-probes/composed-interval-review.{rs,py,txt}`.
- `D:/codex-build/review-probes/composed-overflow.rs`.

The harness linked the frozen shared worktree build
`D:/codex-build/atelier-stack/target/debug/deps/libtools_frontend_geometry-2ac1b3f97c171da7.rlib`.

The app's `construction-protections-review.md` remains open until publication,
normal Git dependency installation and the common span adapter repair are
verified. This review makes no garment fit, simulation or service publication
claim.
