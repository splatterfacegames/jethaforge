# Shared geometry kernel

`crates/tools-frontend-geometry` provides pure, metre-based 2D numerical geometry for shared
tools. It has no Atelier records, serialization, storage, UI, service, or rendering dependency.

Its public API supplies finite `Point2` and `Tolerance`, lines/cubic Beziers/circular arcs,
adaptive curve length and flattening, bounds and affine transforms, polygon validation and
area, tolerance-aware segment intersections, and directed/eased scalar seam-arclength
correspondence.

Numerical operations reject non-finite and degenerate inputs. Cubic length and flattening return
`GeometryError::NumericalLimit` when the requested bound cannot be met within the declared
subdivision depth. Cubic flattening measures control points against finite chord segments, which
also bounds collinear backtracking curves. Cross-product and polygon-area checks use
dimensionally correct square-metre tolerances derived from their linear tolerances. Predicates
use tolerance-aware IEEE-754 `f64` arithmetic; this crate does not
claim exact-arithmetic robustness for near-coincident or ill-conditioned geometry. Circular arcs
only support similarity transforms because non-uniform scaling produces an ellipse.

The crate intentionally does not supply offsets, curve projection/splitting, stitch/cut
construction semantics, or topology correspondence. Consumers that require those capabilities
must provide them in a higher-level domain crate.
