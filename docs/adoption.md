# Adoption and app boundaries

Atelier is the first consumer. Applications depend on shared packages and crates; they do not copy reusable implementation into their own source trees. A shared backend language, database, process or monorepo is not required.

| App | Inspected existing stack | Adoption path |
| --- | --- | --- |
| Atelier | New React/TypeScript/Tauri implementation | Consume shared shell, viewports, contracts, transport, native windows, geometry and store; retain garment-specific models, editors and engines |
| Housecat | React/TypeScript, Tauri, Rust services, SQLite, CLI/MCP | Reconcile visual tokens and adopt shared controls while retaining translation behavior |
| Game QA | Leptos/WASM, Axum/Tokio, SQLite | Adopt protocol/recovery boundaries first; a React migration must explicitly update its no-Node policy and coordinate with studio/plugin work |
| Megumi | Python/FastAPI, browser ES modules, Three.js | Adapt document identity/revisions and artifacts, then adopt shared viewport lifecycle and UI through a deliberate migration |

The existing-app findings come from source inspection on 6 September 2026. Their migrations have not been performed by this library work.

## Pin the dependency

The source repository is [jethac/tools-frontend-stack](https://github.com/jethac/tools-frontend-stack). GitHub publication and Atelier's final dependency pin are tracked in [status](status.md). Replace `FULL_COMMIT_SHA` below with the same reviewed 40-character commit in both ecosystems; it is a placeholder, not a published release identifier.

```json
{
  "dependencies": {
    "@jethac/tools-frontend-stack": "git+https://github.com/jethac/tools-frontend-stack.git#FULL_COMMIT_SHA",
    "react": "19.2.8",
    "react-dom": "19.2.8"
  }
}
```

```toml
[dependencies]
tools-frontend-contracts = { git = "https://github.com/jethac/tools-frontend-stack.git", rev = "FULL_COMMIT_SHA" }
tools-frontend-host-tauri = { git = "https://github.com/jethac/tools-frontend-stack.git", rev = "FULL_COMMIT_SHA" }
tools-frontend-geometry = { git = "https://github.com/jethac/tools-frontend-stack.git", rev = "FULL_COMMIT_SHA" }
tools-frontend-store = { git = "https://github.com/jethac/tools-frontend-stack.git", rev = "FULL_COMMIT_SHA" }
```

Include only the crates the app needs. Commit the consumer's npm and Cargo lockfiles. Git access must already permit reading the repository. The npm Git dependency runs `prepare` to build its ESM/declaration outputs, using the package's Node tooling baseline. A local `file:` dependency is useful during coordinated changes; verify a pinned installed dependency before release.

## Register the workbench

```tsx
import { WorkspaceShell } from '@jethac/tools-frontend-stack/ui';
import '@jethac/tools-frontend-stack/ui/styles.css';

<WorkspaceShell
  title="My application"
  panels={panels}
  actions={actions}
  menus={menus}
  settings={settings}
  docking={{ appId: 'my-app', preferenceAdapter, windowHost: host }}
  onDockLayoutChange={layout => { currentLayout.current = layout; }}
/>
```

`panels`, `actions`, `menus`, `settings`, `preferenceAdapter`, `host` and `currentLayout` are application registrations/state in this example. Stable panel IDs distinguish editor instances. Mark a viewport panel with `viewport: true`. Supply `docking.defaultLayout` for an application preset. The legacy six named shell slots also remain available. See [docking](docking-status.md), [settings/menus](settings-menus-status.md) and [viewport descriptors](viewports-status.md) for the actual types.

The host must give `WorkspaceShell` a definite size, for example `html, body, #root { height: 100%; margin: 0; }` as in `examples/workbench/index.html`. Do not mount it inside a shrink-to-fit box: a row flex item without `flex-basis`/`width`, `inline-block`, a float, `position: absolute` without insets, or a flex/grid item centred with `place-items`. The dock measures its surface and lays panels out to fill it; a host that sizes the shell by content leaves the dock at 1200×720 and it cannot follow window growth.

Menus and palette share `ActionPresentation` callbacks. An app callback captures explicit targets and expected revisions and invokes its semantic service; the shared UI does not synthesize domain commands from the DOM. Registered settings use the shared preference adapter for device/operator scope and the app's `onSave` handler for project/document scope.

## Bootstrap native windows

Install the shared plugin in the application's Tauri builder:

```rust
tauri::Builder::default()
    .plugin(tools_frontend_host_tauri::init())
```

The app capability must permit the plugin for both initial and generated windows:

```json
{
  "identifier": "shared-window-host",
  "windows": ["main", "host-*"],
  "permissions": ["tools-frontend-host:default"]
}
```

Create the frontend session using the same application entrypoint in every window:

```ts
import { invoke } from '@tauri-apps/api/core';
import { createTauriWindowHost } from '@jethac/tools-frontend-stack/host';

const host = await createTauriWindowHost({
  invoke,
  appId: 'my-app',
  projectId: initialProjectId,
  panelIds: allRegisteredPanelIds,
  captureLayout: () => JSON.stringify(currentLayout.current),
  onError: reportHostError,
});
```

Connect to `host.identity.projectId`, including in secondary windows. Keep **all** panel definitions registered and pass the host to docking; `ownedPanelIds` and `subscribeOwnedPanels` provide authoritative visibility, including empty ownership before a destination is ready. `identity.panelIds` describes bootstrap intent and is not a replacement for current ownership.

After the destination's shell and project connection are ready, call `await host.acceptPanels()`. The source hides a transferred pane only after this acknowledgement. `host.returnToMain()` provides an explicit return action; native close also returns committed panels to a live window. Call `host.dispose()` when the frontend session ends to stop polling. The application must synchronize project state across windows through its existing authority; the host transfers panel ownership, not source documents.

Browser development can use `createBrowserWindowHost` with the same options and lifecycle. Its same-origin popup broker depends on the original opener. Native IDs, limits, restart recovery and unsupported transfer paths are documented in [window host status](window-host-status.md).

## Reuse protocol resources and authority primitives

Use `/contracts` for common generated records and the descriptor codec. Apps own their `.fbs` payloads and immutable catalogs. The npm package also includes generator/Python resources that an application can resolve through these exports:

| Export | Resource |
| --- | --- |
| `/contracts/generator` | Python `generate_bundle` implementation and its adjacent pinned bootstrap/reflection resources |
| `/contracts/schema` | Common `control.fbs` include |
| `/contracts/metadata` | Common projection metadata for external namespace binding |
| `/contracts/python` | Python codec module; its containing Python resource tree includes common generated accessors |
| `/contracts/fixtures/*` | Packaged portability/evolution fixture resources |

These exports are file resources, not JavaScript modules to execute. Resolve their locations with Node's package resolver, then pass them to the app's generation/check scripts. Write generated outputs only into the consuming app. Install the pinned Python requirement from `scripts/contracts/requirements.txt`; set `TOOLS_FRONTEND_CONTRACTS_CACHE` to a writable app-owned cache when invoking the compiler bootstrap from an installed dependency. Do not rewrite installed resources or depend on an adjacent source checkout. See [protocol](protocol.md).

`createHttpBinaryTransport` from `/client` returns bounded binary responses and retains rejected binary bodies for the app's codec. `OperationJournal` from the same entry stores opaque pending request bytes under an app/project namespace. Persist and verify a request with `put(operationId, bytes)` before dispatch; recover with `list()`/`read()` and remove only after reconciling a terminal outcome. A storage failure or corrupt retained record blocks new admission. The app supplies globally unique operation IDs and keeps the original bytes/identity through uncertain outcomes. Native domain commands remain app-specific bindings; the shared host's native protocol covers window operations.

The journal accepts an injected `JournalStorage` or browser local storage. Each operation has its own key, so independent windows do not replace one another's whole pending list. It is not a cross-window dispatch lock: browser storage has no compare-and-swap for simultaneous claims of the same fresh identity. The app still owns reconciliation, while a general reconnecting client remains open.

The shared Rust store receives an explicit storage root, validated opaque snapshots, immutable catalog/descriptor binding and a normalized typed semantic identity. Applications validate meaning before committing; infrastructure errors require reconciliation. The geometry crate supplies generic numerical primitives, with garment or other domain constraints layered above it. See [store](store-status.md) and [geometry](geometry-status.md).

## Additional engine resources

The garment-kernel increment adds `/runtime-contracts`, `/runtime-contracts/metadata` and `/runtime-contracts/python`. The JavaScript entry exports `runtimeCodec` and `createRuntimeCodec`; Rust uses `tools-frontend-runtime-contracts::runtime_codec`. The metadata and Python exports resolve to files. Add the containing `packages/workers/python` directory and the existing `packages/contracts/python` directory to the worker's Python import path. The Python facade is `tools_frontend_worker.generated.codec.runtime_codec`. Use its bounded codec before dispatching untrusted runtime bytes; generated accessors alone are not an admission boundary. See [runtime contracts](../schemas/runtime/README.md) for exact descriptor registration and session obligations.

`/workers/python` locates the `tools_frontend_worker` SDK entrypoint. Use the same worker/common Python import paths and pinned Python FlatBuffers requirement described above. Register an exact executor binding, generated parameter/result codecs and trusted callback with `WorkerRegistry`, then invoke `raise SystemExit(run(registry))` in the worker process. The SDK supplies bounded binary pipes, input grants, private output candidates, progress and cooperative cancellation. It does not launch or contain workers, verify final output artifacts or commit authoritative job success; those remain host responsibilities. See the [SDK API and verification](implementation/reports/python-worker-sdk.md).

`/documents/python` locates the `tools_frontend_documents` source package. Add its parent directory to the Python import path. Import raster functions from `.raster`, PDF functions from `.pdf` and OCR functions from `.ocr`; these numerical APIs return internal Python records. An application's worker adapter converts those results through its FlatBuffers contract. `/documents/runtime-manifest` records Python package versions and the pinned Windows OCR acquisition inventory; `/documents/bootstrap` resolves the acquisition script. Native runtime packaging and a fully locked Python environment remain separate integration tasks. Follow the actual acquisition and verification commands in the [document report](implementation/reports/documents.md).

Rust consumers may additionally select `tools-frontend-mesh` and `tools-frontend-runtime-contracts` at the same Git revision as their other shared crates. Mesh transforms and validation expose counted variants so sequential consumers can subtract actual work from one total budget. Use validation reports to determine supported operations: open meshes can be inspected, while unchecked self-intersections do not establish collision-interior validity. Offset findings likewise require resolution before an application accepts a valid derived boundary.

The Store's job API persists admission and attempt state, but applications still need a supervisor and runtime adapter. Match `ReceiptStatus::Accepted` explicitly, retain its original receipt bytes, and query the job for current status. Hold the documented OS host lock before opening an execution epoch; a database fence does not prove process-tree cleanup. Artifact IDs/namespace authorization and output publication require their owning adapter. These interfaces are documented in the [runtime store report](implementation/reports/runtime-store.md).

## Consumer acceptance gate

1. Install one pinned library commit in npm and Cargo and build outside the library checkout.
2. Regenerate app contracts deterministically without modifying dependency resources; run schema evolution and fresh TypeScript/Rust/Python portability checks.
3. Bind real source documents to both viewport components; verify edits, revision-bound selection and reload through the authority.
4. Exercise menus, palette, settings, docking, saved layouts, focus/IME and tap/hold Space in the actual app.
5. Create a real native secondary; verify readiness, shared-project updates, source reload, ownership isolation and close/return behavior.
6. Prove lost-response replay, changed-request identity conflict and stale-revision rejection through the app's semantic entrypoints. Add job/agent acceptance cases as those features are implemented.

The shared ownership boundary is broader than today's implementation. Remaining durable client, worker/job, agent and general host work is recorded in [status](status.md).
