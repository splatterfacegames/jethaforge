# Docking commands

`DockWorkspace` accepts presentation-only commands from its host application. The command is not a routing or ownership API; the workspace applies it only to panels that are registered and currently owned by that workspace.

```tsx
import type { DockCommand, DockCommandResult } from "@tools-frontend/ui";

const command: DockCommand = {
  requestId: "route-42", // non-empty ASCII, at most 128 bytes; unique while mounted
  kind: "activate",
  panelId: "inspector",
};

<WorkspaceShell
  panels={panels}
  actions={actions}
  dockCommand={command}
  onDockCommandResult={(result: DockCommandResult) => {
    if (result.status === "rejected") reportNavigationFailure(result.error);
  }}
/>;
```

The supported commands are:

- `activate` selects the requested registered and owned panel. It preserves the existing split geometry, floating windows, and named layouts and does not move keyboard focus.
- `reset` restores the registration's current default layout and clears the selected named-layout marker while retaining all saved named layouts.

Commands are observed by `requestId`. Re-rendering the same request does not repeat it. A command received before persistence or ownership initialization is held until both are ready. If a newer command arrives while one is pending, the older command receives `superseded`. Each request receives one `applied` or `rejected` result; invalid IDs, unknown panels, and panels not owned by the workspace are rejected. The implementation retains only the current observed ID, one pending command, and the last result.

`WorkspaceShell` forwards `dockCommand` and `onDockCommandResult` to its live `DockWorkspace`. Applications should issue a fresh request ID for each activation or reset and should not reuse IDs during one mounted shell.

## Recovery warning for unavailable saved panels

Saved version-1 layout data is normalized against the current registration. To report a generic recovery warning when a valid saved current or named layout refers to unavailable panels, opt in on the docking registration:

```tsx
const docking = {
  appId: "gameqa",
  preferenceAdapter,
  reportUnknownPanels: true,
};
```

`loadLayoutLibrary` still returns the usable normalized layout and puts the safe message in its existing `error` field. The warning does not include stored panel IDs or saved text. The default remains silent for backward compatibility. Corrupt or unavailable storage continues to return its explicit error and fallback layouts, and reading never writes storage.
