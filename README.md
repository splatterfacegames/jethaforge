# Tools frontend stack

Reusable workbench infrastructure for game-development and authoring tools. Atelier is the first consumer; Housecat, Game QA and Megumi are prospective consumers with separate migration work.

The selected frontend is **React 19 + TypeScript**, built with Vite and hosted on desktop by **Tauri 2**. **FlatBuffers is the sole schema and binary serialization system** across TypeScript, Rust and Python. Browser hosting uses the same components with an explicit host adapter. Node runs build/development tooling, not the desktop application runtime.

The library owns everything that is not application-specific: workspace interaction, rendering infrastructure, protocol portability, geometry and durable storage. Applications supply their domain records, semantic handlers, editor tools and engines. Atelier owns sewing patterns, garment construction, inclusive alteration, mannequins, fabric/fit workflows and garment baking qualification. See [ownership](docs/ownership.md) for the complete boundary and [status](docs/status.md) for implemented scope and evidence.

## Packages

| Entry | Implemented responsibility |
| --- | --- |
| `@jethac/tools-frontend-stack/ui` | Workspace shell; docked, tabbed and floating panels; saved layouts; Space maximize/hotbox; Cmd/Ctrl+K palette; menus; settings; toolbars; theme tokens |
| `@jethac/tools-frontend-stack/ui/styles.css` | Shared component styles; import explicitly |
| `@jethac/tools-frontend-stack/viewports` | SVG 2D and Three.js 3D viewports, camera controls, picking, selection, resource lifecycle and polygon triangulation |
| `@jethac/tools-frontend-stack/contracts` | Generated common records and descriptor-driven FlatBuffers/JSON projection |
| `@jethac/tools-frontend-stack/runtime-contracts` | Generated artifact, job and worker records with bounded Rust/TypeScript/Python facades |
| `@jethac/tools-frontend-stack/client` | Bounded binary HTTP transport and a namespaced persistent pending-operation journal |
| `@jethac/tools-frontend-stack/host` | Browser and Tauri window sessions, acknowledged panel transfers, ownership snapshots and return notifications |
| Rust `tools-frontend-contracts` | Common generated records, validation and descriptor-driven projection |
| Rust `tools-frontend-host-tauri` | Tauri plugin creating real additional native windows and owning the panel registry |
| Rust `tools-frontend-slint` | Slint version of the application shell (desktop): the same look as `ui`, generated from its tokens, with docking, native windows and wgpu viewports. Own Cargo workspace; see [its README](crates/tools-frontend-slint/README.md) and the [example app](examples/slint-shell/README.md) |
| Rust `tools-frontend-geometry` | Finite curves, bounded curve operations, boundary validation, arclength correspondence and qualified offsets |
| Rust `tools-frontend-mesh` | Surface validation, counted affine/frame operations, stable anchors, BVH queries, plane sections and skinning with explicit bind spaces |
| Rust `tools-frontend-store` | Idempotent operation receipts, immutable snapshots/history/events, artifact blobs and durable job/attempt transitions |
| Packaged document resources | Python raster/PDF decoding and OCR, with a pinned Windows Tesseract acquisition manifest |
| `@jethac/tools-frontend-stack/workers/python` | Python worker SDK entrypoint: bounded FlatBuffer pipes, registered engine callbacks, input grants, candidate outputs, progress and cooperative cancellation |
| Packaged contract resources | Common `.fbs`/metadata, pinned generator, Python bridge/generated accessors and portability fixtures |

## Compose an application

```tsx
import { WorkspaceShell } from '@jethac/tools-frontend-stack/ui';
import '@jethac/tools-frontend-stack/ui/styles.css';

export function Workbench() {
  return (
    <WorkspaceShell
      title="My application"
      panels={applicationPanels}
      actions={applicationActions}
      menus={applicationMenus}
      settings={applicationSettings}
      docking={{ appId: 'my-app', preferenceAdapter, windowHost }}
    />
  );
}
```

The registrations and adapters in this example come from the consuming application. Register each editor as a stable panel ID; mark viewports with `viewport: true` for tap-Space maximization and hold-Space hotbox behavior. Menus, the palette and hotbox resolve the same action callbacks. Callbacks invoke application handlers with explicit targets and revisions. Pass `dockingHints={false}` to `WorkspaceShell` to remove the docking onboarding hint from the layout bar.

For applications with authentication screens or body-portaled dialogs, wrap the
application in `ThemeProvider` from `/ui`. Pass the same `theme` and optional
host-provided CSP `nonce` to both the provider and `WorkspaceShell`. The provider
installs root tokens for pages and portals; each shell may also select its own
theme. No application needs a copied token table or an unrestricted inline-style
policy.

The UI entry also exports `Button`, `ButtonGroup`, `Input`, `Textarea`, `Select`,
`Checkbox`, `Switch`, `Modal`, `ConfirmModal`, `ToastProvider`, `useToast`, and
`toast`. These use shared semantic tokens and the explicitly imported UI CSS.
`toast.show` accepts an optional `dedupeKey`: while a toast carrying that key
is visible, another with the same key replaces it in place and restarts its
duration; an absent or empty key appends as before.
Select uses a native HTML select with a value-based callback; searchable mode
adds a labeled filter input. Option labels are text; the forwarded ref is an
`HTMLSelectElement`.

`SettingsScreen.extensionSections` accepts application-owned category content
with a stable ID, label, and optional search description. Keep persistent drafts
above the selected section, since inactive content unmounts. Extensions own their
domain persistence, including credentials; shared Save/Cancel/Restore defaults
operate only on registered schema fields and never copy extension state into
the preference adapter.

Dragging a panel outside the current window, or choosing **Move to new window**, delegates to the host. Tauri creates a real native window using the application's entrypoint. Ownership transfers only after the destination has connected to the same project authority and acknowledged readiness. Closing or returning the secondary restores its panels to a live window. Layout preferences do not grant panel ownership or copy document state. See [docking](docs/docking-status.md) and [native host integration](docs/window-host-status.md).

A runnable composition of all of the above — six registered panels including two viewports, docking with a preference adapter and default layout, dock commands, one action catalog shared by menus and the palette, registered settings, and the browser and Tauri window hosts — is in [`examples/workbench`](examples/workbench/README.md).

## Data and rendering

```mermaid
flowchart TB
  Person[Person] --> UI[Shared React shell + application editors]
  Agent[Agent / CLI] --> Adapter[Application semantic adapter]
  UI --> Transport[Binary transport / native IPC]
  Transport --> Adapter
  Adapter --> Domain[Application Rust / Python authority]
  Domain --> Store[Shared durable store]
  Domain --> Workers[Application engines and workers]
  Workers --> Viewport[Shared viewports + application scene descriptors]
  Viewport --> UI
```

React presents committed state and controls. Viewports own generic rendering, camera and picking lifecycle outside React's render cycle; applications publish domain-derived geometry. The store receives validated opaque snapshot bytes and typed semantic identities. It does not interpret application documents.

The packaged Python worker SDK runs one registered engine attempt per process.
Resolve `/workers/python` and `/contracts/python` from the installed package, and
put each entrypoint's package-parent directory on the worker's Python import path.
Applications register their generated payload codecs and engine callback with
`tools_frontend_worker.WorkerRegistry`, then call `raise SystemExit(run(registry))`.
Frames, progress and result candidates use the shared runtime FlatBuffer contracts.
The SDK does not supply a process supervisor or commit authoritative job success;
see its [API and verification report](docs/implementation/reports/python-worker-sdk.md).

## Develop and consume

For guarded native handoff, pending writes, menu/palette window commands and
application-defined owner routing, see [editing across native windows](docs/owner-session.md).

```sh
npm ci
npm test
npm run typecheck
npm run build
cargo test --workspace
```

Node 24.15 or newer is the current tooling baseline. Manifests and lockfiles pin the tested dependencies. The root package's `prepare` builds ESM and TypeScript declarations; React is a peer dependency. Consume an immutable Git commit in both npm and Cargo, as described in [adoption](docs/adoption.md). A local link is useful during coordinated development but does not establish a reproducible released dependency.

This is an implemented foundation with scoped tests, independent review and actual Atelier browser/native verification. The consumer checks exercised successful GPU rendering, real native drag-out windows, shared-project edits, reload ownership and OS close/return. The newer numerical, document and job primitives have separate acceptance boundaries in [status](docs/status.md); they do not yet provide an integrated worker host. A complete reconnecting client, process supervisor, general agent adapters and all host capabilities remain open. [Runtime stack](docs/runtime-stack.md) · [Protocol](docs/protocol.md) · [Adoption](docs/adoption.md)
