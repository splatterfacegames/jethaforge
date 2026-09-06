# Certified composed arclength points

Scope: new `curve_ops/composed_point.rs`, its tests, and the parent module's narrow counted-integration extraction/reexports. `composed.rs` is unchanged. No Atelier source, manifests or serialization schemas change.

## Public contract

```rust
composed_point_at_length(
    curve: &Curve,
    base: ParameterInterval,
    fractions: ParameterInterval,
    distance_m: f64,
    search: LengthSearch,
) -> Result<ComposedPointEstimate, GeometryError>
```

`ComposedPointEstimate` contains `parameter`, `point`, `arclength_error_m` and `position_error_m`. All source/interval floats denote their exact binary values. The declared native map is `base.start + (base.end - base.start) * fraction`; both interval directions are retained.

`parameter` is a representable parameter on the original curve. Its arclength bound covers the absolute residual of its **signed directed** distance from the exact nested start against the requested distance, including when rounding places that native parameter just outside a tiny declared span. The search does not clamp native parameters to rounded span endpoints. The selected source parameter stays in the original `[0,1]` domain.

`point` is the midpoint of a rigorous enclosure of the original curve at that native parameter. Its spatial bound covers distance to the exact requested arclength location, including curve evaluation. Both reported bounds must be finite, nonnegative and no greater than `search.error_m`; otherwise the query returns a numerical limit.

Request either exact declared endpoint with distance zero, reversing the fraction interval for the other endpoint. Zero-distance queries do not substitute rounded composed endpoints or a measured total length. Positive distances must be certified within the declared length: a request above the total upper bound is invalid; overlap with total-length uncertainty returns `NumericalLimit`. This avoids claiming an exact requested location exists when the request may exceed the true length. Consumers that intentionally support *measured* endpoints can request the declared end with reversed fractions plus zero and separately retain their nominal-distance-to-end uncertainty.

## Certificate construction

1. Each candidate fraction remains within the directed declared fraction interval. Its prefix length is enclosed using the original curve and exact nested affine map. Lines/arcs retain the factored interval width. Cubics restrict the original derivative's Bernstein blossom before multiplying the factored width; no rounded trim or world-point subtraction defines the prefix.
2. Outward interval arithmetic encloses the exact composed parameter. The chosen native parameter's distance from that enclosure is multiplied by an analytic or Bernstein derivative-hull bound. This bounds signed arclength displacement between the exact composed and rounded native parameters, including displacement across the declared start or end.
3. The absolute prefix-distance residual plus that rounding displacement bounds the rounded native parameter's requested arclength residual. Directed arclength is Lipschitz under the derivative-speed bound even when the candidate lies outside the declared tiny interval.
4. `certified_curve_point` encloses the exact native evaluation: affine interval arithmetic for lines, de Casteljau intervals for cubics, and the existing rigorous range-reduction/Taylor sine-cosine enclosure for arcs. Polynomial native endpoints retain their exact stored values.
5. Euclidean separation on a curve is bounded by traversed arclength. Adding the evaluation-enclosure radius to the native arclength residual therefore bounds the returned point's spatial error against the exact requested location. This is not a spacing or sampled-fit certificate.

The inversion accepts a candidate only when both bounds fit. Ambiguous comparisons, unrepresentable native precision, unavailable trigonometric/coordinate precision, depth exhaustion and work exhaustion remain explicit failures. There is no coordinate/coefficient rejection cap. Exact stored polynomial endpoints at `f64::MAX` remain queryable where the certificate is exact.

## Aggregate work

The query has one cap of **262,144** computed derivative bounds / certified candidate evaluations. Analytic prefix evaluations consume one unit; cubic prefixes debit their actual computed derivative-node count from the same remaining counter. Every failed prefix stops the query immediately. `LengthSearch` additionally bounds inversion iterations and each prefix's subdivision depth. Cached-tree housekeeping retains the existing integration algorithm; no full work allowance is reset for each trial.

The only parent-helper change extracts `cubic_derivative_length_counted`, which returns the existing result plus `nodes.len()` on success. The previous helper wraps it and discards the count, preserving its previous API and failure behavior. Two new internal tests prove that completed prefixes and candidate evaluations share the remaining budget and that later cubic refinement cannot spend a fresh allowance.

## Verification

The API stub produced the intended behavioral failures before implementation. The independent integer dyadic oracle represents tested `[0,1]` inputs on a `2^-56` grid and computes exact nested affine numerators in signed 128-bit integers. Regression coverage includes one/five-ULP reversed fractions whose rounded native endpoints collapse, both directions, ordinary interior queries, the strict `1e-20` refusal, a `2^40` source with an exact unit declared boundary but unrepresentable native precision, translated world-coordinate error distinct from parameter error, nonlinear/curved cubic inversion, arcs, invalid domains, and exact extreme-coordinate endpoints.

`cargo test -p tools-frontend-geometry`: **136 passed** (including 9 new integration tests and 2 new internal aggregate-budget tests). Existing composed-length and length-work regressions pass.

`cargo clippy -p tools-frontend-geometry --all-targets --no-deps -- -D warnings`: **passed**. Scoped `rustfmt --edition 2024 --config skip_children=true --check` for the three owned implementation/test files: **passed**. The parent diff is 15 additions and one replacement; `composed.rs` has no diff.

Frozen SHA-256 for independent review:

| File | SHA-256 |
| --- | --- |
| `src/curve_ops.rs` | `34f8ebefbedcaf1f9b58c05b7482d49d2aa4387bbba7ea354ebeb685686a535a` |
| `src/curve_ops/composed_point.rs` | `2a3e211804e74af75674d5e3a47c7c8330dfd6f3e8a01514d72f117c55277bdf` |
| `tests/composed_point.rs` | `01344aebc57f329c6986335bbee018c7f80a35774249e5e3a209405dc8e51687` |
| unchanged `src/curve_ops/composed.rs` | `3f0a84d3bad500c86ff521fc5f904a1d78c8b8cf38f1cdf8ca60093672a3f54f` |

Consumer sample qualification is separate. The seam owner reports its scratch consumer tests now preserve existing measured endpoints using the documented endpoint convention; the feature and allowance owners retain their respective app integration work.
