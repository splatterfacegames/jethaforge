# Third-party notices

Licences of third-party software and assets distributed in this repository or
linked into its build outputs, beyond ordinary package-manager dependencies
(which carry their own licence metadata).

## Slint (Rust crate `tools-frontend-slint` and applications built with it)

`crates/tools-frontend-slint` and everything built on it (for example
`examples/slint-shell` and Atelier) use the Slint toolkit, from the
[jethac/slint](https://github.com/jethac/slint) fork of
[slint-ui/slint](https://github.com/slint-ui/slint), under the **Slint
Royalty-free Desktop, Mobile, and Web Applications License, version 2.0**.
The full text is in
[`crates/tools-frontend-slint/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md`](crates/tools-frontend-slint/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md).

What this means for applications:

- **Attribution.** Section 2(a) requires the `AboutSlint` widget in an About
  screen or dialog that is reachable from the application's top-level menu.
  The shell's About dialog shows it; keep that dialog reachable from a menu.
- **Desktop only.** This shell targets desktop applications. The licence
  excludes embedded systems.
- **No exposing Slint's API.** An application may not expose Slint's APIs to
  its users, for example through a plugin interface.
- Keep Slint's licence notices in its source code.

## Inter (font bundled by `tools-frontend-slint`)

`crates/tools-frontend-slint/ui/fonts/InterVariable.ttf` is Inter 4.1,
Copyright (c) 2016 The Inter Project Authors, licensed under the
**SIL Open Font License 1.1**. The text is in
[`crates/tools-frontend-slint/ui/fonts/OFL.txt`](crates/tools-frontend-slint/ui/fonts/OFL.txt).
The OFL lets us bundle, embed and redistribute the font with software, provided
that the font is not sold on its own and the licence text accompanies it. The
file is unmodified, so the Reserved Font Name terms don't apply.

## Lucide icons

`crates/tools-frontend-slint/ui/icons/*.svg` are generated from
`lucide-react` 1.41.0 (the version `packages/ui` uses) under the **ISC
licence**; see [`crates/tools-frontend-slint/ui/icons/LICENSE`](crates/tools-frontend-slint/ui/icons/LICENSE).
