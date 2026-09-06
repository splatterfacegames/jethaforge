# Shared geometry kernel

`crates/tools-frontend-geometry` provides pure, metre-based 2D numerical geometry for shared
tools. It has no Atelier records, serialization, storage, UI, service, or rendering dependency.

Its public API supplies finite `Point2` and `Tolerance`, lines/cubic Beziers/circular arcs,
bounded curve length and flattening, bounds and affine transforms, polygon validation and
area, and tolerance-aware segment intersections. Curve operations include native splitting,
trimming, arc-length inversion, projection and bounded parameterized distance. Boundary
operations validate curve loops/regions, classify points and certify directed-chain containment.
Monotone arc maps and offset candidates preserve source interval correspondence.

Numerical operations reject non-finite and degenerate inputs. Cubic length and flattening return
`GeometryError::NumericalLimit` when the requested bound cannot be met within the declared
subdivision depth. Cubic flattening measures control points against finite chord segments, which
also bounds collinear backtracking curves. Cross-product and polygon-area checks use
dimensionally correct square-metre tolerances derived from their linear tolerances. Predicates
use tolerance-aware IEEE-754 `f64` arithmetic; this crate does not
claim exact-arithmetic robustness for near-coincident or ill-conditioned geometry. Circular arcs
only support similarity transforms because non-uniform scaling produces an ellipse.

`curve_ops::composed_interval_length` measures an original curve over a directed base interval
and directed fractional interval without first rounding the composed endpoints. Its length
enclosure includes nested affine composition and integration error. Line and arc widths remain
factored; cubic derivative restriction precedes bounded global refinement. Requests exceeding
arithmetic, depth or work budgets return an explicit error. This API is for callers retaining
original fractional references; passing already rounded endpoints to `interval_length` cannot
recover lost source information. See the [independent composed-length review](implementation/reports/composed-interval-length-review.md).

Offsets support analytical constant line/arc cases and bounded curved/variable-width candidates,
with explicit collapse, self-intersection and unresolved-topology findings. They do not yet
enumerate resolved lobes of self-intersecting offsets. See [offset scope](implementation/reports/curve-offset.md)
and its independent review. General reparameterization-independent curve congruence also remains
open; a parameterized distance upper bound does not prove geometric noncongruence.

Stitch/cut interpretation, garment entity identity and topology lineage, physical construction
semantics, fit and simulation readiness belong to consuming domain crates. Shared numerical
success alone does not establish those domain claims.
