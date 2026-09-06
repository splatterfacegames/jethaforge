# Independent composed overlap review

Disposition: **accepted for the bounded shared helper**. No blocking numerical or
API defect was found. This review does not cover seam policy, restriction/offset
adapters, or later app integration.

## Frozen readset

Read the complete new implementation, all ten integration tests, the proof in
`composed-overlap.md`, and the two-line parent module registration. The reviewer
did not implement this overlap helper. Existing derivative integration and
interval machinery have prior separate reviews; this review independently checks
the new exact endpoint arithmetic and how it feeds that integration.

SHA-256 paths relative to `crates/tools-frontend-geometry`:

- `src/curve_ops/composed_overlap.rs`:
  `0C75F62B79B91559BDE82EF07EEC5EDEF1F46DE823C16FECCECEAF4645E11587`.
- `tests/composed_overlap.rs`:
  `4856C839936F42D290FE13EC71BDA310226B62985D62F96C8CEDA563DF737F52`.

Sibling owners may register their own modules in the parent. Their implementation
and tests were not included in this clearance. The overlap owner changed no
existing numerical helper, manifest or dependency.

## Arithmetic review

Binary64 parameter decoding correctly maps subnormals and normals to unsigned
integer numerators on the `2^-1074` grid. Negative zero is the same numerator as
positive zero; invalid negative/nonfinite/out-of-range inputs reject first.

The convex endpoint form `A*(G-F)+B*F`, with `G=2^1074`, avoids signed products for
reversed bases. Its exact result is at most `G²`, fitting the stated 34 limbs.
The schoolbook multiplication accumulator bound fits `u128`; the final carry
destination for each row has not been occupied by earlier rows. Addition and
subtraction correctly propagate carry/borrow through all limbs, and comparison
starts with the most significant limb. The format and public domain justify the
fixed allocation independently of caller magnitudes.

Endpoint sorting and intersection occur before any float conversion. Positive
width is obtained by exact integer subtraction. Conversion retains at most 53
bits on a grid no finer than the subnormal grid, producing an exact representable
floor and its successor only when discarded bits exist. The exponent and limb
indices remain within their bounds over all valid endpoint/width numerators.
Values below the smallest subnormal get a nonzero enclosure, not an exact-zero
width.

Line and arc certificates multiply their original speed bound by that exact-width
enclosure. Cubics use the original derivative's quadratic blossom at the enclosed
intersection endpoints, multiplied by the separately enclosed exact width. This
retains the true restricted derivative even when rounded endpoints coincide.
The existing bounded global norm integration then supplies the length interval.
Nonnegative lower-bound clipping is valid; final finite checks and the unchanged
requested half-width remain required.

Exactly empty/touching parameter intersections return `(0,0)` only after input
validation. Nonempty constant curves reject. Exact fixed-size arithmetic and one
bounded cubic integration call preserve the stated work limit.

## Fresh verification

Rebuilt the shared crate before compiling external probes, avoiding stale
artifacts from coordinator export checks.

- `cargo test -p tools-frontend-geometry --test composed_overlap --test
  composed_interval --lib`: **10 overlap, 7 composed-length and 4 budget tests
  passed**.
- `cargo clippy -p tools-frontend-geometry --test composed_overlap --test
  composed_interval --lib --no-deps -- -D warnings`: **passed**.

An independently authored generator and Rust public-API harness exercised **3,184
cases**. A separate Python `Fraction` verifier used exact rational values for
every original binary64 input and every returned binary64 estimate/error. It
performed no float rounding when computing endpoint order, intersection width,
or the independent line/arc/polynomial length oracle.

The cases include random mantissas across normal/subnormal exponents, reversed
bases and fractions, swapped operands, exact distinct-base contact and adjacent
gap/overlap variants, full-range borrow near one, `2^-2148` products, near-one
products with low retained bits, and the original distinct-base near-touch
reproduction. Four native fixtures have independent exact rational lengths: a
unit line, an arc with explicit binary radius/sweep and large translated center,
`x=t³`, and a cubic representing `x=3t(1-t)` with interior backtracking.

- **924 empty/touching intersections** returned exact `(0,0)`.
- **2,260 positive intersections** returned finite certificates enclosing the
  exact rational length and satisfying their requested error budget.
- Those positive cases include **132 parameter widths below the smallest
  subnormal**. None returned `(0,0)`.

All 3,184 cases passed; no numerical limits were needed for these independently
selected budgets. The fresh owned suite separately covers invalid domains,
degenerate curves, invalid input before an empty result, insufficient precision
and exhausted subdivision depth. The curved 2D cubic analytical integration
regression also passes in that suite.

Scratch evidence:

- `D:/codex-build/review-probes/composed-overlap-prepare.py`.
- `D:/codex-build/review-probes/composed-overlap-review.{rs,py}`.
- `D:/codex-build/review-probes/composed-overlap-review-{input,output}.txt`.

The rebuilt harness linked
`D:/codex-build/atelier-stack/target/debug/deps/libtools_frontend_geometry-2ac1b3f97c171da7.rlib`.
Frozen source/test hashes were rechecked. No implementation, manifest, schema or
commit was changed by this reviewer. Publication and actual app consumer
qualification remain coordinator gates.
