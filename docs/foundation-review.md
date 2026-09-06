# Shared foundations review — 6 September 2026

Scope: the complete unborn working-tree contents of shared contracts, common schemas, the contract generator and language bridges, geometry and store crates, their tests/status reports, and Atelier's contracts facades/conformance fixtures. UI, viewport and service implementation were excluded. Requirements came from `docs/protocol.md`, `docs/ownership.md`, Atelier's `docs/design/shared-application-framework.md`, the store work order and geometry handoff. Implementation owners are concurrently addressing findings; statuses below distinguish the initial review from verified follow-up.

## Verdict

**Spec: conforms within the implemented foundation scope, with the remaining framework work below explicitly unimplemented.** Common/domain ownership is sound: Atelier supplies domain FlatBuffers and registration metadata, while reusable TS/Python/Rust bridging and opaque durable storage belong to this library. Canonical operation names, required quantity wrappers, explicit field IDs, nested input validation and full-width explicit uint64 values are implemented. This remains an initial foundation, not complete FND-01/FND-02: retained old descriptor/catalog registrations across upgrades, output registrations/action-interface evolution, pending ledgers and broader durable orchestration are not demonstrated by this scoped fixture set. Status documentation should preserve that distinction.

**Quality follow-up: the four original contract findings and both geometry findings are resolved; store primitive passes this scoped review. The additional HTTP transport finding T1 below is also resolved. No material blocker remains in this reviewed scope.** Existing ordinary-path portability tests pass but did not cover these malformed-input and evolution cases. No store atomicity or concurrent identity/revision defect was found within its explicitly documented primitive boundary.

## Material findings

### C1 — P1, resolved: Custom verifiers accept misaligned buffers that Rust and generated vector APIs reject

Initial locations: `packages/contracts/src/projection.ts`, `decodeJson`/`bounds`/`readScalar`/`table` (initial lines 58–88); `packages/contracts/python/tools_frontend_contracts/__init__.py`, nested decoder helpers (initial lines 74–129).

Bounds checking does not enforce FlatBuffers alignment. A valid `Frame` can be made malformed by inserting one byte immediately after its four-byte root offset, moving the rest of the buffer right one byte, and increasing that root offset by one. The TS decoder accepted this buffer and returned the ordinary frame. Calling the generated `Frame.positionsArray()` on the same buffer then threw `start offset of Float32Array should be a multiple of 4`. Rust's generated verifier checks alignment and rejects it. Python has the same missing alignment checks by inspection.

Required correction: validate table/vtable/scalar/offset/vector alignment before traversal, with a shared malformed fixture proving language parity and safe generated vector access. **Resolved in follow-up:** TS/Python now enforce alignment and cumulative apparent-size accounting, respectively; fresh malformed and aliasing reproductions reject as expected.

### C2 — P1, resolved: Aliased strings/vectors bypass the decoder's work budget

Initial locations: the same TS/Python decoder helpers, especially TS `let work=0`, `string`, and vector expansion, and Python `work[0]`, `string`, and vector expansion.

Only table visits are counted. A string vector can repeat forward references to the same long string, so the wire byte limit and per-vector count do not bound decoded work or allocation. A bounded live TS reproduction rewrote the 1,000 `Frame.entity_ids` vector offsets to the same 4,096-character string: a 16,204-byte buffer produced 4,096,000 decoded characters. Scaling the existing allowed counts and buffer sizes permits enormous amplification. Rust already configures a 64 MiB apparent-size verifier limit; TS/Python do not have an equivalent.

Required correction: enforce cumulative apparent-size/work accounting for every traversal, including repeated strings and primitive vectors, before allocating decoded values. Exercise aliasing explicitly with bounded regression fixtures in each decoder. **Resolved in follow-up:** TS/Python now enforce alignment and cumulative apparent-size accounting, respectively; fresh malformed and aliasing reproductions reject as expected.

### C3 — P2, resolved: A legal large uint64 default is rounded in generated TypeScript metadata

Initial locations: `scripts/contracts/generator.py`, `generate_bundle` field metadata emission (initial line 36); `packages/contracts/src/projection.ts`, default handling in `pack` and absent scalar decoding (initial lines 48/74).

The generator emitted `default_integer` as a JSON/TypeScript number. For a legal `ulong` default greater than JavaScript's safe integer range, that loses bits before the codec converts it to `BigInt` or a decimal string. In-memory reproduction with a descriptor default parsed from `18446744073709551615` and omitted `Frame.sequence` returned `"18446744073709552000"`, outside the uint64 range. The existing maximum-uint64 fixture supplies the field explicitly, so it misses this failure.

Required correction: serialize 64-bit default metadata as canonical decimal strings and preserve it through every runtime; add a schema-generated nonzero-default fixture above 2^53. **Resolved in follow-up:** 64-bit defaults are emitted as decimal strings. Fresh TS/Python checks and the generated Rust evolution fixture preserve `9007199254740993` when omitted. The pinned compiler itself loses some unsigned defaults above i64::MAX in BFBS; generated-language/default comparison now rejects that unsupported schema before publishing projection output. Generation is staged, and the failure regression preserves a prior metadata marker. Explicitly supplied uint64 values still support the full range. This is an acceptable documented supported-schema limitation, not silent corruption.

### C4 — P2, resolved: Legal field deprecation breaks generated Rust projection code

Initial locations: `scripts/contracts/generator.py`, field metadata extraction and `generate_rust`'s object-field assignment loop (initial lines 36 and 111–121).

The generator dropped BFBS `deprecated` metadata and emitted `result.<field> = ...` for every field. `flatc` omits deprecated fields from its object API, so marking an existing field deprecated leaves the generated projection referring to a nonexistent Rust member. The TS/Python JSON projections also continued treating that field as active. This contradicts the required append/deprecate evolution path. This finding follows directly from the generator/accessor mismatch; a new schema was not written by this read-only review.

Required correction: retain deprecated slots/IDs in metadata, omit their active JSON/API exposure and Rust assignments, and run a real `flatc --conform` plus generated-build/old-buffer regression. **Resolved in follow-up:** deprecated/optional flags are retained; active JSON and Rust assignments skip deprecated fields. TS explicitly preserves optional zero; Python and Rust generated APIs do likewise. Inspected the conforming v1/v2 fixture and generation driver, and independently ran its generated Rust test plus TS/Python runtime checks. All passed.

### G1 — P1, resolved: Collinear backtracking cubic violates flattening deviation guarantee

Location: `crates/tools-frontend-geometry/src/lib.rs`, `flatten_cubic` and its distance helper (around line 651).

`cubic((0,0),(2,0),(2,0),(1,0)).flatten(0.001,32)` originally returned only the endpoints. Its midpoint is `(1.625,0)`, 0.625 m outside that segment. Distance to the infinite endpoint line was zero and therefore was not a bound on distance to the segment.

The owner changed the flatness calculation to point-to-segment distance and added the failing reproduction as a regression. The revised implementation was inspected and the complete 15-test geometry suite passed independently. **Resolved.**

### G2 — P2, resolved: Segment and polygon predicates mix metre and square-metre tolerances

Location: `crates/tools-frontend-geometry/src/lib.rs`, `segment_intersection`, `point_on_segment`, and `validate_loop`.

With tolerance `(absolute=1e-6, relative=0)`, the parallel segments `(0,0)→(0.001,0)` and `(0,0.0001)→(0.001,0.0001)` originally reported overlap despite being 100 times the positional tolerance apart. Cross products in m² were compared directly to a tolerance in m. Polygon area used the same dimension mismatch, rejecting a valid 1 mm square under a 1 µm tolerance.

The owner scaled cross/area thresholds into m² and parameter thresholds into dimensionless fractions, with regressions for both cases. Revised code was inspected and all 15 geometry tests passed independently. **Resolved.**

## Evidence and limits

- Fresh `cargo test -p tools-frontend-store --locked`: 14 integration tests passed, including real independent connections/processes, replay after later revisions/restart, changed identity/binding/precondition conflict, stale/domain rejected receipts, u64 boundaries, missing/corrupt blobs and SQLite-trigger rollback after source/event statements. The subprocess worker is included in that count.
- Fresh `cargo test -p tools-frontend-geometry --locked` after the fixes: 15 integration tests passed, zero failures.
- Read-only Python run decoded all 21 existing Rust/TS/Python fixture files and compared them with fresh Python encode/decode results: passed. This reuses existing external-language fixture bytes; it is not a fresh three-language regeneration gate.
- Inspected the full conformance driver: it clears old fixture binaries, generates/encodes in each language, then reruns Python and Rust readers after TS output exists. The seven fixture shapes exercise required zero, optional unknown/zero, explicit maximum uint64, a nested operation, a piece and a source snapshot. Rust also tests different FlatBuffer layouts yielding equal typed values, so byte identity is not used as semantic identity at the codec boundary.
- Store identity bytes are supplied by the typed adapter, deliberately opaque to the store; its byte comparison is appropriate to that API. Retained catalog/descriptor binding and replay-before-revision behavior are covered by store tests. Actual old-descriptor replay through a catalog upgrade is not demonstrated by the codec fixtures.
- No physical power-loss, Unix runtime, network filesystem, backup/restore, retention/deletion, authorization, external-effect or job/cancellation claim was inferred from the store suite. These are documented exclusions rather than hidden guarantees.
- No implementation files were edited by this reviewer. Only this report was written; implementation fixes were performed by their assigned owners.


## Follow-up HTTP transport review

Scope added by coordinator: `packages/client/src/transport.ts` and its tests; no host/UI implementation reviewed.

### T1 — P2, resolved: Preserve bounded binary error bodies for the caller's decoder

Location: `packages/client/src/transport.ts`, `BinaryTransportError` and the `!response.ok` branch.

The transport retains JSON errors and HTTP status, but discards a non-JSON error body after reading it. A live 409 response with octet-stream bytes `[0,255,17]` produced an error with only `status`, `problem` and `name`; `problem` was undefined and no raw bytes were available. Its comment says binary/domain errors need the caller's codec, but the caller cannot decode bytes it never receives. This breaks FlatBuffer error interoperability.

Correction: attach the bounded raw response body (and content type) to the error, retaining structured JSON parsing as a convenience, and test an octet-stream 409. **Resolved:** `BinaryTransportError` now retains `responseBytes` and `contentType` for bounded rejected responses. The new binary-409 regression covers the case. A fresh independent Node reproduction confirmed exact bytes `[0,255,17]`, content type and status survive.

Other reviewed behavior: successful request/response bytes are preserved; stream length is checked without relying on Content-Length; advertised oversized bodies are cancelled; malformed/external absolute request paths and redirects are rejected. Before the fix, fresh `npm exec -- vitest run packages/client/src/transport.test.ts` passed four tests. After the fix, the coordinator reported five passing tests; this reviewer inspected the new regression and independently confirmed the binary-error behavior directly. These checks do not establish a general host/authentication policy.

Follow-up independent contract evidence: read-only Node and Python in-memory checks passed for shifted-buffer rejection, >64 MiB aliased string traversal rejection, generated optional absent/zero presence, rejected deprecated JSON input and the exact large default. `cargo test --manifest-path B:/atelier/.tools/contracts-evolution/rust/Cargo.toml --target-dir B:/atelier/target --locked`: the generated evolution test passed. The full regeneration/three-language gate is owned by the implementation coordinator; this reviewer did not rerun it concurrently.
