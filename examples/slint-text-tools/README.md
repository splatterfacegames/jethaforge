# slint-text-tools spike

A throwaway app that runs the Slint shell against what a text tool needs.
The write-up, with results and the verdict, is
[docs/slint-text-tools.md](../../docs/slint-text-tools.md).

- **Scene** (left): a `ProseEditor` holding a generated scene of about 6,000
  words in English, Japanese and mixed script, with inline marks: glossary
  hits (green underline), misspellings from the system's spell checker (red wavy underline, corrections in the context menu), doubled spaces (amber) and
  `[[marker-N]]` links.
- **Segments** (right): a virtualized `ListView` over 50,000 segments, each
  row with a status dot, the marked source, the target and its tag chips. The
  model builds a row only when Slint asks for it.
- **Target** (bottom right): a `ProseEditor` on the current segment.

Run it from the Slint crate's workspace:

```sh
cargo run --release --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-text-tools-spike
```

Options:
- `--dark`: start in the dark theme.
- `--rows <n>`, `--words <n>`: segment count and scene length.
- `--bench <dir>`: run the scripted measurements, write `report.txt` and
  screenshots into `<dir>`, and quit.
- `--hold <seconds>`: quit after that long.

## Keys

| Key | Action |
| --- | --- |
| Ctrl+K | Command palette |
| Ctrl+E / Ctrl+G / Ctrl+T | Focus the scene, the grid, the target |
| F8 | Select the next mark in the scene |
| F12 | Say what is marked under the caret |
| Ctrl+M | Toggle inline marks |
| Ctrl+Shift+D | Toggle the theme |
| ↑ ↓ PgUp PgDn Home End | Move in the grid |
| Enter (grid) / Esc (target) | Edit the target / back to the grid |
| Ctrl+Enter | Confirm the segment and go to the next |
| Alt+↓ / Alt+↑ | Next / previous segment from anywhere |
| Ctrl+S | "Save" (a toast) |

Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z undo and redo in either editor.

## What UI Automation sees

`tools/uia-dump.ps1` prints the accessibility tree Windows exposes for a
running window: control types, names, patterns, and each text field's text,
selection and caret.

```sh
target/release/slint-text-tools-spike.exe --hold 60 &
powershell -NoProfile -File examples/slint-text-tools/tools/uia-dump.ps1 -ProcessId <pid>
```
