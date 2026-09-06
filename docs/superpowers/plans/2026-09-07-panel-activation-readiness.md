# Panel Activation Readiness Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development. Luna implements; Sol reviews. Steps use checkbox syntax.

**Goal:** Correct the existing shared activation API's three load/authority timing bugs without breaking either public docking control channel.

**Architecture:** The convenience activation must use the established initialization generation, persistence/panel scope and authoritative ownership readiness used by DockCommand. Share the narrow readiness/fencing seam or use an equivalent bounded pending record; do not introduce a second notion of completed layout loading.

**Tech Stack:** React19, TypeScript, Vitest and the existing shared docking/persistence model.

**Spec:** docs/superpowers/specs/2026-09-07-panel-activation-readiness.md

## Global Constraints

- Preserve DockPanelActivationRequest with panelId:string and requestId:string|number, registration.panelActivation, silent unknown/unowned discard, reveal/focus after visibility, unchanged pair suppression, and new-token repeat behavior.
- Wait for the current layout initialization generation AND the first authoritative ownership snapshot from a subscribed host. A known unowned target is consumed without transfer or later replay.
- Capture the initialization generation and persistence/panel scope when first observing a request. Discard a pending request when either changes; an unchanged request first seen in A must not activate B or revive on return to A.
- Preserve all DockCommand request validation, reset/results, supersession, readiness and no-focus behavior. Both public APIs remain available. When both have pending requests ready together, DockCommand takes precedence, and the convenience activation is consumed without focus or replay. An unchanged already-consumed DockCommand does not block a later new convenience activation.
- Keep bounded latest-request bookkeeping; no growing token history. No shell remount, content remount, ownership transfer, credential, host wire, geometry algorithm or unrelated UI changes.
- Shared corrections require a shared-library PR, not a GameQA-local fork. Do not merge, release, deploy, install system tools, modify another worktree or chase moving main.

### Task 1: Fence convenience activation through current initialization

**Files:**
- Modify: packages/ui/src/docking/DockWorkspace.tsx (readiness, pending convenience activation, focus applicability and explicit arbitration).
- Modify: packages/ui/src/docking/persistence.ts (public behavior documentation only; retain exported types).
- Test: packages/ui/src/docking/panelActivation.test.tsx; add focused coexistence assertions to packages/ui/src/docking/DockWorkspace.test.tsx only if clearer there.
- Modify: docs/docking-status.md (readiness, scope invalidation and two-channel precedence).

**Interfaces:** Consume the existing initialization.current {generation,loaded,ownershipReady}, persistenceScope, idsKey, owned IDs, snapshot library, commit/activatePanel and DockCommand/result machinery. Produce no new required public property, wire type, dependency or export. Observe requests as bounded values with their generation/scope; do not convert legacy numeric tokens into the bounded DockCommand requestId contract.

- [ ] Read the binding spec and the supplied upstream-post-publication-review.md findings. Reproduce each bug using the real DockWorkspace and controllable PreferenceAdapter/host fixtures. Keep all existing stable-layout/focus/content tests intact.

- [ ] Add second-load regressions. Start with an adapter whose first load completes, then change registered IDs and submit activation while its second read is pending. Assert no writes/focus occur before resolution. Resolve a saved floating/split library with named layouts and assert only the requested active tab changes. Separately toggle reportUnknownPanels and return a stored valid unknown panel so its generic warning survives activation. Use a deferred reader like:

```ts
const reads: Array<(value: PreferenceReadResult) => void> = [];
const write = vi.fn(async () => ({ ok: true }));
const preferenceAdapter: PreferenceAdapter = {
  read: () => new Promise(resolve => { reads.push(resolve); }), write,
};
// After resolving the first read and clearing write history, rerender with
// changed panels/request, then assert the current read cannot be bypassed.
expect(reads).toHaveLength(2);
expect(write).not.toHaveBeenCalled();
expect(view.container.querySelector('[data-dock-panel="b"]')).not.toHaveFocus();
```

- [ ] Add delayed A-to-B tests: first observe a request in A while loading, switch registration.workspaceId to B keeping that pair, resolve B and A in adversarial order, and assert no activation, focus or persistence from the A request in B. A later genuinely changed token in B must work. Return to A with the unchanged pair must not revive it.

- [ ] Add authoritative-ownership tests with undefined initial ownedPanelIds and a retained listener. Before publication assert no activation/focus/write. Publish a snapshot excluding the target, then later including it: the unchanged request must remain consumed. In a separate case the first snapshot includes it and it activates only then. Use the real optional host interface:

```ts
let publish!: (ids: readonly string[]) => void;
const windowHost = {
  ownedPanelIds: undefined,
  detachPanel: vi.fn(async () => {}),
  subscribeOwnedPanels: (listener: typeof publish) => {
    publish = listener;
    return () => {};
  },
};
```

- [ ] Run `npm test -- packages/ui/src/docking/panelActivation.test.tsx` before source fixes and record actual assertion failures for all three classes. Install only locked local npm dependencies if absent; do not change lockfiles. Missing dependencies or compilation errors are prerequisites, not behavioral RED.

- [ ] Repair activation around the existing readiness/generation seam. A suitable bounded pending shape is:

```ts
type PendingActivation = {
  request: DockPanelActivationRequest;
  generation: number;
  scope: string;
};
```

Observe a changed request once, clear/supersede the previous pending request, capture current generation and `${persistenceScope}|${idsKey}`, then wait for loaded+ownershipReady. Reject scope/generation mismatch without replay, and decide registered/owned disposition only against authoritative readiness. Remove redundant loadIdentity/loadedIdentity if the established initialization fully replaces them. Preserve snapshots, geometry and named layouts through the existing commit path. Focus only the applicable committed activation once its owned article is visible; never let stale focus follow a workspace transition.

- [ ] Define arbitration explicitly in source and tests: simultaneous pending DockCommand activation or reset wins over convenience activation without the losing focus; unchanged handled command props do not suppress a new convenience request. Check both readiness-delayed and already-ready paths. Do not rely on incidental effect ordering.

- [ ] Run focused docking component suites, then `npm run typecheck`, `npm run build` and full `npm test` once after the fix. Preserve any existing opt-in runtime matrix skip as an explicit limitation; do not call skipped native/runtime tests passing. If unchanged generator/runtime dependencies fail, report exact evidence without unrelated fixes.

- [ ] Document the preserved public behavior and precedence. Self-review boundedness, stale read/focus handling, named-layout preservation, unchanged DockCommand coverage and changed files. Use apply_patch for manual edits. Commit scoped source/tests/docs only and write the ignored task-1-report.md with RED/GREEN commands/output, exact commit and limitations. No push/PR/main change by the worker; controller supplies Sol gate and publication.
