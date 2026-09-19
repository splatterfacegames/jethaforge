# Shared UI additions for existing desktop consumers

HouseCat adoption exposed reusable gaps in the shell: tokens did not reach
body portals, runtime theme styles lacked CSP nonce support, and the global
launcher could open over existing dialogs. The UI package now supplies
root theme installation, explicit shell nonces, focus-aware launcher routing,
and common form/dialog/notification primitives.

HouseCat imports these implementations through the package UI entry. No
translation services, project schemas or application-specific settings are
introduced into this library. Settings extensions supply domain content while
retaining separate persistence; credentials are not copied into shared
preference storage. Native Select refs are HTMLSelectElement and its option
labels are textual.

Independent review caught shell-reset specificity overriding button contrast,
React portal keyboard events reaching a parent settings dialog, and loading
confirmations retaining escape routes. Regressions cover the corrected behavior.
Toast actions wait until modal focus ownership ends, and dismissal timers pause
while hovered or focused. Repeating notifications can pass `dedupeKey` so a
repeat replaces the visible toast in place rather than stacking. Root and shell
themes may differ without mismatching the native color scheme.

## Dialog naming

`Modal` keeps titleless callers source-compatible while providing a nonempty
accessible name. Prefer a meaningful context-specific title or explicit label:

```tsx
<Modal isOpen={open} onClose={close} aria-label="Build options">
  <BuildOptions />
</Modal>
```

For a visible label outside the modal, use `aria-labelledby` instead:

```tsx
<h2 id="build-options-label">Build options</h2>
<Modal isOpen={open} onClose={close} aria-labelledby="build-options-label">
  <BuildOptions />
</Modal>
```

Nonblank `aria-labelledby` takes precedence over `aria-label`, which takes
precedence over the generated linkage for `title`; titleless or blank naming
inputs fall back to `Dialog`. Existing ReactNode titles remain supported, and
callers are responsible for ensuring their title content is meaningful.

Verification on Windows, 2026-09-06:

- `npx vitest run packages/ui --maxWorkers=1 --testTimeout=20000`: 101 tests
  passed across 11 files. The per-test command override accommodates host load;
  no test configuration limit was changed.
- `npm run typecheck`: passed.
- `npm run build`: passed; UI CSS includes controls and dialog styles.
- Earlier focused tests reproduced the missing APIs, nonce/launcher behavior,
  opposite-theme native control mismatch, focused-shell shortcut ownership,
  and shell button contrast before correction.
- Final notification rereview found that opening a modal from a toast action
  could cancel delayed dismissal and resurrect the notification. The action now
  removes its provider record immediately after success; hidden dialogs do not
  defer notifications. All 12 notification tests and typechecking pass after
  these five additional regression cases.

These checks establish shared component behavior and packaging. HouseCat's
native rendering, CSP acceptance, workflow and window-host adoption remain
consumer acceptance work and are not established by this PR.
