# Curve-region point classification

Status: implemented and frozen for coordinator/independent review. No commits, shared schema edits, manifests or module-index changes were made by this worker.

## Approved contract

This bounded addition supports consumers such as dart previews that need to establish whether a point is strictly in material. The coordinator approved the exact contract before implementation:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointLocation {
    Inside,
    Outside,
    Boundary,
}

pub fn classify_point_in_region(
    outer: &CurveLoop,
    holes: &[CurveLoop],
    point: Point2,
    tolerance: CurveTopologyTolerance,
) -> Result<PointLocation, GeometryError>;
```

Both live in the existing shared geometry `boundary` module. `Inside` requires the point to be inside the outer curve loop, outside every hole, and farther than `positional_m` from every authored boundary curve. `Outside` is similarly clear of every boundary band, but outside the outer loop or inside a hole. `Boundary` means a distance within the explicit `positional_m` band has been certified. It never combines contact and uncertainty.

Unresolved threshold comparisons, insufficient coordinate precision or exhausted depth/work return the existing `GeometryError::NumericalLimit`. Nonfinite input or intermediates return `NonFinite`. No new root error variant was required.

## Implementation

The point is checked for finite coordinates before any region work. The complete existing `validate_curve_region` gate then runs: invalid winding, invalid outer topology, invalid holes, inter-loop contacts and nesting errors cannot be bypassed by an apparently obvious outside or boundary query.

Directed curves are prepared as the existing injective native spans. Endpoint distances and conservative curve/chord envelopes establish either contact with the positional band or clearance beyond it. Unresolved envelopes subdivide within the existing depth/work bounds. A certified contact on another curve can still establish `Boundary` when a previous curve's threshold was unresolved; without such a contact, the earlier uncertainty prevents an inside/outside result.

After every boundary band is excluded, the existing private `contains_point` machinery determines winding with its refined curve/chord homotopy proof. No display polygon, artificial probe loop, closest-looking geometry repair, anatomy rule or sewing-specific meaning is introduced.

The query point participates in the coordinate precision guard. Projection intermediates are checked before any clamping, preventing an overflowed projection from becoming a false clearance certificate. The full region validation retains its existing bounded phases; the new preparation/proximity/winding phase shares an additional fixed 262,144-visit budget and the same caller depth limit. This is an algorithmic work bound, not a time guarantee or cached spatial-query interface.

## Verification

The initial `cargo test -p tools-frontend-geometry --test boundary_point` run failed on the two missing public symbols before implementation.

The final point suite has **11 passing tests**. Analytical fixtures cover a unit square, a circle (including the exact 3-4-5 radial point), the cubic `x=t, y=3t(1-t)` whose apex is exactly `(1/2,3/4)`, a circular hole and a reversed cubic hole. They distinguish edges/corners, actual material from holes, and inside/outside contact bands.

Failure fixtures include invalid complete topology despite an obvious query, invalid holes/winding, a nonfinite point checked before an empty invalid region, extreme finite query precision, invalid tolerances, a zero-depth unresolved band threshold, and a circle that cannot satisfy the supplied depth budget. The uncertain threshold fixture specifically cannot return qualified `Inside`.

An additional narrow-gap fixture puts the point exactly at the outer classification threshold but half a band width from a hole edge. The known hole contact correctly establishes `Boundary` without treating the unresolved outer threshold as `Inside` or hiding invalid region topology.

Verification commands:

```text
cargo test -p tools-frontend-geometry --test boundary_point
11 passed
cargo test -p tools-frontend-geometry --test boundary_point --test boundary --test correspondence
point suite plus 20 boundary and 7 correspondence tests passed
cargo clippy -p tools-frontend-geometry --all-targets -- -D warnings
passed
```

The combined suite ran before the last additional narrow-gap fixture, with ten point tests; that fixture was subsequently added and the complete eleven-test point suite rerun. No production code changed between those runs. No claim is made here about downstream dart behavior, source migration or fit/production quality.
