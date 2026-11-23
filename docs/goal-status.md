# GOAL status: jethaForge lane

Living status for the plan in `B:\docs\notes\GOAL.md` (finish Byron and
Housecat on the jethaForge Slint shell). This lane owns jethaForge: step 0
(its part) and step 1 (the Slint text-tools spike), then shell gaps the app
lanes report.

- Branches: `slint/text-tools` (merged as PR #66, main `f32c66f`), then
  `tools/ui-harness`. Fork work is on `jethac/slint` branch
  `text/undoable-insert-incremental-shaping`.
- Build output goes to `D:\build\jethaforge\<name>` with `CARGO_TARGET_DIR`
  (B: filled up on 2026-11-23).
- Lane agent: `jethaforge`. Coordinator: the main session. Messages go through
  SendMessage (the agent-bus topic `6cd9e12930` was dropped on 2026-11-23
  because all lanes shared one MCP session; reclaim token for the name
  `jethaforge` there: `3e08ef0621d3413caf821dcb737a54c0`).
- Rules: branches and PRs are fine. No merge to main, force-push, remote
  branch deletion, issue closing or settings change without the coordinator's OK.

## Step 0: housekeeping

| Item | State | Evidence |
| --- | --- | --- |
| Pull local `main` | Done | `git merge --ff-only origin/main`: `2354b82` to `f46989f` (31 commits). `.claude/` left untracked. |
| `slint/docking-model` | Nothing to merge | Already on main as `0e5cbc4` (see below). |
| `slint/viewport-math` | Nothing to merge | Already on main as `1337a9c` (see below). |

Both branches were cut from the old crate skeleton `fe974d8` and later landed
on main as rebased commits with the same author, date and subject. Checked
with:

```sh
for p in "0245ef0 0e5cbc4" "131735a 1337a9c"; do set -- $p
  git diff --stat $1 $2 -- $(git diff --name-only $1^ $1); done
```

For `0245ef0` against `0e5cbc4` the only file that differs is `src/lib.rs`
(main's has grown). For `131735a` against `1337a9c` it is `lib.rs`,
`Cargo.toml` and `Cargo.lock`, for the same reason. Every file the branches
add under `src/docking/`, `src/viewport/` and `src/preferences.rs` is
byte-identical to the merged commit. `git cherry` still lists them only
because the changed context gives a different patch id.

Neither branch was on `origin`. With the coordinator's OK (2026-11-23) the
local branches `slint/docking-model`, `slint/viewport-math` and
`worktree-agent-*` and their two worktrees under `.claude/worktrees/` were
removed. The copies on the `strix` remote were left alone.

## Step 1: Slint text-tools spike

See `docs/slint-text-tools.md` for the write-up and verdict. Evidence and
commands are in the sections below.

Verdict: **go, with caveats** (2026-11-23). The caveats are typing cost on
long text and programmatic edits not being undoable, both being fixed in the
fork. The real IME and a real screen reader are now checked automatically
(see "Automated IME and screen reader checks" below).

| Checklist item (GOAL.md step 1) | State | Evidence |
| --- | --- | --- |
| Long-form prose editing | Measured; works, lags past about 2,000 words | `report.txt` editor phases, `typing-sweep.txt`, tests `prose_editor_*` |
| IME, CJK, mixed scripts | Real Microsoft Japanese IME driven by the harness: passes. Composition path also unit tested | `ime-scene.txt`, `ime-target.txt`, tests `ime_composition_*`, `prose_editor_takes_mixed_scripts_*` |
| 50k-row segment grid with tag chips and status | Measured; works | `report.txt` grid phases |
| Inline marks | Measured; overlay matches the plain text pixel for pixel | `report.txt` overlay lines, `marks.rs` tests |
| Keyboard-first workflow | Tested; shortcut dispatch was missing and is fixed | tests `action_shortcuts_*`, `tab_leaves_*`, `shortcuts.rs` tests |
| Windows accessibility | NVDA run by the harness: passes, one known gap (word movement). UIA tree dumped | `nvda.txt`, `nvda-speech.txt`, `uia-tree.txt` |
| Write-up | Done | `docs/slint-text-tools.md` |
| Shell fixes | Done on this branch | see "What the shell gained" in the write-up |

Evidence files are in `docs/evidence/slint-text-tools/`.

### Commands run and their results

All from `crates/tools-frontend-slint` on Windows 11 (Xeon W-2135), rustc
1.98.1, while the other two lanes were also building on the machine.

```text
$ cargo test --workspace --locked
test result: ok. 179 passed; 0 failed; 0 ignored      (tools-frontend-slint lib)
test result: ok. 1 passed; 0 failed; 0 ignored        (tests/tokens.rs)

$ cargo clippy --workspace --all-targets --locked -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s)      (no warnings)

$ cargo build --release --locked -p slint-text-tools-spike
Finished `release` profile [optimized] target(s)      (28 MB executable)

$ target/release/slint-text-tools-spike --bench ../../docs/evidence/slint-text-tools
exit 0; wrote report.txt, spike-light.png, spike-dark.png
```

The first `cargo test` on this machine was a cold build and took 12 min 19 s.
It ran against this branch's sources, not a clean `origin/main`: the branch's
first edits landed while it was compiling. There is no separate baseline run
of `main`; the 159 tests that exist on `main` are among the 179 and pass.

Key lines of `report.txt` (the last of five full runs; medians):

```text
scene: 6015 words, 35186 chars, 38048 bytes, 120 paragraphs
segments: 50000 rows, 8.0 MB of Rust data (strings + structs)
scene marks: 402 found and styled in about 2 ms
memory after the lazy 50k-row model and the scene are set: 15.2 MB private
[editor: type 200 Latin characters mid-scene, marks off]   input 23.08 ms, render 2.98 ms
[editor: type 200 Latin characters mid-scene, marks on]    input 22.53 ms, render 23.96 ms
[editor: type 200 Japanese characters mid-scene, marks on] input 35.23 ms, render 37.55 ms
[editor: wheel scroll 300 x 60px, marks on]                input 1.22 ms,  render 4.30 ms
[grid: wheel scroll 300 x 96px (3 rows a frame)]           input 1.13 ms,  render 5.42 ms, 3.0 rows built a frame
[grid: jump to a far offset every frame x200]              render 8.69 ms, 17.9 rows built a frame
[grid: arrow Down x200 (selection moves, target loads)]    input 0.95 ms,  render 5.11 ms
overlay alignment at scroll 0px: 0 of 115687 text pixels differ
overlay alignment at scroll 12717px: 0 of 120164 text pixels differ
eager model: 50000 rows built in 379 ms; +32.3 MB
memory at the end of the run: 290.5 MB private
```

Across the five runs the 6,000-word typing medians ranged from 23 to 46 ms
(marks off) because of the load on the machine. The write-up gives the range.
The "frame interval" lines in `report.txt` include the bench's own pacing and
are not used as results; "input handling" and "render" are CPU times.

`uia-tree.txt` was produced with:

```sh
target/release/slint-text-tools-spike --hold 40 &
powershell -NoProfile -ExecutionPolicy Bypass -File examples/slint-text-tools/tools/uia-dump.ps1 -ProcessId <pid> -MaxChildren 30
```

### Automated IME and screen reader checks (2026-11-23)

Jetha asked for the manual checklist to be replaced by tests. The harness is
`tools/ui-harness` (PowerShell; README there). Preconditions found on this
machine: Japanese (`ja`, layout 0411 with the Microsoft IME) was already in
the user's language list, so nothing was installed and no administrator was
needed; NVDA 2026.3.1 was downloaded from NV Access's GitHub release,
its Authenticode signature checked (Valid, CN=NV Access Limited), and
unpacked as a portable copy under `%LOCALAPPDATA%\ui-harness\nvda`.

```text
$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/ui-harness/checks/run-spike-checks.ps1 \
      -Exe D:\build\jethaforge\tools-frontend-slint\release\slint-text-tools-spike.exe
== Japanese IME, scene editor     17 passed, 0 failed
== Japanese IME, target editor    11 passed, 0 failed
== NVDA                           43 passed, 0 failed   (1 known gap: word movement)
0 check(s) failed in total
```

The first NVDA run failed on real defects, which are fixed on the branch:
the grid, the palette and the menus said nothing as the highlight moved
(`Announcement`), and Tab into an editor selected its whole text
(`ProseEditor`). After the fixes: `cargo test --workspace --locked` 181
passed; the run above.

### Not done, and why

- **Parts of the old manual list with no automated check yet:** the IME
  candidate window's position, reconversion, Chinese and Korean input, emoji
  and combining sequences, Narrator and JAWS. See the write-up.
- **Fork changes** beyond the two in progress (finer undo steps, text
  decorations, Windows word movement). Specified in the write-up.
- **Variable-height grid rows, atomic tags, spell checking, find and
  replace, an editor context menu.** Listed as gaps; to be built when an app
  lane asks.

## Step 2 onward: serving the app lanes

Shell gaps reported by `byron` and `housecat` are implemented here as PRs.

| Request | From | State |
| --- | --- | --- |
| Consumer builds fail unless they use this crate's lockfile; pin the fragile versions or document it | housecat | Answered and documented (crate README, "Depending on the crate from another repository"). Cause: a lockfile shared with Tauri pairs `prettyplease` 0.2 with `syn` 3 under `bindgen`, and splits the `windows` version under `wgpu-hal`. Not fixable by pins in this crate. Evidence: a scratch standalone consumer with no lockfile ran `cargo build` to `Finished` on Windows; `bindgen` 0.73.2 alone compiles with prettyplease 0.3.0 + syn 3.0.10 and with 0.2.37 + 2.0.119, and fails with 0.2.37 + 3.0.10. |
| Insert at the caret that keeps undo (`replace-selection`, `replace-range`) | housecat, byron | Written and tested in the fork branch; reaches the apps with the repin PR. |
| Typing lag on long scenes; inputs for the fix (scene sizes, one long paragraph, CJK) | byron | Paragraph reuse written and unit tested in the fork branch; typing sweep before and after still to run. |
| Toast text wraps in the middle of a word | byron | Fixed on `tools/ui-harness` (`ToastCard` used char-wrap). |
| `Label` has no wrap; subtle danger and warning tokens or a banner | byron | README note added; tokens or `Banner` not started. |
| Deleting an inline tag as one unit | housecat | Noted; shell work in `ProseEditor`; not started, wanted before Housecat's editor slice. |

## Pull requests

| PR | Branch | State |
| --- | --- | --- |
| [#66](https://github.com/splatterfacegames/jethaforge/pull/66) | `slint/text-tools` | Merged 2026-11-23 with the coordinator's OK, CI green on all five jobs. Main is `f32c66fa7da728abe58bead6c12b682ee2d779b0`; the branch is deleted. |

Apps pin the shell by git revision: main `f32c66f` or later.
