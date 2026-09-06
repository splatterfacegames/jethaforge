# Independent open-chain containment review

Reviewed on 2026-09-07. No implementation or test files were edited by the reviewer. The reviewed API is `boundary::validate_curve_chain_in_region` and its existing parent predicates. No blocking defect was found in this bounded review.

## Frozen scope

Hashes were verified before probing and again after the independent test run:

| File | SHA-256 |
| --- | --- |
| `src/boundary/containment.rs` | `DD14D0ABC9135DE9920DC4DE380A0684F1CF87A71CB398ED4C518D4316D4C35C` |
| `tests/containment.rs` | `E0829EC4F05318ED137C21987A3304A6D9D680A02DE0A7300FB26C2254DD100A` |
| `src/boundary.rs` | `2CA6C1F978603877667E7D1C50691A1127C747BE79C008447F4CED1362985DB0` |

All paths in this table are under `crates/tools-frontend-geometry/`. Curve operations were being refined separately; this review does not approve those concurrent edits or their arclength certificates.

## Findings and reasoning

The helper validates the entire outer/holes region before qualifying a chain, checks authored continuity using the coordinate guard, and rejects a closed or degenerate overall chain. An unrelated invalid hole cannot be ignored just because the chain is distant from it.

Endpoint inversion checks native evaluated points, rather than granting attachment from a projection value or from the caller's positional band. Both incidence discovery and the subsequent pair exception use the coordinate-roundoff guard. Only the two overall chain endpoints receive that exception; authored intermediate joins and subdivision endpoints do not. Boundary spans are split at potential incidence, and multiple incidences on one pair cause further splitting before a single-endpoint pair proof is attempted.

The incident hull/cone proof and nonincident clearance predicate are inherited from the independently reviewed loop validator. A conservative refusal remains possible for tangential attachment or inadequate separation. Endpoint equivalence is a floating-point convention: a discrepancy within the coordinate guard may be treated as incidence, with the parent predicate confining possible overlap to its junction neighborhood. Approval is conditional on that documented convention; this is not a proof of exact endpoint equality or exact-arithmetic containment of every represented point.

After pairwise boundary separation, the connected chain's interior belongs to one material component, so a single native interior witness suffices for outer/hole winding classification. This reasoning depends on the preceding full pair proof; the midpoint is not being used as a sampled substitute for detecting crossings. Chain self-intersections wholly in material remain allowed by the explicit contract.

Finite/depth/work failures remain errors. Region work is bounded independently; preparation, attachment inversion, pair refinement, and final winding share the additional 262,144-visit budget. Scalar incidence inversion has a fixed 64-iteration cap. No display-polygon certificate, source snapping, or silent whole-band incidence fallback was found.

## Independent execution

The standard Cargo containment test command initially waited on another process's shared build-directory lock. To avoid either changing target configuration or linking an old artifact, the reviewer compiled the dependency-free geometry crate directly from current source into an external `D:/codex-build` rlib, then compiled and ran the frozen containment test harness against that exact library. The direct test harness passed all 20 containment tests in 0.17 seconds. The queued `cargo test -p tools-frontend-geometry --test containment` subsequently completed with exit 0 and all 20 tests passing in 0.13 seconds after its build wait.

An initial attempt to select the newest cached Cargo rlib failed to resolve the new API; it was not used for any result below. All reported probes use the fresh direct source build.

External probe source: `D:/codex-build/review-containment-probe.rs`.

The independent probe executable passed **34 positive and 75 rejection cases** (109 total). These included:

- interior lines, physical-edge endpoints, and corner-to-corner chains under origin/scale combinations from 0 through `1e10` and sizes from 0.01 through 100, excluding combinations where the chosen tolerance would consume the region;
- endpoint distances on both sides of a boundary, beyond coordinate equivalence but inside the positional band; these did not acquire attachment permission;
- outside endpoint crossings, outside cubic arches with attached endpoints, and interior-endpoint cubics whose exact polynomial midpoint exits the region;
- narrow rectangular holes with half-widths `1e-5`, `1e-4`, and `0.01`, distinguishing crossing rejection from a valid physical hole-edge endpoint;
- a concave notch leaving a `0.0001`-wide material passage, rejecting the shortcut across the notch while accepting the actual passage;
- `1e10` translated coordinates with an unachievably tight `1e-8` positional request, which refused instead of issuing a false certificate.

The frozen 20-test harness additionally covers rotated congruent cubic dart legs, native circular/cubic incidence, arc chains, source reversal, boundary overlap, internal-join contact, chain self-crossings, invalid full-region topology, and empty/disconnected/closed/depth/size cases.

## Disposition

Qualified approval for this additive containment helper under its documented conservative floating-point and endpoint-equivalence contract. No repair request was issued. This review does not establish chain simplicity, exact tangential-contact completeness, manufacturing validity, or the correctness of separate concurrent geometry changes.
