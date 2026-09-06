# Native open-chain containment

Implemented and frozen for independent review on 2026-09-07. This adds a generic numerical primitive needed by ordinary attached dart legs. It does not edit Atelier, schemas, manifests, curve operations, or the published point classifier.

```rust
pub fn validate_curve_chain_in_region(
    outer: &CurveLoop,
    holes: &[CurveLoop],
    chain: &[DirectedCurve],
    tolerance: CurveTopologyTolerance,
) -> Result<(), GeometryError>;
```

The function is available at `tools_frontend_geometry::boundary::validate_curve_chain_in_region`. Its implementation lives in `crates/tools-frontend-geometry/src/boundary/containment.rs`; the only parent-module change is a private child module and public function reexport.

## Contract and proof

- The complete outer/holes region must pass existing native region validation. Nonfinite chain data is rejected before expensive region validation. Empty, degenerate, disconnected, and closed chains are rejected. Authored gaps larger than the coordinate roundoff guard are never silently bridged, even within `positional_m`.
- Only the first and last endpoints of the overall directed chain may attach to actual outer or hole boundaries. The positional contact band does not grant attachment permission. Internal authored joins and internal subdivision points get no endpoint exemption.
- Chain and boundary curves are subdivided into the existing certified injective native spans. Each injective span has a monotone projection on its endpoint chord. At most 64 scalar bisections locate a potential boundary parameter for each overall chain endpoint. Only evaluation of the native curve within the existing coordinate roundoff guard establishes incidence; projection agreement alone never establishes it. A failure to locate incidence grants no exception.
- Boundary curves are split natively at those parameters. Pair checks orient their single allowed shared endpoint to the parent incident-hull predicate. A pair sharing both allowed overall endpoints splits the chain before checking, so each proof has one endpoint exception. All other pairs require the existing qualified clearance bounds. Native hull/cone separation limits an incidence exception to the junction; broad proximity cannot hide a distant crossing.
- After all chain/boundary pairs pass, one native interior point determines the material component using refined winding of the original native boundaries (represented by their split spans). The connected chain interior cannot cross a boundary already proved separate. Interior points in a hole or outside the outer loop reject.
- The operation proves containment rather than chain simplicity. Self-intersections wholly within material are allowed. It never produces a display polygon or certifies containment merely from sampled endpoints or chords.

These are conservative floating-point predicates, with the same endpoint equivalence and coordinate guard as the existing loop validator, not exact arithmetic. Near-boundary spans, tangent incidence without a separating cone, insufficient depth/precision, and exhausted work can return `NumericalLimit` despite an analytically valid ideal curve. Outside-material results and chain boundary contact are also represented by descriptive `NumericalLimit.operation` values because this additive API does not extend `GeometryError`. Region validation retains its existing typed topology errors.

Native subdivision and attachment splits obey `max_depth`; scalar inversion separately has a fixed 64-iteration limit. Chain preparation, attachment visits/inversion, pair preparation/refinement, and winding share a further 262,144-visit budget after the existing independently bounded region gate. Inputs above the chain size cap reject before allocation. No source curve is mutated or snapped.

## Evidence

Initial `cargo test -p tools-frontend-geometry --test containment` failed with unresolved import for the absent primitive (E0432), before implementation. The first implementation passed 14/15 fixtures: the failing arc attachment was analytically tangent, a case explicitly permitted to refuse in the approved contract. The fixture was separated into a transverse arc success case and an explicit tangent-refusal case. There was no weakening of the predicate to accept tangency.

Fresh final commands, both exit 0:

```text
cargo test -p tools-frontend-geometry --test containment --test boundary --test boundary_point --test correspondence
cargo clippy -p tools-frontend-geometry --all-targets -- -D warnings
```

58 focused tests passed: 20 containment, 20 existing boundary, 11 existing point-classification, 7 correspondence. The containment fixtures independently cover ordinary V mouths in a physical edge; the exact rotated congruent cubic dart-leg shape used by the consumer; reversed cubic sources; two attachments and corners; native circular, cubic, and line boundary incidence; arc chains; hole exclusion and endpoint attachment; outside chains with attached endpoints; hidden cubic excursions; boundary overlap; internal-join contact; near-band endpoints on both sides; interior self-crossings; empty/disconnected/closed/degenerate input; source immutability; translated/scaled geometry; unrelated invalid hole topology; finite/depth/precision/size limits.

No full-workspace or full curve-operations test claim is made here; the curve operations owner was concurrently refining the independent cubic arclength budget.

## Frozen SHA-256

| File | SHA-256 |
| --- | --- |
| `crates/tools-frontend-geometry/src/boundary.rs` | `2CA6C1F978603877667E7D1C50691A1127C747BE79C008447F4CED1362985DB0` |
| `crates/tools-frontend-geometry/src/boundary/containment.rs` | `DD14D0ABC9135DE9920DC4DE380A0684F1CF87A71CB398ED4C518D4316D4C35C` |
| `crates/tools-frontend-geometry/tests/containment.rs` | `E0829EC4F05318ED137C21987A3304A6D9D680A02DE0A7300FB26C2254DD100A` |
| Unchanged `crates/tools-frontend-geometry/tests/boundary_point.rs` | `7FE803D28FF4503743CA33F4EC83905DD7EAAD9D5CAFBCB9F114E1DCD77ACCA8` |
