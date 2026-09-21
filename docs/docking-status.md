# Shared workspace docking and hotbox

`WorkspaceShell` now uses the shared `DockWorkspace` for its six existing named slots. Apps can instead supply `panels` registrations. The shell still owns menus, the command palette, settings, header tools and status. No application document or history data is written with layouts.

## Consumer registration

```tsx
<WorkspaceShell
  library={library}
  view3d={view3d}
  view2d={view2d}
  objects={objects}
  inspector={inspector}
  bottom={bottom}
  actions={actions}
  menus={menus}
  docking={{
    appId: "my-app",
    version: 1,
    preferenceAdapter,
    hotboxDelayMs: 250,
    windowHost, // optional native/browser host from the shared host package
  }}
  onDockLayoutChange={layout => { currentLayout.current = layout; }}
/>
```

`DockPanel` has `id`, `title`, `content`, optional `toolbar`, `viewport`, `minWidth`, and `minHeight`. Providing `panels` replaces the named-slot registrations. Stable slot IDs are `library`, `view-3d`, `view-2d`, `objects`, `inspector`, and `bottom`; the two view IDs are explicitly registered as viewports. General panel registrations need `viewport: true` to receive Space behavior. `docking.defaultLayout` accepts a `DockLayout` preset. `initialLayout` and `onLayoutChange` remain supported for legacy named-slot dimensions; the general tree callback is `onDockLayoutChange`.

### Reveal a panel from a command

Pass `docking.panelActivation` to reveal and focus a registered panel in its current tab group, including floating groups:

```tsx
const [panelActivation, setPanelActivation] = useState<DockPanelActivationRequest>();
const revealQA = () => setPanelActivation(previous => ({
  panelId: "qa",
  requestId: Number(previous?.requestId ?? 0) + 1,
}));

<WorkspaceShell panels={panels} docking={{ appId: "my-app", panelActivation }} />
```

Import `DockPanelActivationRequest` from `@jethac/tools-frontend-stack/ui`. Each changed `panelId`/`requestId` pair requests activation once; use a new string or number token to repeat a command for the same panel. An unchanged request leaves subsequent user tab selection and focus alone. Activation preserves splits, tab membership, floating geometry, and mounted content, and exits maximization so the requested panel can be shown. Focus moves to the accessible panel article after it becomes visible.

Requests wait for the current saved-layout read and the first authoritative ownership snapshot, then apply to that restored layout. Each pending request is bounded by the initialization generation and persistence/registration scope; a workspace or current-load transition consumes it without replay. Only the latest pending request is applied. Unknown or currently unowned targets (including pending secondary-window panels) are discarded without transfer or later replay; issue a new request after ownership is acknowledged. Native-window routing remains the application's responsibility.

`panelActivation` and `DockCommand` remain separate public channels. If a convenience activation is pending at the same time as a `DockCommand` activation or reset, the result-bearing `DockCommand` wins and the convenience request does not move focus. An unchanged, already-handled command does not suppress a later changed convenience request.

## Implemented interaction

Each owned panel's content has an independent React error boundary. A render failure shows “Panel unavailable” and a “Retry panel” button in that panel; other panels and their mounted content remain intact. Retry remounts only the failed content, preserving application-owned state outside that subtree. Ordinary workspace rerenders do not retry failures. The console records the panel ID, error, and React component stack. Unowned panel content remains unmounted. Errors in event handlers, asynchronous tasks, and panel toolbars are outside this content boundary.

- Drag headers or tabs onto another dock group. Center creates tabs; edges create horizontal/vertical splits. A visible target and shaded preview describe the drop. Dragging away from groups floats the panel inside the workspace.
- Resize split boundaries by pointer or arrow keys. Floating windows move by their headers and resize from the lower-right handle, also with arrow keys. The panel move button offers dock left/right/top/bottom, tab, swap, and float controls with keyboard focus.
- Each registered panel has one stable, keyed React host. Docking, tab changes, floating, maximization, native detach acknowledgement, and return do not remount that host. Inactive panes are hidden. Renderer implementations should observe their container size.
- The layout tree stores versioned split ratios, active tabs and panel IDs; floating windows store rectangles and tab groups. Validation rejects malformed/cyclic/duplicate structures and unsupported versions, prunes unknown registrations, and adds newly registered panels. Restoration clamps geometry to the current display.
- Docked minima expand the internal workspace canvas on narrow displays. The surface scrolls instead of hiding panels or squeezing them below their registered minima. Floating windows shrink to the available display when a minimum cannot fit.
- The dock surface uses size containment, so its measured bounds never depend on the canvas it lays out. It follows the host's size in both directions and sits 3px inside the workbench so panel borders never sit flush against the window frame; the inset is a margin on the scroller so the measured bounds already exclude it.
- The Layouts controls save, load, rename, delete and reset named layouts. Current arrangement changes are saved after committed operations, not on pointer movement. The preference adapter uses an app/workspace/window namespace, the registration version, and a versioned serialized layout-library value. `workspaceId` and `windowId` default to `windowHost.persistenceScope`; standalone consumers can set these directly on `docking` (defaults: `default` / `main`). IDs are encoded so distinct scopes cannot collide. Without an adapter, controls remain useful for the current session. Read/write failures are visible in the layout bar. The layout bar's onboarding hint can be turned off with `dockingHints={false}` on `WorkspaceShell` (`hints` on `DockWorkspace`), or dismissed by the user; dismissal persists as a `dockingHintsDismissed` flag saved beside the layout library in the same scoped namespace (no extra preference read), and the text remains available inside the Layouts controls.
- Tap unmodified Space over/focused in an explicit viewport to maximize it; tap again to restore the unchanged tree. Holding Space opens the pointer-positioned hotbox at 250 ms by default, configurable from 100 to 2000 ms. It renders the existing `MenuBar` with the same action objects and callbacks. Release or Escape closes it and restores focus; a held press never toggles maximize. Repeats, IME composition, editable fields, dialogs and existing menus are excluded.

## Separate windows

`docking.windowHost` implements `detachPanel(panelId): Promise<void>`, a current `ownedPanelIds` snapshot, `subscribeOwnedPanels(listener): unsubscribe` for full ownership replacements, and `persistenceScope: { workspaceId, windowId }`. The shared host supplies these; older custom hosts can still use the legacy optional return-only subscription. The move dialog then offers **Move to new window**. A captured panel drag released outside the browser/native viewport invokes the same host operation. The source panel remains visible until destination acknowledgement resolves the promise. Failure keeps the panel here and displays the error. A return notification shows the original panel host again.

Every window can register all panel definitions. Geometry, tabs, move targets and published layout snapshots include only currently owned IDs; a pending secondary with zero ownership stays empty until acknowledgement. Never-owned content is not mounted. A pane first mounts when acquired and retains its instance across subsequent transfers and returns. Complete layout intent is retained separately in saved preferences so returning panes can recover their former positions; that intent cannot grant ownership. Main/secondary reloads use the host snapshot immediately, and additions/removals on live subscriptions handle inherited and returned panels.

The host package and application bootstrap own real native window creation, destination registration/readiness, cross-window ownership, return/close behavior, and document synchronization. Docking alone does not open or simulate an OS window. Without a host, the only float capability is explicitly labelled **Float in workspace**.

Floating subwindows are tab groups rather than independent nested split workspaces. Edge docking toward an already floating target currently inserts the moved panel in the main dock tree; center docking adds a floating tab. Cross-window dragging directly into a sibling window is not implemented by this component; move-to-window and host return are the supported transfer paths. OS-level pointer cancellation can prevent receiving an outside-window release; the explicit move action remains available.

## Verification

- Initial implementation: `npm test -- packages/ui` passed 35 tests. Ownership review adds five regressions, bringing docking-specific coverage to 22 tests; see the current task report for the latest combined suite result while other shared UI reviews are in progress.
- `npm run typecheck`: passed.
- Model tests cover immutable tab/split/float moves, swaps, validation, minima, namespaced persistence and malformed reload.
- Component tests cover persistent content identity, pointer tab docking, resize commit boundaries, keyboard dock/resize controls, named-layout save/reload/rename/delete/reset, tap/hold/custom-delay/repeat/IME/editable/dialog exclusions, shared hotbox callbacks, focus restoration, and native acknowledgement/failure/return.
- Actual application browser rendering/drag validation and native OS-window validation are performed by the parent integration task; unit tests do not claim native OS verification.
