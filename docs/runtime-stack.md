# Frontend runtime stack

Decision baseline: 6 September 2026. React/TypeScript and Tauri 2 are selected for Atelier. Other applications adopt the library through explicit migration work; creating this repository does not replace their frontends.

## Runtime and ownership

| Layer | Implemented baseline | Boundary |
| --- | --- | --- |
| UI | React 19, TypeScript, semantic CSS tokens | Shared controls and workspace mechanics; app-defined views, actions and settings |
| Build/development | Vite, Node 24.15+, npm | ESM bundles and declarations; Node is not the Tauri application runtime |
| Desktop windows | Tauri 2 platform webview and shared Rust plugin | Native window lifecycle and panel ownership; app supplies project authority and document shutdown policy |
| Browser windows | Same-origin browser host adapter | Explicit popup/return handling; the original opener brokers the session |
| 3D viewport | Shared Three.js renderer and OrbitControls | Camera, buffers, helpers, picking and disposal; app supplies meshes and editor tools |
| 2D viewport | Shared SVG renderer and coordinate/picking helpers | Pan, zoom, selection and pointer callbacks; app supplies paths and semantic edits |
| Typed protocol | FlatBuffers `.fbs`, generated accessors, `.bfbs` reflection | Shared control and projection runtime; application-owned payload schemas/catalogs |
| Transport and pending requests | Shared binary HTTP client, persistent operation journal and native window protocol | App binds domain routes/native commands and reconciles terminal outcomes; general reconnect orchestration remains open |
| Authority | Application Rust/Python services using shared store/geometry | Domain validation and execution; no mandatory central process or universal domain document |
| Persistence | Shared SQLite and immutable source/artifact blob primitive | App selects its store root and supplies validated source bytes, bindings and semantic identity |

Tauri's Rust host grants native capabilities to frontend JavaScript running in the platform webview. Rust/Python engines remain native processes or libraries; their scheduling and supervision are separate from the UI runtime. The reusable worker/job framework and general filesystem/credential interfaces are planned responsibilities, not completed host features.

The current manifests pin React 19.2.8, Three.js 0.185.1 and their accompanying build/test dependencies. FlatBuffers compiler/runtime versions are a separately qualified set; equal version strings are not the compatibility test. Use the repository lockfiles and [protocol checks](protocol.md).

## Workspace interaction

Applications register panels and a default workspace layout. Atelier's preset puts 3D and 2D editors side by side with familiar authoring docks; shared components remain independent of garment vocabulary. Housecat is the visual reference for density, typography, blue accents and light/dark themes.

Panels can move into split groups, tabs or floating groups inside the workspace. Split and floating geometry have pointer and keyboard controls. Current and named layouts persist through a preference adapter, scoped to application, project/workspace, window and version. Layout validation handles unknown registrations and changed display geometry. Stable keyed panel hosts preserve mounted editor state while rearranging a live workspace.

Tap unmodified Space over or focused inside a viewport to maximize/restore it. Hold Space for 250 ms by default to open a pointer-positioned hotbox using the menu/action registrations. Its delay is configurable. Editable fields, IME composition, repeated key events and modal/menu interactions do not trigger viewport Space behavior. Cmd/Ctrl+K opens the shared palette. The same action callbacks serve menus, palette and hotbox; application adapters bind them to semantic operations.

Settings registrations describe fields, scopes and validation. Device/operator preferences use an injected adapter. Project/document changes invoke the app's semantic save callback. Settings drafts and appearance previews are presentation state until accepted. Application history is not stored in layout or preference JSON.

## Additional native windows

The shared Tauri plugin opens the same application entrypoint in a real additional `WebviewWindow`. Bootstrap provides the authoritative project/session/window identity. Every window registers all available panel definitions; the host's current `ownedPanelIds` determines which ones are available locally. Ownership snapshots include a monotonically ordered authority revision so delayed polling cannot resurrect a transferred pane.

The destination connects to the same application authority and mounts its shell before calling `acceptPanels()`. Until acknowledgement, source ownership remains intact. Failure or cancellation retains the source pane; close/return restores ownership to a live window. Docking uses host persistence scope to keep independent windows' layouts separate. See [the complete host contract](window-host-status.md).

Saved inner-workspace layouts and recovered panel IDs are implemented. Recreating an entire OS window topology/geometry on restart and dragging directly into a sibling window's precise dock region remain open. Browser popups use the original opener as broker and require it to stay alive.

Atelier integration exercised actual Windows native handles, secondary creation by an outside-window pointer release, shared-project edits, main-window reload excluding child-owned panels, and OS close returning the panel. These are coordinator-run consumer checks in addition to the independent host/docking review. [Status](status.md) records their scope.

## Rendering and data flow

React reconciliation does not own every frame. The 3D controller renders through `requestAnimationFrame`, observes container size and disposes owned resources; 2D camera/tool helpers operate on explicit world coordinates. Selection callbacks carry entity identity and the presented revision, allowing the app to reject stale edits.

Current 3D mesh publication validates and copies buffers, replacing the scene snapshot atomically. Current 2D paths use SVG and CPU picking. These implementations are appropriate foundations for interactive editors; no million-point, high-frequency streaming or GPU memory/performance claim has been established. Shared-memory channels, transfer fences and buffer-pool generations are future measured integrations. A FlatBuffer accessor alone does not imply zero-copy GPU-to-webview delivery.

## Release and verification

Shared packages cannot import an app's domain records. Headless consumers can use `/contracts`, `/client` and Rust crates without UI imports. Pin the library's exact Git commit in npm and Cargo, retain schema/catalog compatibility metadata, and test the installed package outside its source checkout.

Use Vitest/Testing Library for interactions, Rust tests for authority primitives, and freshly encoded cross-language fixtures for portability. Actual browser/GPU and native window behavior require consumer execution. Protocol evolution, operation replay, stale revisions, focus/IME, display resizing and close/reload recovery need explicit fixtures; solver performance remains application-specific. [Status](status.md) links the actual evidence and open integration gates.
