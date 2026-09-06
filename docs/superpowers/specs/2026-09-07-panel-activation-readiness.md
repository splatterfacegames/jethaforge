# Panel activation readiness correction

This repairs the existing public DockPanelActivationRequest API in shared main d7184fca639123d52b18e158affba23288eb2b0f. The API documented in docs/docking-status.md promises one-shot activation after current saved-layout loading and only for registered, currently owned panels. Review found that its separate loadIdentity gate misses registration/warning reloads, does not capture pending workspace scope, and treats provisional ownership as authoritative.

## Binding behavior

- Preserve DockPanelActivationRequest with panelId:string and requestId:string|number, registration.panelActivation, silent unknown/unowned discard, reveal/focus after visibility, unchanged pair suppression, and new-token repeat behavior.
- Wait for the current layout initialization generation AND the first authoritative ownership snapshot from a subscribed host. A known unowned target is consumed without transfer or later replay.
- Capture the initialization generation and persistence/panel scope when first observing a request. Discard a pending request when either changes; an unchanged request first seen in A must not activate B or revive on return to A.
- A registration or reportUnknownPanels-triggered second load must settle before a concurrent new activation commits. Preserve the restored split/float geometry, named layouts and opt-in generic unknown-panel warning. Do not persist the older library while that load is pending.
- Preserve all DockCommand request validation, reset/results, supersession, readiness and no-focus behavior. Both public APIs remain available. When both have pending requests ready together, DockCommand takes precedence, and the convenience activation is consumed without focus or replay. An unchanged already-consumed DockCommand does not block a later new convenience activation.
- Keep bounded latest-request bookkeeping; no growing token history. No shell remount, content remount, ownership transfer, credential, host wire, geometry algorithm or unrelated UI changes.
- Shared corrections require a shared-library PR, not a GameQA-local fork. Do not merge, release, deploy, install system tools, modify another worktree or chase moving main.

The conditional SSR shortcut-hint hydration finding is recorded for final triage. It is not part of these client-only docking fixes and this work makes no SSR or real native-window claim.
