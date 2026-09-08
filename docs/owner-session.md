# Editing across native windows

The `@jethac/tools-frontend-stack/host` entry exports optional application
adapters for the existing `WindowHostSession`. They do not replace the native
ownership registry or grant authority based on received messages.

## Handoff and pending writes

Create one `createHandoffGuard` per live application host controller. Supply
`getHost`, `isReady`, `flushDraft` and `isDraftDirty`, and use `onBusyChange` to
freeze new input before a detach, return, close or project change starts.
Call `guard.run(host => host.detachPanel(panelId))` for a transfer. The guard
flushes, checks for a newly dirty buffer, rechecks host identity and only then
executes the operation. Concurrent transfers are refused. Call `dispose` when
the controller is torn down.

`createEditAuthority` supplies an instance-scoped registration for separate
`canEdit` and `canSave` checks: a frozen owner must still be able to save its
existing buffer. Applications must consult these checks in store mutation
entrypoints; disabling a button alone does not protect a stale callback.

Use `createPendingWrites().track(promise)` for accepted writes, including
confirmation/status operations that leave the visible buffer clean. `settle`
waits for tracked work, including additional work accepted while it waits,
and returns false on a rejection or a false result. It preserves the original
promise and acknowledgement ordering. A completed failure that happened before
`settle` began is application state, not retained history in the tracker.

The application remains responsible for revision checks, conflict state, and
deciding whether its draft is resolved. Its `flushDraft` callback must settle
accepted writes before treating a clean buffer as flushed. A callback that
swallows a failed write must expose that failure through its result or domain
state. The guard does not dispose the underlying host on transfer failure.

## Window commands

`createWindowCommands()` creates an instance-scoped command controller.
Register live `getHost`, `isReady` and `isBusy` callbacks. Pass the **guarded**
host so menu commands use the same save/transfer boundary as docking gestures.
`actions([{panelId, label, id?}])` returns detach actions and a return-to-main
action, structurally compatible with `ActionPresentation` in menus and Cmd+K.
An optional second argument customizes the return action ID and label.

Availability checks include live ownership, readiness and busy state; invocation
checks again even if a menu was created earlier. Errors propagate so the app
can present them through its normal notification system. Recompute action
presentation when host state changes; copying an action object with spread
evaluates its live availability getters into a snapshot.

## Owner routing

`createOwnerSession<Selection, Intent>` transports selections and routes commands
to their current owner. Supply an application ID, project/session identity,
window generation, transport, live ownership/readiness callbacks and domain
adapters: `cleanSelection`, `sameSelection`, `cleanIntent`, and `executeIntent`.
`validateIntent` can add selection-dependent domain rules.

Sanitizers must validate unknown values, copy only transport-safe fields and
throw on invalid input. For example a drawing app can send `{documentId}`;
a translation app can send `{fileId, segmentId}`. Neither needs to send its
draft text in a selection announcement. Keep transport channels app/version
specific. The transport handles delivery only; the owner checks its live host
authority again before executing each queued command.

Start the listener with `start()`, then explicitly request or publish selection
after hydration/readiness. Use `dispatchIntent(intent, {signal?})` for local and
remote commands; both pass through the same checks. Dispose the session when
its host identity changes. Recreate it for a new owner generation.

Requests carry a sender incarnation and monotonically increasing sequence.
Execution is serialized; recent duplicate outcomes are replayed, and expired
or reordered requests are rejected instead of executed again. There are at
most 128 pending outbound requests and 128 accepted queued/in-flight requests;
the recent outcome cache holds 256 entries. Sender high-water marks last for
the session lifetime. Timeouts and cancellation do **not** roll back an already
accepted write: resynchronize state before deciding whether to retry. A failed
selection announcement after a committed write does not report the write as
failed.

These APIs were extracted from HouseCat with its adversarial lifecycle/routing
tests. They keep project hydration, translation rules, revision CAS and UI
notifications in the consuming application.
