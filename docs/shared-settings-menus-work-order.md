# Shared settings and menu work order

User requirement: the library includes the Cmd/Ctrl+K palette, settings screens, menu bars and common application UI. These must be usable components with behavior, not documentation or inert labels.

Own `packages/ui/src/SettingsScreen.tsx`, `settings.ts`, `MenuBar.tsx`, their tests, and the existing `WorkspaceShell.tsx`, `CommandPalette.tsx`, `styles.css`, `index.ts` only as needed for integration. Do not change root package manifests or unrelated protocol code. Preserve current shell slots and action API.

## Menus

Define typed app-supplied menu definitions with stable IDs, labels and action references (plus separators/submenus where supported). Resolve menu actions against the same `ActionPresentation` catalog used by Cmd/Ctrl+K; disabled reasons and shortcut labels come from that catalog. Never copy callback handlers into a second menu-specific action registry. Replace static/inert menu headings in WorkspaceShell with a real MenuBar. Support click, keyboard open/close, arrow navigation, Escape and focus restoration with correct menu roles. Preserve text-input/IME behavior. The reusable library cannot hard-code garment-specific menu names.

## Settings

Implement a shared settings screen/dialog driven by app-registered categories and field definitions. Support boolean, text, finite bounded number and enum choices, descriptions, defaults, per-field errors, search, reset, save/cancel and asynchronous persistence errors. Dirty values must not be discarded by incidental rerender. An async save failure leaves edits visible and retryable. Settings metadata includes scope (`device`, `operator`, `project`, `document`); only UI preference scopes use the provided browser/memory preference adapter. Project/document settings delegate to an app-supplied semantic save handler and must never be silently written to localStorage.

Provide a versioned, app-namespaced preference storage adapter with explicit parse/read/write failure handling and a memory adapter for headless/tests. Store no credentials. Settings UI should expose a binding for appearance/theme that consumers can connect to WorkspaceShell; do not write global unnamespaced preferences.

WorkspaceShell accepts optional menus/settings registrations and opens the real settings surface from its settings control. The same settings-opening view action can be exposed in the palette. Apps without a settings registration should not get an inert enabled Settings button. Keep generic controlled APIs documented and exported; headless contracts must not import React.

## Tests and evidence

Write interaction tests before implementation: menu dispatch equals palette callback; disabled action cannot execute; arrow/Escape/focus behavior; settings filter/default/reset/cancel; invalid numeric field blocks save; async rejected save retains draft; device preferences survive adapter recreation without colliding across app IDs; project/document scopes call semantic handler instead of preference adapter. Run these plus existing shell tests and typecheck. Report exact exports/props and commands/results in `docs/settings-menus-status.md`.
