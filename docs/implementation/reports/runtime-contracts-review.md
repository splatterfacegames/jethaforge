# Independent runtime contracts review

Scope: runtime `.fbs` sources, generation/check scripts, generated catalog/projection wiring, Rust/TypeScript/Python runtime facades and conformance tests, plus the surgical generic codec limit changes. Process lifecycle, authorization, durable job state and framing I/O are later tasks and were not treated as implemented here. No implementation sources were edited by this reviewer.

## Current verdict

Spec and quality verdict: approved for the scoped stateless runtime wire package after the two findings below were repaired. No remaining material defect was identified in this bounded review. The reviewer independently reran `python schemas/runtime/check.py`: exit 0, deterministic regeneration, eight Python tests, six Rust tests, eight TypeScript tests, and a fresh **22-root × 3-encoder × 3-decoder** matrix. Its fixture set must now equal the generated registration set. The initial 10-root coverage gap is closed.

The current schemas use explicit unique field IDs, and the three generated catalogs bind separate artifact/job/worker roots to their actual BFBS digest. The reviewer checked all 22 `(catalog_revision, kind)` pairs for uniqueness and verified each group digest against the descriptor file. Root identifiers are `TFA1` for ArtifactDescriptor, `TFJ1` for JobView and `TFW1` for WorkerFrame. Other message roots are selected by their explicit nested registration, not by guessing from the newest schema. This review does not certify future schema edits: retain the published descriptor and run compatibility gates when evolving these catalogs.

## Concrete findings

1. **Rust accepts nonfinite optional progress by losing presence.** Start with the generated WorkerProgress fixture containing `fraction: 0`; encode it, locate field ID 4 through the table/vtable, and overwrite its eight bytes with IEEE NaN. Python rejects `Expected finite quantity`. A freshly built Rust `runtime_codec().decode_json("WorkerProgress", bytes)` returns `Ok` with the fraction field omitted. Generated Rust serialization converts a present nonfinite floating value to JSON null before the generic transform distinguishes optional absence, thereby bypassing finite progress validation. Infinity and JobProgress have the same conversion path. A related independently reproduced scalar case mutates ArtifactDescriptor field ID 9 (`partial`) from byte 1 to byte 2. Python rejects `Invalid bool`; Rust accepts it as `true`, because its accessor normalizes the invalid byte. The requested repair checks floating fields and canonical Bool bytes while they are still wire values, before JSON serialization, and adds direct/nested NaN, ±Infinity and Bool-byte-2 rejection regressions.

2. **Apparent-byte accounting resets across nested payloads.** Construct a WorkerHello capabilities vector with 4096 offsets aliasing one 10,000-byte string, using the generated builder. Bind that leaf by its exact registration and include it as both WorkerCompleted `result` and `diagnostic`. The complete outer wire is 54,200 bytes; Python accepts it while decoding 81,920,000 logical string bytes across the nested reads. Each individual verifier starts a fresh 64 MiB apparent budget, while semantic traversal counts only the few tables. Additional nested branches amplify work further despite the 1 MiB physical frame cap. String vectors also bypass the facade's per-string policy: a single 65,536-byte capability is accepted. Requested repair: carry one bounded verification context across nested registered payloads, including external descriptor roots, and check vector string limits before expansion. A post-expansion semantic check alone does not prevent the allocation/work.

The independent malformed probe buffers were written only to the external build directory as `runtime_nan_probe.bin`, `runtime_bool_probe.bin` and `runtime_alias_probe.bin`; they are not production fixtures or repository source changes. Both findings are resolved. Generic Rust now performs descriptor-based wire preflight before generated serde accessors; NaN/Infinity and noncanonical Bool bytes cannot be normalized into valid JSON values. All three current codecs thread one table/apparent-byte/depth context through nested payload decoding, including generic OperationRequest expansion. The runtime applies its control-string limits to vector elements before string expansion. External bindings require matching descriptor metadata and receive bounded descriptor verification before their trusted handler runs.

## Other observations and limits

The initial tests exercise `9007199254740993` and full-range u64 values as canonical decimal strings, optional zero versus absence, bad descriptor/correlation/sequence, oversize input, retained additive v1/v2 registrations, and trusted-hello negotiation. The existing generic verifier checks alignment, offsets, required fields, vector lengths and per-buffer apparent size before projection. Runtime facade traversal already shares depth/table counters across nested messages; the missing shared byte accounting is a separate issue.

The schemas and facade separate queued historical attempt epoch zero from positive live worker epochs. Runtime identity, correlation shape and descriptor checks are stateless. Sequence monotonicity, pending reply ownership, actual session/attempt authorization, output integrity and completion authority remain host responsibilities, as the API notes explicitly state.

The fresh adversarial corpus contains nine direct/nested NaN and ±Infinity mutations, Bool byte 2, an oversized vector string, and two aggregate alias cases covering built-in and external payloads. The latter use 40,000 aliases of a 1,000-byte string per leaf, so each individual string passes the control limit while the combined 80,000,000 logical bytes exceed the shared budget. Tests require an apparent-budget error specifically, preventing a string-limit rejection from masking missing aggregate accounting.

Rereview also caught and resolved an overbroad external string restriction: control-field limits must not reject an otherwise valid retained domain payload. All three retained-v2 fixtures now preserve a 2,048-byte note. External domain fields remain subject to the frame/shared budgets and their trusted codec policy. Such handlers must not expand additional unregistered envelopes; the README makes this trust boundary explicit.

Additional reviewer checks passed: `cargo test -p tools-frontend-contracts` (10 tests, including seven new preflight tests) and TypeScript generic projection/catalog targets (four tests). Rust custom limits are validated against the baseline hard maxima before traversal. Schema/BFBS bytes were unchanged by these repairs; process lifecycle and final host integration remain outside this verdict.

## Final reviewed SHA256 values


- crates/tools-frontend-contracts/src/preflight.rs: 04236842FD41E6D792D36FE5B2A4872365739E8D3C497BF9402B14513AA7B68D
- crates/tools-frontend-contracts/src/projection.rs: 6C8E69ADFE1A825AF4D2C12F38506771255651F2447B102D74146E53459CFED4
- packages/contracts/src/projection.ts: 47F9C411B4375E13915860D71C53AA89E7615337DC78FB032328432A2C1BD82C
- packages/contracts/python/tools_frontend_contracts/__init__.py: E3B0AAF78565C2A758F5406F49869B4E8B8B3643CF709609E794535BAA21F366
- crates/tools-frontend-runtime-contracts/src/validation.rs: ACDC8D3A939F48E32EB205938207DB0A0A6F58901CA06B7416CCE8369F786368
- packages/runtime-contracts/src/index.ts: B2E002DB607ABE2C57478B2FE70B54DA10D7E99F64C0DC670D2E31DA15107314
- packages/workers/python/tools_frontend_worker/generated/codec.py: 397EEDD4AF94CC9449F0E0D01B1F19A981294B4F03DFA3BFEABD626CEC975EFC
- schemas/runtime/check.py: 34B40BAADAA1F1F28D0CAFD0863BD8B0BAD1A3DC3012083232633F23CD10DDF1
