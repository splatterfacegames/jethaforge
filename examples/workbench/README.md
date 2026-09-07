# Example: workbench

A runnable reference application showing how a consumer composes the shared stack. It has
no domain of its own: the six panels are placeholders, so everything on screen comes from
the library's public entrypoints rather than from application code.

## What it demonstrates

| Concern | Where | Public API used |
| --- | --- | --- |
| Workspace composition | `src/App.tsx` | `WorkspaceShell` with `title`, `theme`, `panels`, `actions`, `menus`, `settings`, `status` |
| Panel registration | `src/panels.tsx` | `DockPanel[]` with stable IDs; `viewport: true` on the 2D and 3D slots for tap/hold-Space |
| Docking | `src/App.tsx` | `docking={{ appId, preferenceAdapter, defaultLayout, windowHost }}` with `createBrowserPreferenceAdapter` and `createNamedSlotLayout` |
| Imperative dock requests | `src/App.tsx` | `dockCommand` (`activate`, `reset`) with a fresh `requestId` per request, and `onDockCommandResult` surfacing a `rejected` status as an error toast |
| One action catalog | `src/App.tsx` | `ActionPresentation[]` resolved by both `MenuDefinition[]` and the Cmd/Ctrl+K palette; `disabled`/`disabledReason` on the secondary-window-only action |
| Settings | `src/App.tsx` | `SettingsRegistration` with a device-scoped `enum` theme field bound through `appearance.onValueChange` |
| Theming and toasts | `src/App.tsx` | `ThemeProvider` wrapping the shell so portaled dialogs get root tokens; `ToastProvider` + `useToast` |
| Window host bootstrap | `src/host.ts`, `src/main.tsx` | `createTauriWindowHost` natively and `createBrowserWindowHost` in a browser, created **once** before React mounts so StrictMode cannot replay it; `captureLayout`, `dispose()` on unload |
| Panel transfer | `src/App.tsx` | `acceptPanels()` in a secondary window once the shell is mounted, and an explicit `returnToMain()` action |

`src/App.tsx` also shows the failure paths worth copying: a window host that fails to
construct is not fatal (the shell still runs single-window, with a warning toast), and a
rejected dock command is reported to the operator instead of being swallowed.

## Requirements

Node 24.15 or newer, matching the library's tooling baseline. Native runs additionally
need a Rust toolchain and the [Tauri 2 system prerequisites](https://tauri.app/start/prerequisites/).

## Run it in the browser

From the repository root, build the library once so its `dist/` entrypoints exist:

```sh
npm ci
npm run build
```

Then, in this directory:

```sh
npm install
npm run dev
```

Vite serves on `http://127.0.0.1:1420`. In a browser the app uses
`createBrowserWindowHost`, whose same-origin popup broker depends on the original opener;
docking to a new window opens a popup rather than an OS window.

## Run it natively

```sh
npm run desktop        # tauri dev
npm run desktop:build  # tauri build
```

`tauri dev` runs `npm run dev` for you via `beforeDevCommand`. Native runs get real
additional OS windows and acknowledged panel ownership transfers through the shared
Tauri plugin.

## Tauri capability wiring

Three pieces are required, and all three are in `src-tauri/`:

1. **Install the plugin** — `src/lib.rs` adds `.plugin(tools_frontend_host_tauri::init())`
   to the Tauri builder.
2. **Permit the plugin in every window** — `capabilities/shared-window-host.json` grants
   `tools-frontend-host:default`. The `windows` list must cover both the initial window
   and the generated secondaries, hence `["main", "host-*"]`. A capability scoped to
   `main` alone leaves every drag-out window unable to talk to the host.
3. **Permit core APIs in every window** — `capabilities/default.json` applies
   `core:default` over the same `["main", "host-*"]` list.

Secondary windows load the same frontend entrypoint, so `src/host.ts` branches on
`__TAURI_INTERNALS__` rather than on which window it is in, and `src/App.tsx` reads
`host.identity.secondary` to decide whether to call `acceptPanels()`.

## How this example depends on the library

Inside this repository the example consumes the checkout it lives in:

```json
{ "@jethac/tools-frontend-stack": "file:../.." }
```

```toml
tools-frontend-host-tauri = { path = "../../../crates/tools-frontend-host-tauri" }
```

That keeps the example honest — it compiles against the code in the same commit, so an
API change that breaks it breaks it immediately. A `file:` dependency is a symlink and
does **not** run the library's `prepare` script, which is why the root `npm run build`
above is a prerequisite.

A real consumer does not write that. It pins one reviewed commit in both ecosystems:

```json
{
  "dependencies": {
    "@jethac/tools-frontend-stack": "git+https://github.com/jethac/tools-frontend-stack.git#FULL_COMMIT_SHA",
    "react": "19.2.8",
    "react-dom": "19.2.8"
  }
}
```

```toml
[dependencies]
tools-frontend-host-tauri = { git = "https://github.com/jethac/tools-frontend-stack.git", rev = "FULL_COMMIT_SHA" }
```

Use the same 40-character SHA in both, and commit the resulting `package-lock.json` and
`Cargo.lock`. The npm Git dependency *does* run `prepare` and builds its own ESM and
declaration outputs. See [adoption](../../docs/adoption.md) for the full pinning rules and
the consumer acceptance gate.

## Further reading

- [Adoption and app boundaries](../../docs/adoption.md) — pinning, registration, contract resources
- [Docking status](../../docs/docking-status.md) — layout model, dock commands, saved layouts
- [Native host integration](../../docs/window-host-status.md) — native IDs, limits, restart recovery, unsupported transfer paths
