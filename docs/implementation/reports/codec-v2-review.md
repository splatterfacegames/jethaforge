# Independent codec-v2 review

Reviewed 2026-09-07. **Accepted after both confirmed findings were repaired and
independently rechecked.** No remaining blocking defect was identified in the
shared codec packet. Initial and repaired evidence are distinguished below.

Coordinator release gate: clean candidate tree `de870058301639bdd631aa27bfdbc09fe5abb60e` passes **319 Rust workspace tests**, **14 TypeScript contract/runtime tests** (one dedicated portability test skipped by the ordinary suite), **3 Python archive tests**, typecheck, and npm clean installation/production build. The complete Rust output is `D:/codex-build/shared-codec-v2-checkpoint-20260907/cargo-verification.log`. This candidate excludes the separate in-progress workers and artifact-store implementations.

Scope: the shared Rust `releases::v2` module and its local projection/preflight
implementation; TypeScript `createCodecV2`; Python `releases.v2.Codec`; the raw
inventory/provenance manifest; and the three language test files. This review
does not certify a future Atelier descriptor archive, application catalog
binding, or a published installation. No implementation files were edited by
the reviewer.

## Confirmed findings

1. **Supplied TypeScript/Python accounting context can disable declared limits.**
   A root containing one child is refused with configured maximum depth 1 and
   the default context, but succeeds when public `initialDepth`/`initial_depth`
   is `-1` or NaN. A valid root containing 100,000 aliases to an empty child
   entails 100,001 table visits: the default context refuses; an initial table
   counter of `-1` or NaN accepts all children. Both failures were reproduced
   through Python's public class and the built TypeScript `createCodecV2`
   export. This is inherited from the mutable current runtime, but copying it
   into a new frozen release would retain the defect. The repaired current and
   unpublished v2 implementations admit only finite, nonnegative integer
   depth/counters within explicit hard bounds, before traversal or mutation.
   The original neutral fixtures now refuse invalid context in both languages;
   independent no-mutation and exact-boundary checks also pass.

2. **Initial source provenance hashes identify checkout bytes instead of the
   named Git revision's blobs.** At source revision
   `d123efbda70477576dd59c83bbf4a7df2b57a56e`, TypeScript projection's raw Git blob
   hashes to `4266f3f8e62763deb2f16a6d512280b1342573043eb614a9d13b90277ef07f3f`,
   whereas the initial manifest lists working-tree hash
   `47f9c411b4375e13915860d71c53aa89e7615337dc78fb032328432a2c1bd82c`.
   Python's raw original module hashes to
   `6e3f2c870bebbabea1a0819616c8ef44325c2d310372a1d1f23b973be1e611b9`,
   versus listed working-tree hash
   `e3b0aaf78565c2a758f5406f49869b4e8b8b3643cf709609e794535baa21f366`.
   LF-normalized text matches, but the omitted newline transformation prevents
   reproducing the declared raw capture directly from its stated provenance.
   The runtime inventory itself matched its listed hashes. The corrected
   manifest identifies actual raw Git blobs, canonical LF normalization, exact
   source replacements and patch text for the context-admission repair, patched
   source hashes, and final relocations. Independent reconstruction from the
   named Git revision now matches the captured runtime files byte for byte.

## Initial independent evidence

Fresh initial gates passed 17 Rust tests, 2 TypeScript tests and 2 Python tests:

```text
cargo test -p tools-frontend-contracts --locked --target-dir D:/codex-build/codec-v2-review/target
npx vitest run tests/codec-v2.test.ts
python tests/codec_v2_test.py
```

The isolated Rust target avoids concurrent shared build/export artifacts. Seven
Rust tests use the actual public `releases::v2::{Codec, DecodeLimits,
DecodeBudget}` export, and TypeScript tests import `createCodecV2` through its
public source index. Independent TypeScript probes additionally use the built
`dist/contracts/index.js` export.

The frozen Rust projection calls its sibling preflight module before the raw
decoder callback. Scalar preflight rejects physically nonfinite optional values
before serde JSON could erase them as null, checks canonical Boolean bytes, and
walks nested vectors/tables with shared checked counters. It validates configured
hard caps and UTF-8/string-byte limits before raw accessor traversal. Rust's
`usize` context and checked additions reject the negative/NaN class by type and
counter overflow by checked arithmetic.

An external public Rust probe passes 14 boundary checks, including exact table,
depth and apparent-byte allowances, one-less refusals, two roots sharing one
meter, supplied counters at `usize::MAX`, and the 100,001-visit neutral fixture.
The small root independently consumes two tables and 30 apparent bytes.

Each of TypeScript and Python passes 19 independently constructed optional scalar
wire cases: Float/Double finite values, positive and negative zero, absent values,
NaN and infinities; canonical and noncanonical physical Boolean values. These
fixtures are constructed with ordinary FlatBuffers builders independently of
the codec's JSON encoder. Each language also passes two descriptor-evolution
controls: a bound old codec retains its copied descriptor after the supplied
metadata is changed, while a newly bound codec rejects the old buffer under an
added required field.

No mutable-current projection/preflight fallback was found in the reviewed
runtime imports. TypeScript imports the FlatBuffers package; Python includes its
own complete class and imports standard-library/FlatBuffers modules, resolving
generated builders through explicitly supplied descriptor namespaces. Rust
imports its frozen sibling preflight and serde JSON. Generated schema metadata
and raw Rust callbacks are supplied binding dependencies; this generic runtime
does not select or archive application catalogs on its own. The separately
frozen common-v1 inspector remains outside this packet's dispatch ownership.

External evidence lives in `D:/codex-build/review-probes/`:

- `codec-v2-provenance.py` checks raw revision/source/capture transformations;
- `codec-v2-validation.py` and `.mjs` reproduce supplied-context failures using
  the same neutral bytes in `codec-v2/`;
- `codec-v2-rust-review.rs` checks Rust public accounting boundaries;
- `codec-v2-scalar-review.py` and `.mjs` check physical scalar admission and
  independent descriptor snapshots.

## Repaired freeze and final verification

The repaired manifest's SHA-256 is
`7d89df1612bc4c6d95ed0c71d0dd626bda3e83b93b61835aba1f00d91f665cdd`.
Its complete runtime inventory is:

| File | SHA-256 |
| --- | --- |
| `crates/tools-frontend-contracts/src/releases/v2/mod.rs` | `86d4ed290e971fe4060ccc343de3558bed0a1e599054b179716a07bef0888c0d` |
| `crates/tools-frontend-contracts/src/releases/v2/preflight.rs` | `04236842fd41e6d792d36fe5b2a4872365739e8d3c497bf9402b14513aa7b68d` |
| `crates/tools-frontend-contracts/src/releases/v2/projection.rs` | `55669289dc5f0d687beb52124874710f44337f55eea68d0a1dc774f024e20dab` |
| `packages/contracts/src/releases/v2.ts` | `74c41cf998acd8697d9f89a3e2039b4c11260a0621bfdfbfd0eb47bc02258622` |
| `packages/contracts/python/tools_frontend_contracts/releases/v2.py` | `664a1690afee006311c656bde607b996afd496c03cbefc6d418f1f71102a0b81` |

Final owned test hashes:

- Rust `tests/frozen_v2.rs`:
  `1ca3aef5596af7f54fd98be2e44e224d301b94a819d13b42a4bc10d319209d44`;
- TypeScript `tests/codec-v2.test.ts`:
  `7f65f2d681ed6c16afe3b21810512700e46b028751e10e23a77528d07145d9c8`;
- Python `tests/codec_v2_test.py`:
  `09d1bc9f42198ae70dd18babf6c002ae85610dc6cdc8c3490f1ffd61f0fc3ce3`.

The three focused commands above were rerun after repair: **17 Rust tests,
3 TypeScript tests and 3 Python tests pass**. The rebuilt public JavaScript API
was independently exercised, not inferred from source-only tests. The 14 Rust
boundary checks and all 42 scalar/descriptor-snapshot checks were rerun and pass.

New external `codec-v2-context-recheck.py` and `.mjs` provide **68 Python and
70 TypeScript checks** across current and frozen APIs. They cover missing
counters; wrong types; negative, fractional, nonfinite and oversized counters;
invalid initial depth; no counter mutation on admission rejection; exact
combined table/apparent-byte allowances; one-less failures; and a valid nonzero
starting depth. At-limit counters remain valid context, but the next traversal
charge correctly fails. The original depth/table-limit reproductions now fail
with explicit context errors, while their valid default-budget controls retain
the original resource-limit behavior.

The provenance checker verifies 12 raw resource/source/v1 hashes, all four
patched-source hashes, and four exact code relocations. It reads source bytes
with `git show`, independently applies each uniquely matched recorded
replacement, and compares the reconstructed captures directly. The manifest now
records the directly used serde JSON version in addition to FlatBuffers runtime
versions, and states that these are resolved package versions at capture.
Supported host-toolchain standard libraries and separately captured generated
application readers remain explicit external dependencies.

All three codec-v1 runtime files match both their existing manifest hashes and
the raw published HEAD blobs. The archive's `releases/** -text` Git attribute
preserves its stored bytes. This packet does not redirect v1 through v2 or a
mutable current implementation.

The shared runtime can now be bound by a separately archived application
descriptor without a mutable-current codec fallback. Actual future catalog
generation, application binding provenance, and installation/publication gates
remain coordinator/application work; this review does not claim those future
artifacts already exist or pass.
