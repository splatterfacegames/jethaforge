# Thread map example

The Story Lines design's sample story ("The Drowned Bell": six threads over
24 chapters, writing at chapter 16) drawn with the shell's `ThreadMap`. The
story is data in `ui/app.slint`; the map draws it and handles the pointer,
the keyboard and the screen reader. See "Thread map" in
`crates/tools-frontend-slint/README.md`.

```sh
cd crates/tools-frontend-slint
cargo run --release -p slint-thread-map
```

Options: `--light`, `--zoom <factor>`, `--select <id>`,
`--screenshot <file.png>` (write a picture and quit), `--hold <seconds>`.

Keys: Tab into the map; Left and Right along a thread; Up and Down between
threads; Home and End; Enter; Shift+F10. The line under the map shows what
the app was told.

Checks with real input (Windows): `tools/ui-harness/checks/map-keys.ps1` and
`Test-Nvda.ps1 -Steps tools/ui-harness/checks/map-nvda.psd1`.
