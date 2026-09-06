# Window host and docking review

Review date: 2026-09-06. Scope: `packages/host`, `crates/tools-frontend-host-tauri`, `packages/ui/src/docking`, and `WorkspaceShell` integration. This is a read-only implementation review; the author changed only this report. The three material findings below are **resolved after independent verification of the revised source and rebuilt package at 21:12 JST**. Original reproductions are retained as the reason for each correction; their line numbers describe the original reviewed snapshot.

No material blocker remains from this bounded source/adapter review. Actual native window and GPU runtime verification remains the root integration task's responsibility.

## Material findings

### WD-01 — Resolved (originally P1): late ownership responses make a transferred panel reappear in its source

Locations: `packages/host/src/session.ts:31`, `:37`, `:50`, and `:59`; the visible consequence is in `packages/ui/src/docking/DockWorkspace.tsx:91`.

`applyOwnership` accepts every received ownership set, without an authority revision. Polling and transfer status requests can be in flight together. Notifications publish additions only. Consequently, an older response can report a false return; a later correction removes the ID from the session's private set but never hides it in the docking UI.

Two deterministic reproductions executed against the built shared host both reproduced the defect:

1. Bootstrap ownership `['editor']`. Delay a state poll containing that set. Commit detachment and resolve its status with `[]`. Resolve the earlier state poll. The host emits `subscribeReturnedPanels(['editor'])`, although actual ownership remains `[]`. A subsequent empty poll emits no corrective visibility event.
2. Bootstrap ownership `['a', 'b']`. Start detachment of `a`; delay its committed status snapshot containing `['b']`. Concurrently detach `b` and resolve its committed status with `[]`. Resolve the delayed status for `a`. The host emits a false return of `b`.

Observed outputs:

```json
{"actuallyOwned":[],"spuriousReturnedEvents":[["editor"]]}
{"actuallyOwned":[],"spuriousReturnedEvents":[["b"]]}
```

Required correction: order authoritative ownership snapshots across both commands and polls, and publish complete replacement ownership snapshots, including removals. A counter advanced only when a frontend response arrives does not solve the second reproduction. The host owner is implementing an authority ownership revision and replacement subscriptions, with both reproductions as regression tests.

Resolution: the FlatBuffers host schema now carries `ownership_revision:ulong`. Both the Rust registry and browser broker emit an authority revision; the frontend rejects older snapshots. `ownedPanelIds` provides a stable frozen snapshot and `subscribeOwnedPanels` immediately publishes complete ownership, including later removals. Readiness applies the committed ownership result immediately. Independently rerunning both delayed-response reproductions against rebuilt `dist/host/index.js`, with the authority revisions emitted by the new protocol, produced no false return and retained empty ownership. Both cases also pass in the repository's regression suite.

### WD-02 — Resolved (originally P1): initial/reloaded ownership cannot be expressed by the shared docking integration

Locations: `packages/ui/src/docking/DockWorkspace.tsx:35`, `:49`, `:60`, `:91`; `packages/ui/src/docking/model.ts:119`; `packages/ui/src/docking/persistence.ts:4`; `packages/host/src/session.ts:63`.

Docking begins with an empty `detached` set and listens only for later additions. Its host interface has no current ownership snapshot. Meanwhile `normalizeLayout` adds every registered panel missing from a layout. Keeping all application panel definitions registered, as required by the host documentation, therefore also makes all definitions locally available. A destination cannot use a subset layout to restrict ownership, and reloading the source while a child owns a panel displays that panel again.

A static React rendering reproduction passed all definitions `a,b`, a two-pane default, and host initial panel IDs `['b']`. The resulting visible panels were `['a','b']`:

```json
{"hostInitialOwned":["b"],"visiblePanels":["a","b"]}
```

Filtering definitions to the initial ownership set is an incomplete workaround: a surviving secondary cannot render additional IDs inherited when its source closes, and a new subscription misses ownership additions that occurred before subscription. The in-progress Atelier consumer was using such a filtered registration at the review point; the root agent was notified.

Required correction: separate registered panel definitions, pending destination presentation, and authoritative ownership. Initialize visibility from the host snapshot, immediately publish a snapshot on subscription, and keep all definitions registered. Apply the readiness result immediately as well. Add source reload, destination bootstrap, source-close inheritance, and removal/return regression coverage.

Resolution: docking now initializes and replaces visibility from `ownedPanelIds`/`subscribeOwnedPanels`, while retaining all definitions and saved layout intent. Unowned content is not instantiated before first ownership; subsequently transferred hosts remain mounted and hidden. A pending destination is empty until ownership acknowledgement. The Atelier consumer now retains all six named-slot registrations in every window and relies on shared ownership filtering. Independent static React rendering of the original source-reload scenario now produces only `['b']`. Component regressions pass for source reload, pending destination acceptance, inherited panel IDs, removals, returns, and ownership-filtered layout callbacks. Native registry tests also pass for source reload, nested detachment, main close, and avoiding pending destinations as close-recovery targets.

### WD-03 — Resolved (originally P2): additional windows overwrite the main window's current and saved layouts

Locations: `packages/ui/src/docking/persistence.ts:23`, `:32`, and `:39`; `packages/ui/src/docking/DockWorkspace.tsx:63`.

Every window using the documented `{appId, preferenceAdapter, windowHost}` registration reads and rewrites the same `${appId}:layouts` value. Each save replaces the whole library. Secondary windows either normalize the main layout against their subset of registered definitions and destroy the pruned structure, or, with all definitions registered, still overwrite the main window's current arrangement and selected preset. Separate live windows also overwrite each other's newly saved presets from stale in-memory copies.

Executed reproduction with one shared memory preference adapter:

1. Main saves `['a','b']`, selected preset `Main`.
2. Child loads the same application namespace with only `['b']` registered.
3. Child saves its current layout and preset `Child`.
4. Main reloads. Its current order and `Main` preset have become `['b','a']`, with selected preset `Child`.

```json
{"mainStoredLayoutWas":["a","b"],"mainRestoredLayout":["b","a"],"mainSavedPresetRewritten":["b","a"],"mainSelected":"Child"}
```

Required correction: shared window/workspace persistence scope and an explicit policy for shared named presets versus per-window current layouts. The consumer should not need to rewrite storage keys to make the library's own native windows coexist. Test two independently mounted shells saving through the same adapter.

Resolution: shared docking storage now scopes the complete layout library by application, workspace, and window; workspace/window default to the shared host's `persistenceScope`. Current layout, selection, and named presets are all per window. Consumers can provide explicit stable scope overrides. Atelier no longer rewrites layout keys. Independent execution of the two-window save reproduction with a shared preference adapter preserved the main window's exact split tree, `Main` preset, and selected value after the child saved `Child`. Repository tests also verify explicit project/window isolation and implicit host scope. Sharing named presets across windows or recreating secondary window identities across process restart remains outside this implementation's current policy.

## Examined behavior and limitations

- Native bootstrap binds to the invoking Tauri window label. Detached labels and entrypoint URLs are generated internally; caller-provided external URLs and labels are not accepted. Subsequent requests validate app/project/session/window/generation and transfer participant.
- Native transfer preparation retains source ownership; readiness commits it. Cancellation, duplicate acknowledgement, creation failure, and close-before-readiness have explicit handling and existing registry tests.
- The native registry contains no document state. Actual cross-window source synchronization is the consuming application's responsibility and is outside this review.
- Docking's immutable tree operations, minimum-size geometry, stable React panel hosts, and tap/hold Space implementation are present. This review found no additional material defect in their examined paths.
- Native transfer records are retained for the lifetime of the process, including captured layout strings and terminal transfers. This is a resource-retention limitation; there is currently no terminal-record pruning policy.
- Saved layouts currently describe one browser/native window's inner workspace. Native restart recovers orphan IDs into the main window; it does not recreate the saved OS window topology and geometry. Direct cross-window drag redocking into a sibling's target region is also explicitly absent. These are scope boundaries, not behavior verified by this review.
- The root integration task is responsible for actual WebView2 creation, outside-window pointer release, GPU rendering, cross-window edits, and OS close behavior. Unit tests and source inspection do not establish those runtime results.

## Verification record

- Executed the three deterministic Node reproductions above against the built host/UI package.
- Executed static React rendering for the initial ownership mismatch.
- Ran `npm test -- packages/ui/src/docking packages/host/src/session.test.ts packages/host/src/browser.test.ts`. At 21:01 JST, 28 tests passed and four newly added ownership regression tests failed because the new snapshot APIs had not yet been implemented. This run overlapped the host owner's deliberate test-first fix and is not a claim that the final implementation fails those tests.
- Independent verification after fixes at 21:12 JST: `npm test -- packages/ui/src/docking packages/host` passed **37 tests in five files**, including TS → Rust → TS host codec transport.
- Independent native verification: `cargo test -p tools-frontend-host-tauri --lib` passed **nine tests**, including nested transfer/reload/close and pending-destination exclusion.
- Independently reran both original race scripts against rebuilt distribution exports, supplying the revised protocol's authority revisions: ownership remained empty and no false return events were emitted.
- Independently reran source initial-render ownership and two-window layout saves against rebuilt distribution exports: only the owned pane rendered, and main layout/preset/selection were unchanged after the child save.
- The bounded review findings WD-01, WD-02, and WD-03 are resolved. This approval concerns the reviewed ownership, docking, and persistence paths; it does not claim whole-application completion or replace actual native UI verification.
