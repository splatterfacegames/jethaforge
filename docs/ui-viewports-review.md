# UI and viewport review

Review date: 2026-09-06. Scope: `packages/ui` menus, settings and command palette; `packages/viewports` components, controller, geometry publication and numeric helpers. Docking and the native window host are reviewed separately. This is a review of the current uncommitted implementation, not of the full planned framework.

## Original findings — resolved

These six issues were reproduced by loading the TypeScript source through Vite's `ssrLoadModule`, rendering with Testing Library in jsdom, and performing the interactions below. The reproduction did not modify implementation files. All six original reproductions passed independently after the implementation owners' fixes; the descriptions and line references below retain the original failure evidence.

1. **P2 — Nested submenu actions become unreachable.** `packages/ui/src/MenuBar.tsx:87` recursively renders `MenuPopup` without `openSubmenu`. Its single globally selected submenu key also requires exact equality for the parent to remain open. Register `File → Level one submenu → Level two submenu → Action`. Click File, Level one, then Level two. The Action is absent and Level two disappears because selecting the descendant closes its ancestor. Maintain an open ancestor path and level-aware focus/close behavior. Merely forwarding the current key does not fix the ancestor equality condition.

2. **P2 — The command palette cannot execute the normal search/Arrow/Enter flow.** `packages/ui/src/CommandPalette.tsx:62` handles only Escape; the search input and results have no active-result keyboard handling. Render one enabled action, type its label in the searchbox, then press ArrowDown and Enter. The callback is not invoked and focus stays in the searchbox. Add active-result navigation and Enter dispatch, with composition and disabled-action guards and accessible selected-result state.

3. **P2 — Settings declares a modal dialog but leaves keyboard focus on the underlying app.** `packages/ui/src/SettingsScreen.tsx:92` supplies `aria-modal` without initial focus, focus containment or restoration. Focus a background action button, then open Settings; the background button remains focused, and Enter still invokes it while Settings is visible. The command palette initially focuses its searchbox but likewise lacks Tab containment at `packages/ui/src/CommandPalette.tsx:56`. Modal presentation must move keyboard focus into the active dialog, contain it, and restore the appropriate opener on dismissal. When a palette action opens Settings, palette cleanup must not move focus back out of the new modal.

4. **P2 — Cancel does not revert previewed appearance changes.** `packages/ui/src/SettingsScreen.tsx:69` immediately calls the appearance binding, but `:71` resets only the draft on cancel. With a light theme baseline, choose dark, then Cancel: the binding receives only `dark`, leaving the host in the unsaved theme. Escape and backdrop dismissal call the same cancel path. Restore the baseline actually loaded when opening the screen through the appearance binding; Restore defaults should also reflect its new draft in the preview.

5. **P2 — Clearing a numeric setting silently saves zero.** `packages/ui/src/settings.ts:154` uses `Number(draftValue)` before checking for an entered value. A numeric field with bounds `[0, 10]` and draft `""` returns `{ values: { length: 0 }, errors: {} }`; whitespace has the same behavior. This turns an incomplete edit into a valid, different setting. Reject blank numeric drafts before conversion and retain the visible validation error.

6. **P2 — Unavailable browser storage can crash adapter creation.** `packages/ui/src/settings.ts:92` evaluates `window.localStorage` as a default argument outside the adapter's error handling. Defining a getter that throws `DOMException("Denied", "SecurityError")` makes `createBrowserPreferenceAdapter()` throw synchronously. Browser storage access restrictions can therefore prevent the settings/workspace from mounting instead of producing the documented visible error result. Acquire default storage inside a guarded path and preserve read/write error results.

## Verification and limits

The existing scoped suite passed before fixes:

```text
npx vitest run packages/ui/src/MenuBar.test.tsx packages/ui/src/SettingsScreen.test.tsx packages/ui/src/settings.test.ts packages/ui/src/WorkspaceShell.test.tsx packages/viewports/src
Test Files  8 passed (8)
Tests       35 passed (35)
```

The interaction repro independently observed: nested leaf absent and parent subtree closed; palette callback count zero after ArrowDown/Enter; background action invoked under Settings; appearance callback sequence `["dark"]` after Cancel; blank numeric draft accepted as zero; synchronous storage-factory SecurityError.

No additional material viewport finding was established in this bounded review. The existing tests exercise real Three.js CPU geometry/raycasting and disposal events, 2D coordinate/picking behavior, triangulation, and the unavailable-WebGL path. They do not establish successful GPU rendering, real OrbitControls input, context recovery, native multi-window behavior, or performance. Those browser/native integration checks remain the coordinator's separate work.

## Independent verification after fixes

Fresh scoped verification on 2026-09-06:

```text
npx vitest run packages/ui/src/CommandPalette.test.tsx packages/ui/src/MenuBar.test.tsx packages/ui/src/SettingsScreen.test.tsx packages/ui/src/settings.test.ts packages/ui/src/WorkspaceShell.test.tsx packages/viewports/src
Test Files  9 passed (9)
Tests       45 passed (45)
```

An independent source-loaded interaction script also passed assertions that the nested action is reachable and invokes exactly once; palette Arrow/Enter selects and executes the enabled action while skipping a disabled result; palette Tab and Shift+Tab wrap inside the dialog; Settings initially takes focus, prevents the background Enter invocation, wraps focus and restores its opener; Cancel sends the appearance sequence `["dark", "light"]`; blank and whitespace numeric drafts are rejected; and denied browser storage access returns read/write errors without throwing from the factory.

The coordinator separately reports successful browser verification of the GPU canvas, rendered panels, Space/hotbox behavior and saved-layout reload. Those results were not independently rerun by this reviewer.

## Follow-up regression — resolved

**P2 — Enter on the palette's Close button invokes the selected command.** The new section-level Enter handler in `packages/ui/src/CommandPalette.tsx` intercepts keyboard activation intended for the Close button. Reproduction: open a palette containing one enabled Action; press ArrowDown to select it; press Tab, which focuses Close command palette; press Enter. The Action callback fires once, even though keyboard focus is on Close. Restrict selected-result dispatch to the search/result interaction so native button activation can close the dialog without executing a command. This was independently reproduced and sent to the palette owner and coordinator after the original six fixes passed.

The owner restricted selected-result Enter dispatch to the search input and added a regression test. An independent source-loaded replay then verified that focus was on Close, Enter closed once, and the action invocation count remained zero. The final scoped suite above passed all 45 tests after this fix. All seven findings in this review are resolved; no material blocker remains in the reviewed scope.
