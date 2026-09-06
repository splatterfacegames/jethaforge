# Generic curve offsets — Task 5 shared half

Implemented in `crates/tools-frontend-geometry/src/offset.rs`, with independent fixtures in `tests/offset.rs`. The coordinator owns the `lib.rs` export and integration. No garment allowance records, schemas, persistence, or manifests are introduced here.

## Public API and conventions

`offset_curve_chain(&CurveLoop, &[OffsetProfile], OffsetOptions) -> Result<OffsetResult, GeometryError>` accepts one profile for every directed source curve. Each `OffsetProfile` contains `OffsetKnot { source_m, distance_m }` values with strictly increasing physical arc lengths, beginning at zero and ending at the measured curve length. The end must agree within the measured length interval plus one percent of the requested length budget. Distances interpolate linearly in directed source arc length. The final affine interval also defines values inside that endpoint measurement uncertainty.

Positive distance is the **right** normal of the directed source curve: it expands a CCW outer boundary and shrinks a CW hole. Negative values reverse that side. Reversal is explicit through the existing `DirectedCurve` convention.

`OffsetOptions { join, positional_m, length_m, max_depth }` requires positive finite metre budgets and depth at most 48. Join choices are `Miter { limit }` (finite dimensionless limit at least one), `Bevel`, and `Round`. There are at most 4096 source curves and 4096 knots per profile; approximation work and arclength-map cells are bounded. Exhaustion, unestablished regularity, or arithmetic scale incompatible with the requested budget returns `GeometryError::NumericalLimit`.

`OffsetResult` contains:

- `loops`: retained candidate curve loops;
- `correspondences`: `source_curve`, `source_interval`, `output_loop`, `output_curve`, and `kind`;
- achieved `positional_error_m` and `length_error_m`;
- `findings`: explicit collapse, self-intersection, unresolved topology, or miter-limit fallback.

`OffsetMappingKind::Offset` maps a retained offset span to its original input curve parameter interval. Reversed input uses produce decreasing intervals. `OffsetMappingKind::Join` maps constructed corner geometry to a zero-width source endpoint interval. A concave line intersection shortens both line spans and updates their source parameter intervals. This mapping does not introduce or infer application entity identities.

## Geometry and numerical evidence

Constant line offsets are analytical lines. Constant circular arcs retain their native arc kind, with signed radius `r + sign(sweep) * distance`. At zero radius, a `Collapsed` finding preserves the source reference even though a point cannot be represented as a valid nondegenerate curve loop. Beyond collapse, the signed-radius candidate remains inspectable, represented by a positive radius and a pi-shifted start angle, together with its collapse finding.

Line corners use supporting-line intersections for miter joins and for trimming overlapping concave spans. Exact arcs use endpoint tangents, never their full-arc chords. Approximated curved miters use the analytical normal-offset derivative `Q' = C' + k |C'| N + d N'`, with endpoint and tangent uncertainty propagated through the intersection condition bound. Miter-limit failures retain a bevel candidate with `MiterLimit`. Round joins use circular arcs; unequal incident widths have explicit radial connectors and the larger-radius circular arc. A zero-width incident side uses its source tangent to define that radial connector. This is a stated join convention, not an inferred garment corner rule.

Variable-width lines remain exact line segments between physical width knots. General curved offsets are approximated by line spans. There is no claim that the offset of a cubic is an exact cubic.

For each regular source span, the implementation bounds the derivative of the unit normal using cubic derivative control hulls or analytical arc bounds. A positive projection of every derivative control certifies a speed lower bound. These bounds establish `M2 >= |Q''|` for the offset curve. On a normalized span, linear interpolation deviation is at most `M2 / 8`. When the velocity projection onto the midpoint tangent is bounded below by `v_min > 0`, the length deficit is at most `M2² / (24 * v_min)`. The implementation adds endpoint, coordinate-scale, normal-normalization, trigonometric, and intersection-sensitivity allowances, refines until per-span budgets hold, then checks the aggregate budgets.

Cubic variable profiles use a monotone projected-chord source arc-length map. Within each certified source cell, the coordinate derivative is `C' dot chord_axis`, no larger than the true source speed. Summed control-polygon/chord deficits bound the error of every prefix by `E`. Width error is at most `max_abs_profile_slope * E`. The corresponding integrated derivative error is bounded using that prefix deficit, the number of profile slope changes, and a control-hull bound on total normal rotation. Consequently, the source coordinate approximation contributes explicit positional and length error instead of silently substituting parameter-linear width. Physical width breakpoints are located in this monotone map and retain original curve parameter intervals.

These are conservative floating-point certificates with explicit arithmetic allowances, consistent with the surrounding geometry module. They are not exact-arithmetic predicates or a promise of correctly rounded platform trigonometric functions. Degenerate tangents and uncertain numerical budgets are not certified from samples.

## Topology and scope limits

Source closure, winding, and topology are checked through the shared boundary validator. Output candidates are checked separately. Self-intersecting and numerically unresolved candidates are returned with findings; they are never promoted to a valid region merely because a display polygon appears simple.

The implementation returns the raw connected offset candidate and its findings. It does **not** perform a planar Boolean arrangement or claim to enumerate resolved lobes of a self-intersecting offset as production-ready regions. Concave corners involving nonlinear source curves return an explicit `TopologyUnresolved` finding instead of claiming a chord intersection is the true curved trim. Collapsed source spans have explicit findings; surviving candidate geometry is retained. Consumers must evaluate findings and must not silently choose or discard a lobe. This distinction is required for the garment allowance adapter.

This shared task does not establish garment stitch/cut interpretation, hem construction, allowance completeness, manufacturing readiness, sewing fit, or simulation validity. Those remain the application-owned half of Task 5 and later tasks.

## Verification

The initial shared test target failed because the new offset API was absent. The variable cubic fixture subsequently exposed an exhausted source-integration certificate and an exhausted offset subdivision budget; replacing independent fine prefix integrations with the bounded monotone arclength map made that fixture pass without relaxing the requested output budgets.

`cargo test -p tools-frontend-geometry --test offset` passed 17 tests at the latest completed test point:

- independent 400 × 600 mm rectangle plus 10 mm miter extent of 420 × 620 mm;
- analytical circle radius and circumference;
- round and bevel perimeter oracles;
- concave L trimming and retained collapsed concave-inset candidate;
- measured variable-width line knot;
- exact and beyond-radius clockwise hole collapse;
- variable circular offset checked against the Archimedean-spiral length integral and radial displacement;
- variable cubic checked against independently written polynomial evaluation and Simpson integration for source distance, normal displacement, and offset length;
- reversed source parameter mappings, miter-limit finding, and explicit exhausted subdivision.
- exact semicircle/diameter miters, ideal tangent miters on approximated cubics, and large-radius analytical output scale/closure (including an exact two-sum floating-point addition residual oracle).
- unequal round widths of `3e-10`, `3e-8`, and `3e-6 m` meeting `1000 m`, checked against an independent source-normal radial endpoint.

Independent review exposed full-arc chord use at a corner and source-only arithmetic accounting for very large analytical offsets. Those now have regression fixtures. A further independent cubic miter oracle reproduced a join error of `1.0768e-5 m` against a previous `3.368e-6 m` bound; using the analytical offset tangent plus propagated intersection uncertainty resolved that regression.

The unequal-radius round regression first failed with `3.3100455546e-6 m` radial endpoint error against a `2.542586941e-9 m` certificate. Round rays and arc angles now derive directly from source normals, avoiding cancellation when subtracting a tiny offset endpoint from its source vertex. Radius-scaled normal uncertainty is charged to both certificates. Endpoint side uses the evaluated affine distance at measured source length, and refuses an unresolved sign instead of using the last knot's potentially different sign.

The final targeted strict-clippy run contains no offset diagnostics, but fails on five concurrent boundary-module MSRV uses of `f64::next_up/next_down` (reported to that owner). The earlier local large-argument helper warning was resolved by collecting the recursive arc-map state into `ArcMap`. The coordinator records the final shared MSRV gate after that owner finishes.

The full `cargo test -p tools-frontend-geometry` gate passed after the final round repair: 20 boundary, 7 correspondence, 21 curve-operations, 15 foundational geometry, and 17 offset tests (80 total).
