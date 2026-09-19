# Shared settings and menus status

## Public exports

`@tools-frontend/ui` now exports:

- `MenuBar`, `MenuDefinition`, `MenuItem`, `MenuActionItem`, `MenuSeparatorItem`, and `MenuSubmenuItem`.
- `SettingsScreen`, `SettingsScreenProps`, `SettingsRegistration`, `SettingsCategory`, all field definitions, scope/value/draft types, and `SettingsAppearanceBinding`.
- `createBrowserPreferenceAdapter`, `createMemoryPreferenceAdapter`, `defaultSettingsDraft`, `loadSettingsDraft`, `loadSettingsDraftResult`, `saveSettingsDraft`, and `validateSettingsDraft`.
- `WorkspaceShell` accepts `menus`, `settings`, optional controlled `settingsOpen` / `onSettingsOpenChange`, `settingsAction`, `panelLabels`, `viewLabels`, `viewToolbars`, `headerTools`, and `status`. Existing required content slots and action props are unchanged. `status` takes any ReactNode; each top-level child becomes a separated status item, so pass a fragment of items rather than a pre-joined string when per-item styling or interaction is wanted.

`settings.ts` is a headless contract module and does not import React. Browser preferences use the versioned key `tools-frontend:settings:<appId>:v<version>`; the adapter reports parse, read, and write failures. Device/operator fields use that adapter. Project/document fields are sent only to `SettingsRegistration.onSave`.

## Behavior and evidence

The menu bar resolves each `actionId` from the supplied `ActionPresentation` catalog. It uses `menubar`, `menu`, and `menuitem` roles, supports click, Arrow keys, Escape, focus restoration, separators, and nested submenu definitions. Disabled catalog actions retain their reason and cannot invoke their callback. Composition events bypass menu key handling.

The settings surface supplies filtering, defaults, reset, cancel, field errors, bounded finite number checks, asynchronous save errors, and retained drafts. It does not reset drafts when a parent rerenders. The optional `appearance` binding calls its supplied host function when the configured field changes, allowing a consumer to control `WorkspaceShell.theme` without global preferences.

Fresh targeted verification completed on 2026-09-06:

```text
npm test -- packages/ui/src/MenuBar.test.tsx packages/ui/src/SettingsScreen.test.tsx packages/ui/src/settings.test.ts packages/ui/src/WorkspaceShell.test.tsx
Test Files  4 passed (4)
Tests  23 passed (23)
```

The interaction tests cover shared menu/palette dispatch, disabled actions, deep submenu ancestry, arrow/Escape/focus behavior, settings focus trapping and restoration, reversible appearance previews, filtering/default/reset/cancel, rerendered settings drafts, blank and bounded number validation, rejected semantic saves, namespaced device persistence, blocked browser-storage access, and project/document semantic saves.

`npm run typecheck` passes as of 2026-09-06.

## Remaining integration choices

Each app needs to register its menu definitions and settings categories, and pass its semantic project/document save handler. Apps should supply a `preferenceAdapter` whenever they include device/operator fields. `WorkspaceShell` intentionally shows no settings control until it receives a `settings` registration.
