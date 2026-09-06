# Shared docking, saved layouts and hotbox work order

User explicitly requests Photoshop/Maya-style subwindows, movable viewports, saved layouts, Space maximize/restore and a Maya-style hotbox. Implement this in the shared library; Atelier only registers its panels/actions/layout preset.

Own `packages/ui/src/docking/`, integration in `WorkspaceShell.tsx`/`index.ts`, additive docking styles preferably in an owned CSS file, tests and `docs/docking-status.md`. Prior menus/settings owner has frozen its files. Do not rewrite their APIs. Root owns manifests and application integration.

## Layout model and real interaction

Provide a versioned serializable layout tree supporting split nodes (horizontal/vertical ratios) and tab groups with stable panel IDs plus floating subwindow rectangles. Registered panels supply title, content and minimum size. Users can drag panel headers/tabs to center/tab, edge/split targets, swap/move viewports, float panels within the application, resize split/floating windows, and redock them. Render visible docking/drop affordances. Keep every registered viewport's content instance stable across moves/maximize if feasible: calculate panel rectangles and render stable keyed panel hosts instead of remounting WebGL resources on each drag. Do not commit a new saved layout on every pointermove.

Add accessible keyboard/button move/dock/float options, active-tab focus and safe fallback when a registration is missing. Validate/clamp saved data, ratios, dimensions, unknown IDs and window bounds; malformed/cyclic/duplicate layouts fail safely. Resizing must respect minima where the display permits, with explicit narrow-display behavior. Float is an in-app subwindow; native separate OS windows are outside this task and must be labelled as such.

## Persistence

Expose named save/load/rename/delete/reset layouts through a common UI registration and versioned app-namespaced adapter. Use the shared preference storage infrastructure where appropriate or a narrowly scoped generic layout adapter; avoid application-specific localStorage keys. Keep panel identifiers stable; active document/source/history remain separate from layout preferences. Restore a saved layout safely on a different display size. Provide actual WorkspaceShell layout controls; a model API without interactive consumer controls is insufficient.

## Space and hotbox

Tap Space while a viewport owns pointer/focus context toggles that viewport's maximized presentation and restores the exact previous layout on the next tap. Hold Space (default 250 ms, configurable) opens a pointer-centered hotbox and suppresses the tap toggle. The hotbox uses the existing app menus and shared action catalog; no duplicate command handlers. Click a menu/action while holding; release Space or Escape closes it. Keep overlay within viewport/window bounds. Never activate from text inputs, contenteditable, dialogs, existing menus, IME composition or modified Space. Ignore key repeat. Restore prior focus after closing. Pointer context must resolve an explicit registered viewport, not any panel with a similar title.

## API compatibility and tests

Preserve WorkspaceShell's existing named slots; adapt them to a default layout internally and accept new general panel/layout registrations for other apps. Publish props/types early for root consumer wiring. Write tests first for immutable tree moves/tab/split/float, save/reload with invalid data, preserved pane identity, keyboard dock/resize, maximize/restore, tap-versus-hold timing, repeat/IME/text-input exclusion and shared hotbox action callback identity. Run library tests/typecheck. Root verifies actual browser drag/render behavior in Atelier. Report precise supported behavior and unimplemented subwindow capabilities.
