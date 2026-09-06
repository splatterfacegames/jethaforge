# Shared workbench adoption fixes implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development task-by-task. Luna implements; Sol reviews. Steps use checkbox syntax.

**Goal:** Fix shared accessibility/keyboard defects and supply the missing reusable docking-command seam required by GameQA routes.
**Architecture:** Extend existing shared UI components and their layout owner; keep application routing and authority outside. Preserve current APIs with optional additions. Integrate reviewed adoption ancestry with current main and publish a new upstream PR explicitly identifying the existing adoption dependencies.
**Tech Stack:** Existing React19/TypeScript/Vitest shared package; no new runtime dependency.
**Spec:** docs/adoption-workbench-fixes-design.md

## Global constraints

- No GameQA domain types, routing, credentials or application data belong here.
- Preserve existing host, UI, focus, ownership, recovery and consumer APIs.
- Use real shared components and literal behavioral regressions, not mocked implementation.
- Luna implements; Sol reviews. Source changes require a shared-library PR, not an unauthorized merge or release.
- Tasks1 and2 are independent only in separate worktrees. No shared index/source ownership.
- Build/test output and dependency installs stay in D: task worktrees. No global tool/configuration changes.

## Task 1: Settings key ownership and Modal accessible naming

Files: modify `packages/ui/src/{SettingsScreen.tsx,SettingsScreen.test.tsx,Modal.tsx,Modal.test.tsx}`, `docs/housecat-adoption-ui.md`, `docs/window-host-status.md`. No other source, dependencies or host protocol changes.

Interfaces: ModalProps adds optional standard `'aria-label'?: string` and `'aria-labelledby'?: string`. Nonblank explicit labelledby takes precedence, then nonblank explicit label, then existing generated title linkage, then fallback aria-label `Dialog`. Empty/whitespace naming strings do not suppress fallback. Existing titleless callers remain source compatible; document that meaningful names are preferred. Existing ReactNode titles continue to be supported, with caller responsibility for accessible title content.

- [ ] Write Settings regressions using real SettingsScreen and its existing registration helper: extension input prevents default Escape; composing=true Escape; legacy keyCode229 without isComposing; none may cancel. Ordinary owned Escape cancels once and must not bubble to an outer handler; preserve Tab and nested portal dialog behavior.

```tsx
const close = vi.fn();
render(<SettingsScreen registration={registration({ categories: [] })} open onOpenChange={close}
  extensionSections={[{ id: 'editor', label: 'Editor', content: <input aria-label="Editor" onKeyDown={event => event.preventDefault()} /> }]} />);
fireEvent.keyDown(screen.getByLabelText('Editor'), { key: 'Escape' });
expect(close).not.toHaveBeenCalled();
```

- [ ] Run `npx vitest run packages/ui/src/SettingsScreen.test.tsx` and preserve actual assertion RED before editing the handler. Add the defaultPrevented/isComposing/keyCode229 guard before settings-level key handling, and contain only its handled Escape. Do not discard drafts or change save/restore policy.
- [ ] Write Modal role/name regressions: existing title supplies name; titleless explicit aria-label supplies name; external labelledby resolves actual text; explicit label overrides title; absent/blank naming inputs have fallback `Dialog`. Assert getByRole('dialog', {name:...}), not just DOM attributes.

```tsx
render(<Modal isOpen onClose={() => {}} aria-label="Build options">Body</Modal>);
expect(screen.getByRole('dialog', { name: 'Build options' })).toBeInTheDocument();
```

- [ ] Record missing-prop compilation separately, then actual failing accessible-name assertion. Implement additive props and precedence without altering focus/stack/scroll/close behavior or creating another modal framework.
- [ ] Run both focused UI suites, typecheck and build. Document label examples and the required endSession source-compatibility note for existing structural implementations; no interface change beyond the naming props. Self-review, diff check, commit owned files, report commands/output/RED/GREEN and limitations.

## Task 2: Reusable docking commands and opt-in unknown-layout warning

Files: modify `packages/ui/src/{WorkspaceShell.tsx,WorkspaceShell.test.tsx,index.ts,docking/DockWorkspace.tsx,docking/DockWorkspace.test.tsx,docking/persistence.ts,docking/persistence.test.ts}`; create `docs/docking-commands.md`. If persistence tests currently live under another exact filename, extend that existing file and record the verified map before editing. No app route/parser or dependency changes.

Interfaces:

```ts
export type DockCommand =
  | { requestId: string; kind: 'activate'; panelId: string }
  | { requestId: string; kind: 'reset' };
export interface DockCommandResult {
  requestId: string;
  status: 'applied' | 'rejected' | 'superseded';
  error?: string;
}
// Add to DockWorkspaceProps:
// command?: DockCommand; onCommandResult?: (result: DockCommandResult) => void;
// Forward from WorkspaceShellProps:
// dockCommand?: DockCommand; onDockCommandResult?: (result: DockCommandResult) => void;
// Add optional DockingRegistration.reportUnknownPanels?: boolean (default false).
```

Commands are local presentation requests, not persisted authority. Applications supply nonempty ASCII request IDs at most128 bytes and do not reuse IDs within a mounted shell. Keep only bounded current/pending/last-result bookkeeping, not an ever-growing seen-ID set. A stable command prop/changed callback must not repeat a command. A newer observed command supersedes a pending older command before layout load; publish superseded for the old observed request. Reject invalid/unknown/unowned targets visibly via result without transferring ownership. Apply the latest command after the matching workspace's persisted layout and ownership initialization finish, and fence stale loads when registration/workspace changes. Do not focus DOM elements automatically; application navigation may update view without stealing keyboard focus.

- [ ] Write failing tests against real DockWorkspace showing external activate selects visible requested panel in an existing split/tab layout, preserves split ratios/floats/named layouts, works again with a fresh request ID, and does not replay on ordinary rerender. Register3literal panels, not fake source components.

```tsx
const panels = ['one', 'two'].map(id => ({ id, title: id, content: <span>{id} content</span> }));
const view = render(<DockWorkspace panels={panels} />);
view.rerender(<DockWorkspace panels={panels} command={{ requestId: 'nav-1', kind: 'activate', panelId: 'two' }} />);
expect(screen.getByText('two content')).toBeVisible();
```

- [ ] Record compilation separately from behavioral RED; implement command handling using the existing model activatePanel and live layout commit/reset paths. Reset changes current layout/selection but preserves saved named layouts and ownership; the shared reset button and command must call the same internal operation. Commands must not remount owned content simply to change selection.
- [ ] Add delayed-storage tests: activate requested before read completes wins over older saved active tab; newer pending command supersedes older; workspace change discards old load; unknown/unowned target rejected; command cannot reveal or transfer a foreign panel. Assert callbacks and visible content, not status alone. Preserve host readiness/current ownership rules from PR2.
- [ ] Add wrapper test proving WorkspaceShell forwards command and results into actual DockWorkspace. Export types through public ui entrypoint. No DOM querying/clicking to implement commands; no external mutable layout object exposed.
- [ ] Add opt-in recovery tests using literal version1 stored layouts with unknown current and named-layout panel IDs. With reportUnknownPanels=true, loadLayoutLibrary returns its normal usable normalized layout plus a safe generic warning through its existing error field; default false preserves prior behavior. Do not include unknown raw IDs or saved text in warning. Corruption/unavailable-storage cases still return explicit errors and defaults; do not overwrite stored data while merely reading it.
- [ ] Implement warning detection at the shared normalization/loader boundary using existing model traversal as appropriate; do not add an application-level duplicate parser. Document command readiness/result/lifecycle semantics and opt-in warning with examples. Run focused docking/persistence/shell suites, typecheck/build, self-review/diff check, commit and report.

## Task 3: Reviewed integration and upstream PR

Files: adoption docs and existing package exports only if required by integrated output. No changes to other open PR branches.

- [ ] Integrate reviewed Tasks1/2 and main revision `f4c8c0a52cdeb11e272c72ccc8b4cdfbe2c0010d` in the feature branch, preserving both ancestries and all existing exports. This revision adds the configurable shared codec limits required by GameQA's generated-contract task; the older adoption base lacks them. Run combined UI suite/typecheck/build once and confirm no copied app implementation or unintended lock drift. Review combined exact diff against this main revision, including pending minor compatibility notes.
- [ ] Push only the new feature branch and open a PR targeting `main`, explicitly identifying included dependencies PR1/PR2 and reporting that native/consumer runtime remains unproved. Targeting main avoids presenting the unrelated already-landed 85,423-line upstream change as part of a PR against an older adoption branch. Do not modify or merge those PR branches or publish a release. The controller publishes after the Sol whole-change gate, not during the first integration dispatch.
- [ ] Record PR URL and immutable head for GameQA to pin. Native bridge branch must reuse this reviewed ancestry before host/CSP integration, without duplicating these fixes. An open PR head is not a released version.
