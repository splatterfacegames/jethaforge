# Shared protocol and agent interface

**FlatBuffers is the sole schema and binary serialization system.** Typed domain/control records use versioned `.fbs` definitions and generated accessors. JSON/HTTP/MCP surfaces project those descriptors and action registrations; they do not maintain a second domain schema. Ordinary UI preferences/layout JSON and database metadata do not constitute another typed wire protocol.

The implemented common records cover resource references, operation requests/receipts/status, structured problems/field errors, change events, artifact references and frames. The host has its own shared `TFWH` FlatBuffers extension for window operations. Complete query/discovery/job/view-session envelopes and adapters remain framework work; the contracts below define their required direction without claiming they already exist.

## Generation and application extension

Common records live in `schemas/common`; each application owns payload schemas and an immutable action catalog. The shared generator emits Rust, TypeScript and Python accessors/object APIs, reflection descriptors and projection metadata from one schema authority. App namespace registration keeps garment, translation or game-test records out of a central union.

The compiler bootstrap pins upstream `flatc` release `v25.12.19-2026-02-06-03fffb2` and verifies the downloaded archive hash. The qualified language runtimes currently use Rust/Python FlatBuffers 25.12.19 and npm FlatBuffers 25.9.23. These intentionally follow tested interoperability rather than an assumption that package version strings must match. Python requirements are in `scripts/contracts/requirements.txt`.

The npm package includes the generator, compiler bootstrap/reflection inputs, common schema/metadata, Python bridge/accessors and fixtures. Applications resolve its resource exports and generate into their own source directories. Set `TOOLS_FRONTEND_CONTRACTS_CACHE` to an app-owned writable cache; do not alter installed dependency resources. The generator stages output before publishing it, so a rejected schema does not partially replace existing generated metadata. See [resource adoption](adoption.md#reuse-protocol-resources-and-authority-primitives).

Registered operation kinds select a typed nested FlatBuffer. `(catalog_revision, kind)` binds an exact payload root/schema/projection descriptor. Keep the original binding with pending requests and receipts across upgrades. The runtime supplies codecs; an application's service owns catalog lookup, domain validation and handler dispatch. Retaining and exercising old registrations across an actual catalog upgrade remains an integration requirement.

## Values and compatibility

- Use finite SI quantities when the domain declares physical measurements. Required numeric wrapper tables distinguish omission from explicit zero. Unknown measurements retain absence.
- Project 64-bit integers to canonical decimal strings in JSON. Preserve all bits in generated binary access and never route sequence/cursor/byte-count values through an unsafe JavaScript number.
- Use explicit field IDs and evolvable tables. Retain deprecated IDs, preserve existing types/defaults and run `flatc --conform` against released schemas. Descriptor metadata retains deprecation and optional presence; active projection APIs omit deprecated fields.
- Verify bounded byte size, alignment, offsets, depth, required fields and cumulative apparent decoded size before traversal. Repeated aliases count against decoded work; nested payloads require their own registered validation. Successful structural verification does not replace domain validation.
- The pinned compiler's reflection output loses some unsigned defaults above `i64::MAX`. Generated-language/default comparison explicitly rejects that unsupported schema before publication. Explicitly supplied `uint64` values still support their full range; a missing value with a silently rounded default is not accepted.

The [foundations review](foundation-review.md) records malformed-alignment, alias-amplification, large-default and deprecation regressions. Compatibility requires both fresh cross-language encoded fixtures and schema/action evolution checks. Equal typed values need not produce identical FlatBuffer layouts.

## Operations, replay and authority

The implemented mutation envelope contains `schema`, `protocol_version`, `operation_id`, `target`, `input_revision`, `kind`, `parameters` and `catalog_revision`. Creation can omit an input revision; edits use the domain's explicit expected revision. Shared dispatch conventions do not decide application semantics.

Users, scripts and agents must reach the same semantic handlers. Preserve operation identity across lost responses and retries. Look up/replay the original outcome before checking a now-stale current revision. Reusing an identity for changed meaning is a conflict. Compare values under the original descriptor, including presence, vector ordering, keyed-collection rules and units; do not use raw builder byte identity as semantic equivalence.

The implemented store receives normalized semantic identity bytes from the typed adapter, plus the original binding and precondition. Its transaction records source revision/history pointer, receipt and ordered event together. Snapshots and derived artifacts are immutable, identified by SHA-256 of the exact stored bytes and verified on retrieval. Source and derived-artifact storage are distinct. Domain validation happens before submission; infrastructure failures are returned for reconciliation. See [store evidence and limits](store-status.md).

The shared HTTP client preserves bounded binary requests/responses and retains rejected bytes and content type in `BinaryTransportError` so the app can decode a FlatBuffer problem. The shared `OperationJournal` persists opaque original request bytes under an app/project namespace before dispatch. It verifies writes, preserves corrupt records for recovery, rejects different bytes under a retained identity, and uses one key per operation to avoid unrelated window writes replacing a pending list. Storage failure or corruption blocks new admission. Remove a pending record only after its terminal outcome is reconciled.

Journal byte equality ensures a retained request is retried unchanged; it does not replace the authority's typed semantic equivalence. Globally unique operation IDs are required because browser storage supplies no cross-window compare-and-swap for two simultaneous claims of the same fresh ID. Reconciliation and automatic reconnect/dispatch policy remain app integration work. Native domain routes remain application bindings using the same codecs.

Jobs must retain actual inputs and distinguish cancellation request, worker termination and successful completion. Late results remain associated with their historical source revision; attaching them to current work requires a separate checked action. The complete shared job/outbox/cancellation machinery is not implemented by the current store primitive.

## Native panel protocol

`schemas/host/window_host.fbs` defines the shared host extension. TypeScript and Rust exchange generated binary `HostMessage` records over the plugin command; array containers at the Tauri invoke boundary carry these bytes rather than a separate hand-maintained JSON command model.

The native authority validates app/project/session/window/generation and transfer participants. Destination readiness commits ownership. Current ownership snapshots carry an authority revision, and clients ignore older responses. Current panel ownership is separate from layout intent and bootstrap destination intent. The app's domain authority remains shared across windows; panel transfer does not serialize or fork the project. [Host API, limits and recovery](window-host-status.md)

## Agent and view-session direction

Action discovery must describe typed inputs/outputs, targets, effects, availability/reasons and preview/history/job capabilities. Agents receive bounded revision-bound context, structured outcomes and artifact references. View-only actions such as focusing a panel or framing geometry route to a live UI session and do not create authored history; headless adapters report missing capabilities explicitly.

The current palette, menus and hotbox resolve one supplied presentation action list. Applications bind those callbacks to their semantic catalog. Automatic discovery, CLI/MCP adapter generation and general view-session routing remain open; neither a palette nor a window host by itself establishes an agent interface. No model provider or embedded chat panel is required by the library.

[Status](status.md) separates implemented protocol/store behavior from these remaining shared clients, adapters and orchestration responsibilities.
