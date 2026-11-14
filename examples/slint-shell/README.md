# slint-shell example

Every `tools-frontend-slint` component in one Slint app.

- **Shell:** `WorkspaceShell` with menus (including "Move to new window" for
  every panel), the command palette (Ctrl+K), settings (theme preview,
  persisted to a JSON file), toasts, context menus, `Modal`, `ConfirmModal`
  and an About dialog with the `AboutSlint` credit.
- **Docking:** six panels in WorkspaceShell's default layout. Drag a tab to
  dock it, float it, or drop it outside the window to open it in a new
  native window for the same project. Close that window to give the panel
  back. Tap Space over a viewport to maximise it; hold Space for the hotbox.
- **Viewports:** a 3D viewport (a cube and a sphere, picking, orbit) and a 2D
  plan (fills with holes, strokes, control points, picking), drawn with wgpu
  30 on the device the app created and shared with Slint. Each one also
  draws a buffer the app uploaded itself: a ring of triangles in 3D and a
  dimension line in 2D, `vec4<f32>` positions drawn straight from the GPU
  buffer.

Build and run it from the Slint crate's workspace:

```sh
cargo run --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-shell-example
```

Options:
- `--dark`: start in the dark theme.
- `--screenshot <file.png>`: save the main window once and quit.
- `--bench <frames>`: orbit the 3D viewport and print frame timings.
