# Shared native window host

The native Tauri 2 plugin is implemented in `crates/tools-frontend-host-tauri`. It creates a real `WebviewWindow` using the same bundled `index.html` entrypoint. The frontend adapter is `packages/host`; this is a reusable library, not an Atelier implementation. Application documents remain in the application's project authority.

## Integration

```rust
tauri::Builder::default()
    .plugin(tools_frontend_host_tauri::init())
```

Add this capability permission to the app, for both initial and generated windows:

```json
{
  "identifier": "shared-window-host",
  "windows": ["main", "host-*"],
  "permissions": ["tools-frontend-host:default"]
}
```

```ts
import { createTauriWindowHost } from '@jethac/tools-frontend-stack/host';
import { invoke } from '@tauri-apps/api/core';

const host = await createTauriWindowHost({
  invoke,
  appId: 'atelier',
  projectId: project.id,
  panelIds: registeredPanelIds,
  captureLayout: () => serializeLayout(),
  onError: reportHostError,
});
// Use host.identity.projectId to connect the shared project authority.
// Register ALL application panel definitions, initially showing identity.panelIds.
// Pass host as the shared docking config's windowHost.
// Once the destination's shell and project connection are ready:
await host.acceptPanels();
// An accessible application action may call await host.returnToMain().
// After secondary windows have returned/closed, before switching projects:
await host.endSession(); // Main only; successful release also stops polling.
// On ordinary unmount call host.dispose() to stop frontend polling only.
```

Compatibility note: existing structural implementations of the shared host
interface must include the `endSession(): Promise<void>` member. This is a
source-compatibility revision only; it does not add a native wire command or
change the host protocol.

`WindowHostSession.identity` contains `appId`, `projectId`, `sessionId`, `windowId`, `generation`, `panelIds`, `secondary` and optional captured `layout`. Bootstrap is bound to the invoking native window label; secondary windows cannot invent a project/session. Secondary routes carry `hostWindow` and `hostSession`. Their project identity comes from bootstrap, overriding initial frontend project defaults. `ownedPanelIds` and immediate `subscribeOwnedPanels` deliver complete authoritative ownership, including removals. Pending destination intent is separate from ownership. `persistenceScope` supplies stable app/project/window namespaces. The generated `ownership_revision:ulong` rejects delayed polling and command responses that would restore stale ownership.

The docking interface is `detachPanel(panelId): Promise<void>` plus `subscribeReturnedPanels(listener): unsubscribe`. Detach resolves only after destination `acceptPanels()`. Rejection leaves the source pane mounted. Restoration notifications contain arrays of panel IDs. All panel definitions must stay registered in every shell so transferred or returned IDs can render. `DockWorkspace` mounts content and toolbar components only while this window owns the panel: acknowledged transfer runs their effect cleanup, and return mounts fresh instances. Inactive tabs and maximized-away panels that are still owned remain mounted. Keep document state in the app authority so remounted panels can reconnect to it.

The native IPC command is `plugin:tools-frontend-host|exchange`, taking `{ bytes: number[] }` and returning `number[]`. Only generated `TFWH` FlatBuffers records cross TypeScript/Rust. The host extension uses `schemas/host/window_host.fbs`; run `python schemas/host/generate.py` to regenerate accessors, descriptors and codec projection code through the shared generator. No second JSON request schema is maintained.

## Ownership and recovery

The Rust process owns the registry. Transfer preparation reserves a fresh destination UUID and captures source layout. Creation failure, popup blocking, cancellation, a 15-second authority deadline or the default 10-second frontend timeout leaves source ownership intact. Destination acknowledgements bind window label/generation, app/project/session and transfer participant. Duplicate acknowledgement is idempotent; stale, foreign and cancelled acknowledgements cannot take ownership. A timeout racing a successful acknowledgement resolves to the committed state.

Native destruction returns committed panels to the live source or another window in the same session. Closing before readiness cancels the transfer. The source observes returned IDs through bounded polling (100 ms default). Explicit `returnToMain` returns ownership and destroys the native secondary. No document data is serialized or discarded by these operations.

App-local `tools-frontend-host/panel-recovery.json` records app/project-namespaced panel IDs and source layout intent using a temporary file plus rename. On process restart, registered IDs are unioned with recovered IDs in the main window. Application layout serialization remains application supplied; the captured string is returned as `identity.layout`. Recovery preserves orphan IDs even if that app version cannot render an unknown panel.

`endSession(): Promise<void>` authenticates the complete current main identity, captures optional layout intent, persists recovery before releasing registry ownership, and invalidates the old session ID. The main webview stays open for a fresh bootstrap. Persistence or validation failure leaves the existing session usable. Successful release stops frontend polling; `dispose()` alone remains a local cleanup operation and does not release authority. Apps retain responsibility for flushing documents before release.

If a settled host exchange rejects after release may have committed, call
`endSession()` again on the same session object. The authority retains one
runtime-local receipt for the most recently released complete identity, so an
exact retry returns `ended` without persisting again or affecting a replacement
session. Validation and pre-publication persistence failures remain failures and
retry the live registration; foreign or merely stale identities are never treated
as success. The receipt is replaced by the next successful release and is not
persisted across broker/native-process restart. A never-settling exchange remains
pending: current `state` cannot prove the earlier release will not commit later.

`createBrowserWindowHost(options)` uses same-origin `window.open` and the original opener as a development broker. Requests and readiness acknowledgements still cross the generated binary codec. Popup blocking is explicit, closed children return panels on the next poll, and app/project-namespaced local storage preserves panel recovery IDs. A secondary validates the URL session against its registered bootstrap identity. Browser windows depend on the original opener; if it is gone, reopening the project in a main browser window is required.

## Bounds and limitations

- App/project/panel IDs are nonempty ASCII identifiers matching `[A-Za-z0-9_.:-]`, at most 128 bytes. Pass project IDs, not filesystem paths or URLs.
- Detach requests cannot set external URLs, routes, native labels, titles or geometry. Native geometry is 1100×760 with 480×320 minimum; maximum 32 registered windows, 256 initial panel IDs, 64 KiB captured layout and 128 KiB transport messages.
- The initial Tauri window label is `main`; generated labels are `host-<UUID>`. One project session is supported per initial window. Before switching projects, explicitly return/close all secondary windows, then await main `endSession()` and bootstrap the next project. Release rejects while any secondary registration or pending transfer remains; it never closes children implicitly.
- Browser detach and release both store `{panels, layout?}` together; a blocked popup retains that recovery object, and legacy panel-array recovery remains readable as compatibility input only. Browser adapter tests use an injected window opener; they do not establish browser popup rendering.
- Session disposal stops polling; it does not close windows. App shutdown and document flush policies belong to the app's authority.
- Cross-window drag redocking into a particular target region is not implemented by the host. The shared docking UI owns drag detection, and return/close restores panels to the live source shell.

## Verification evidence (2026-09-06, Windows)

- `cargo test -p tools-frontend-host-tauri --lib`: thirteen registry/native tests passed, including main release, P1/P2 rebootstrap, stale identities, pending/secondary refusal, injected persistence failure and a real filesystem recovery write failure; the real Tauri 2.11.5 plugin, native WebviewWindowBuilder and destruction hook compile on this Windows host.
- `npm test -- packages/host`: nineteen tests passed, including acknowledged transfer, cancellation, timeout, creation failure, complete ownership replacement, delayed poll/concurrent-command ordering, source reload, nested transfer, surviving-window return, browser popup blocking/close, authenticated release, storage failure, recovery across broker restart, and TS → Rust → TS generated-codec round trip.
- `npm run typecheck`: passed at the verification point.

The consuming Atelier app also passed actual native creation, pointer drag-out beyond webview bounds, same-project rendering, main reload, secondary OS close/return and main OS close with ownership inherited by a surviving window. See the [consumer runtime report](https://github.com/jethac/atelier/blob/main/docs/implementation/reports/runtime.md) for exact evidence and limits. Mixed-DPI physical mouse dragging and direct cross-window region redocking remain unverified or unimplemented as described above.

Tauri integration follows the official [plugin development](https://v2.tauri.app/develop/plugins/) and [plugin permissions](https://v2.tauri.app/learn/security/writing-plugin-permissions/) documentation.
