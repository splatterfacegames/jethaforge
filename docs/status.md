# Implementation and validation status

6 September 2026. The initial reusable library is implemented, independently reviewed within the scopes below, and exercised in Atelier's browser and native desktop. Source lives in the private [GitHub repository](https://github.com/jethac/tools-frontend-stack). Atelier records its consumed revision in its npm/Cargo manifests and lockfiles. Distribution is from GitHub source; no npm registry release is claimed.

## Implemented scope and evidence

| Area | Implemented | Evidence and present limits |
| --- | --- | --- |
| React shell, palette, menus and settings | Registered actions/settings, themes, searchable commands, scoped preferences and semantic save callbacks | [Settings/menus report](settings-menus-status.md), [UI review](ui-viewports-review.md); independent final UI/viewport suite passed 45 tests and all seven review findings are resolved |
| Docking and hotbox | Split/tab/float/move/resize, current and named layouts, viewport tap-Space maximize and hold-Space menus, host transfer integration | [Docking report](docking-status.md), [window/docking review](window-docking-review.md); 37 scoped host/docking tests passed, original ownership/persistence reproductions independently resolved |
| 2D and 3D viewports | SVG paths, Three.js meshes, camera controls, picking, selection, resource lifecycle and concave/hole-aware triangulation | [Viewport report](viewports-status.md): 17 tests at its recorded point, including real CPU raycasting; coordinator also verified the actual consumer's successful WebGL path |
| FlatBuffers and generation | Common schemas, app namespace binding, TypeScript/Rust/Python bridges, explicit-width integers, bounded malformed-input validation and evolution support | [Foundations review](foundation-review.md); resolved contract findings include alignment, alias amplification, large defaults and deprecation; full app regeneration/portability gate lives in the consumer |
| Binary HTTP client and pending journal | Bounded reads/errors, namespaced persisted request bytes, verified writes, corruption/admission handling and independent per-operation keys | [Foundations transport follow-up](foundation-review.md#follow-up-http-transport-review) covers transport; coordinator reports 17 passing journal tests, with API in [the journal source](../packages/client/src/journal.ts) |
| Native/browser window host | Real Tauri plugin, binary host protocol, prepared/acknowledged transfers, authoritative ownership, return/close and panel-ID recovery | [Window host report](window-host-status.md), [window/docking review](window-docking-review.md); independent nine-test native registry suite and actual coordinator-run native window checks below |
| Rust geometry | Finite curves, bounds/transforms, polygon validation and arclength correspondence | [Geometry report](geometry-status.md), [foundations review](foundation-review.md): 15 tests plus lint/format checks; no exact-arithmetic, offsets or general topology engine claim |
| Rust durable store | Idempotent receipts, atomic source/history/event metadata, exact immutable blobs and ordered cursors | [Store report](store-status.md), [foundations review](foundation-review.md): 14 integration tests, including child-process races and SQL-trigger rollback; physical power loss and unsupported storage environments are unqualified |
| Installed generator resources | Packaged schemas, generator/bootstrap/reflection inputs, Python bridge/accessors and fixtures with explicit exports | [Adoption resource contract](adoption.md#reuse-protocol-resources-and-authority-primitives); consumer checks must establish deterministic generation and unchanged installed resources |
| Other application migrations | Boundary and adoption guidance | [Adoption](adoption.md); Housecat, Game QA and Megumi have not been migrated |

Combined verification of the initial reviewed library passed `npm run build`, all **105 TypeScript tests**, and `cargo test --workspace --locked` with **39 Rust tests**. A subsequent viewport fix adds two regressions for empty mesh publication and disposal; its 19 viewport tests pass. Consult the linked reports for reproduction details and the timing of fixes. Earlier implementation reports may still describe runtime checks as pending; the coordinator verification below records the subsequent consumer result.

## Consumer runtime verification

The coordinator exercised Atelier on Windows using Playwright and FlaUI/native window handles:

- Browser end-to-end checks passed with a real WebGL canvas, source creation/edit/save/reload, Space maximize/restore and hotbox behavior, and named-layout save/reload.
- Native Tauri main and secondary windows existed as real OS handles. Raw FlatBuffer IPC created and edited the same project; an edit appeared in the other window at revision 3.
- Reloading the native main window excluded the pane owned by its child. Closing the child through the OS returned that pane.
- A Playwright pointer drag released outside the native main viewport created an additional native window containing only the transferred 2D panel.
- Closing the original main OS window left the secondary running with all six panels and the same source. See the [Atelier runtime report](https://github.com/jethac/atelier/blob/main/docs/implementation/reports/runtime.md).

These are actual consumer results reported by the coordinator, separate from library unit tests and the reviewers' independent scopes. They do not establish arbitrary multi-monitor geometry, every OS/window-manager gesture, cross-platform execution or performance targets.

## Additional engine primitives

These additions extend the shell foundation with numerical and storage APIs that can be used independently. The complete document/job workflow has not been connected to an application or native bundle. The coordinator's [package integration report](implementation/reports/package-adoption.md) records the integrated gate separately from individual module reviews.

| Area | Implemented boundary | Qualification and evidence |
| --- | --- | --- |
| Retained catalog dispatch | Exact catalog/kind selection for operation requests and receipts, including frozen historical envelope readers and projection runtimes in Rust, TypeScript and Python | Shared retained-selector tests and archived codec manifests; Atelier's actual changed production aggregate still needs its service replay gate |
| Curve construction primitives | Original-parameter interval lengths/inversion, projection, correspondence bounds, loop/region validation, point classification and directed width-profile offsets | [Curve operations](implementation/reports/curve-ops.md), [boundary validation](implementation/reports/curve-boundary.md), [point classification](implementation/reports/curve-point-classification.md), [offsets](implementation/reports/curve-offset.md); unresolved intersecting offset lobes are retained as candidates, not enumerated valid regions |
| Surface primitives | Finite mesh admission, edge/vertex manifold diagnostics, affine transforms, stable anchors, nearest/ray queries and all source-connected plane contours | [Mesh report](implementation/reports/mesh-surface.md); self-intersection and signed-interior qualification remain unchecked |
| Document decoding | Raster orientation/transparency/pages, PDF native paths and rendering, OCR through verified pinned executable/model files | [Document report](implementation/reports/documents.md); preserves source coordinates and disclosed clipping/layer limitations; document calibration and domain reconstruction belong to later adapters |
| Durable job records | Transactional admission/outbox/Accepted receipt, attempts, cancellation/retry, host epochs, fenced completion and recovery queries | [Store report](implementation/reports/runtime-store.md); OS lock/containment evidence comes from the future supervisor, and streaming artifacts/output descriptor publication remain open |
| Runtime wire facade | 22 generated artifact/job/worker registrations, exact nested descriptor binding, u64 preservation, bounded verification and capability negotiation | [Runtime contract](../schemas/runtime/README.md); session sequence/nonce tracking, process execution and resource authorization are host responsibilities |

`ReceiptStatus::Accepted` is an additive Rust enum case: consumers must handle it explicitly. An Accepted operation receipt is immutable; current execution state is read from the job. Python decoder resources are distributed as source with versioned acquisition metadata, not as a complete packaged desktop Python runtime.

## Remaining shared framework work

The 7 September geometry follow-up adds open-chain containment with native boundary attachments, global cubic arclength error budgeting, and mixed-kind original-parameter endpoint distance bounds. The coordinator's fresh `cargo test --workspace --locked` passes **215 Rust tests**. Both changes have independent reviews: [containment](implementation/reports/curve-chain-containment-review.md) includes 109 external cases, and [length/endpoint bounds](implementation/reports/curve-length-refinement-review.md) includes 95 high-precision oracle cases. These are scoped numerical guarantees; downstream garment dart/component workflows have their own consumer gates. Frontend and protocol sources are unchanged from the preceding package checkpoint.

The [ownership rule](ownership.md) applies to all reusable infrastructure, including capabilities not yet implemented:

- General reconnect/replay orchestration beyond the implemented opaque pending-operation journal, cursor expiry and application catalog-upgrade integration.
- Worker supervision, process containment/cleanup, scheduling, outbox execution, external-effect coordination and resource admission above the durable job/attempt records.
- Complete reusable action/query discovery and CLI/MCP adapters, view-session capability routing, selection context and undo/history interfaces.
- General file/credential/process host capabilities, multi-project window lifecycle, terminal transfer pruning, direct drag redocking into a sibling window, and saved OS window topology/geometry restoration.
- Artifact manifests, dependency/freshness/availability tracking, retention/deletion/garbage collection and qualified backup/migration paths.
- Reusable gizmos/tool sessions, import/export and asset navigation plumbing, diagnostics/profiling, and measured high-volume rendering/streaming paths.
- Broader numerical operations and qualified platform/performance behavior as demanded by consumers.

App-specific engines, solver validation and garment acceptance cases remain Atelier's responsibility. A working workbench or library package does not establish CLO/Marvelous Designer feature completeness.
