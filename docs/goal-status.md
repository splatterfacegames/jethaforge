# GOAL status: jethaForge lane

Living status for the plan in `B:\docs\notes\GOAL.md` (finish Byron and
Housecat on the jethaForge Slint shell). This lane owns jethaForge: step 0
(its part) and step 1 (the Slint text-tools spike), then shell gaps the app
lanes report.

- Branches: all merged. `slint/text-tools` (PR #66), `tools/ui-harness`
  (PR #67) and `slint/repin-text-fork` (PR #68) are on main and deleted.
  Fork work is on `jethac/slint` branch
  `text/undoable-insert-incremental-shaping`, which must not be deleted: this
  crate pins a commit on it.
- Merging: Jetha gave standing authorization on 2026-11-23 to merge this
  lane's own PRs on local gates, with the evidence in the PR or merge commit,
  without waiting for queued CI. Still no force-push to a default branch.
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
| IME, CJK, mixed scripts | The real Japanese IME driven by the harness (Google Japanese Input: see the correction under gap 5): passes. Composition path also unit tested | `ime-scene.txt`, `ime-target.txt`, tests `ime_composition_*`, `prose_editor_takes_mixed_scripts_*` |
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
machine: Japanese (`ja`, layout 0411; its IME is Google Japanese Input, not Microsoft's as first written) was already in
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

Rerun on the repinned build (`jethac/slint` `cf25089`, branch
`slint/repin-text-fork`): IME 17 and 11 pass, NVDA 44 of 44 with no known
gap left (Ctrl+Right now reads the word arrived at);
`cargo test --workspace --locked` 182 passed; clippy `-D warnings` clean.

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
| Insert at the caret that keeps undo (`replace-selection`, `replace-range`) | housecat, byron | Done in `jethac/slint` PR #80 and on `ProseEditor`; in the repin PR. |
| Typing lag on long scenes; inputs for the fix (scene sizes, one long paragraph, CJK) | byron | Done in `jethac/slint` PR #80: 12,000 words from about 101 ms a key to about 17, Japanese 20,000 characters from 89 to 14. One 5,000-character Japanese paragraph is unchanged at about 24. `typing-before-after.txt`. |
| Harness lock taken over while its holder was alive | housecat (found), jethaforge | Fixed in `627fcdc`: takeover needs the lock to be over ten minutes old as well. Why the holder process was not visible to the other lane is not known. |
| `powershell -File` does not pass an argument array from Git Bash | byron | Documented in the harness README. |
| Toast text wraps in the middle of a word | byron | Fixed on `tools/ui-harness` (`ToastCard` used char-wrap). |
| `Label` has no wrap; subtle danger and warning tokens or a banner | byron | README note added; tokens or `Banner` not started. |
| Deleting an inline tag as one unit | housecat | Noted; shell work in `ProseEditor`; not started, wanted before Housecat's editor slice. |

## Shell gaps ordered by the coordinator (2026-11-23)

In this order; each gets tests and real-input harness checks and merges on
its gates.

| # | Gap | State |
| --- | --- | --- |
| 1 | Editor context menu and find and replace (regex, match case, replace as one undo step) | Done. `ProseEditor` has both; `find.rs`. Gates: 190 crate tests, clippy clean, `spike-editor.ps1` 26 of 26 with real keys and a real right click, NVDA 54 of 54. The real-input run found two bugs the unit tests had not: a `StyledText` under the text swallowed the right click, and the match selected on Ctrl+F was dropped when the focus moved to the find field. Replace all is Ctrl+Alt+Enter because Ctrl+Enter is an app shortcut in the spike (and in Housecat). |
| 2 | Mark styles: wavy underline, background highlight, hover and click on a mark, marks exposed to screen readers | Done. `ProseEditor.decorations` (`EditorMark`, `MarkStyle`, `editor_marks!`), drawn from the text's own layout through three `TextInput` queries added in the fork (`jethac/slint` PR #81, merged, pinned as `53d838e`, since moved on). Gates: 191 crate tests, clippy clean, `spike-marks.ps1` 12 of 12 with the real mouse (tooltip on hover, click on a link, caret placement, the mark under the caret), NVDA announcing the mark the caret enters. Typing in the 6,000-word scene with 402 decorations: 6.2 ms + 4.1 ms a key. |
| 3 | Spell checking (ISpellChecker on Windows, Hunspell elsewhere), per language | Done. `spell.rs`: `SpellSession`, `SpellChecker`, `DictionaryChecker` (Hunspell dictionaries through the `spellbook` crate), the Windows checker, `spell_menu!`; `ProseEditor` gained `context-menu-opening(offset)`, moves the caret to a right click, and opens the menu when the button comes up. After review (four findings on PR #73, all fixed in #74): a right click inside a selection reports the click's offset, not the caret's; dictionaries in legacy encodings are read (`SET` line, `encoding_rs`); a hyphenated word the dictionary has whole is accepted; the spike offers no corrections inside a glossary term. Gates: 201 crate tests, clippy clean, `spike-spell.ps1` 23 of 23 with the real mouse against the Windows checker (en-GB). Japanese is not flagged because text in scripts without word spaces is never given to a checker. The full real-input suite passed after it (IME 17 and 11, editor 26, decorations 12, spelling 23, NVDA 55 of 55 on two of three runs; the third lost a Ctrl+Home while another lane was building and failed 2 steps). Cost, on a busy machine: 217 ms to check a 6,000-word scene once, then a median 5 to 8 ms per key for the paragraph being typed in (0.5 to 0.8 ms without spelling); an app that minds can check on a short idle timer. Not checked: the Hunspell path against a real system dictionary (no Linux or macOS run); "Add to the dictionary" with real input (it would write to Jetha's own dictionary). Found on the way: a Slint popup loses a press that arrives in the same instant as the pointer's jump to it after the window had the pointer; a hand never does that, so the harness's click now moves, waits 80 ms, then presses. |
| 4 | Atomic inline tags in the editor | Done. `Mark::atomic()` and `EditorMark.atomic`: `ProseEditor` keeps the caret and the ends of a selection out of such a mark, the arrow keys step over it, and Backspace or Delete beside it removes all of it as one undo step. The lookup is a `ShellRuntime` callback, so `EditorMark` and `MarkStyle` moved to `ui/marks.slint` and every app's root `.slint` must export them (a compile error names them otherwise). Gates: 201 crate tests, clippy clean, `spike-tags.ps1` 14 of 14 with real keys and a real click on two of three runs; on the first run the click did not land (caret stayed at 0, nothing typed) and I could not reproduce it. The full real-input suite on the final build: IME 17 and 11, editor 26, decorations 12, spelling 23, tags 14, all pass; NVDA 55 of 55 on two of five runs, the other three failing 1 to 3 steps with the machine at 100% CPU from other lanes' builds (a Ctrl+Home or Ctrl+Right that NVDA read late or not at all; a pause between chords did not help and was taken out again). Review of PR #74 found five things; four are fixed in #75: Ctrl+Delete and Ctrl+Backspace could take part of a tag (they now stop at it), hiding marks in the spike switched tag protection off (`show-decorations`), a click just inside a tag from beside it crossed to the far side (only an arrow key crosses now), and a lowercase language tag did not find its Hunspell dictionary. Not fixed: Find shows a match inside a tag by selecting the tag and cannot replace it alone; a middle-click paste on Linux can land inside a tag. Limits: Replace all can still rewrite text inside a tag; tags cannot be dragged (the editor has no drag and drop of text at all), so a tag moves by cut and paste. |
| 5 | Harness: Chinese and Korean IMEs, emoji and combining sequences, the candidate window's position | Done except Chinese. **Correction:** the Japanese IME on this machine is Google Japanese Input; every earlier "Microsoft IME" result was against it. Microsoft's Japanese IME is not enabled for the user. **Candidate list:** `Test-Ime.ps1` finds Google's candidate window and checks it opens at the caret. It found a bug: after a switch of input language the list did not open until the caret had moved. Fixed in the fork (`jethac/slint` PR #82, pinned as `3818b09` after PR #83 limited the fix to Windows); both editors pass, 20 and 17 checks. **Korean:** `Test-ImeKorean.ps1` adds Korean to the user's input languages for the length of the check (no administrator) and takes it out again: 6 of 6. **Chinese:** not done. Microsoft Pinyin switches in but types Latin letters because its language feature is not installed; that is a Windows feature install, not attempted. **Emoji and combining sequences:** `Test-Clusters.ps1`, 26 of 26 with 4 known gaps. It found that Backspace left half of a flag or a family emoji; `ProseEditor` now removes such an emoji whole (202 crate tests). Known gap: emoji sent as Unicode key input are lost (winit takes each half of the pair as its own key); ones already in the text are fine. The check first pasted them; that was taken out, because on one run the paste took what someone had just copied and the restore then put older contents back over it: the harness no longer touches the clipboard. Also: decorations are hidden while an IME composes (they were drawn shifted), and the harness now puts the app window at the top left, because Windows opens each new window further down and right until part of it is off the screen. Side effects on the machine while finding this: a Chinese keyboard layout was loaded into the session by a probe and unloaded again; Google Japanese Input's candidate order for "nihongo" was changed by probes that cycled candidates, and the check now presses Space until the kanji shows. |
| 8 | Coordinator's queue of 2026-11-24: NVDA flake cause; atomic tags and Find; a map surface for Story Lines | (1) NVDA: cause found and fixed in the harness, see "NVDA failures" at the end of this page. (2) Atomic tags: Find and Replace pass over matches that touch a tag and say how many ("1 of 2, 2 in tags"; "Replaced 2, 2 in tags left"; "No results outside tags, 1 in tags"); text that arrives inside a tag (a middle-click paste on Linux, a drop) is moved to just after it. The second is unit tested with a direct insertion only: no Linux desktop was available to middle-click on. (3) Map surface: `ThreadMap` built on branch `shell/thread-map` to the API agreed with the Byron lane (lanes chosen by the map, `selected-thread`, Tab leaves, story vocabulary only from the app). Geometry and navigation in `threadmap.rs` (7 unit tests), three window tests (keys, screen reader exposure, clicks), the example `examples/slint-thread-map` with the design's sample story, checked against the design by eye in both themes. Real input on the example: `map-keys.ps1` 19 of 19, NVDA `map-nvda.psd1` 12 of 12 (`docs/evidence/thread-map/`). Then the rest (coordinator, 2026-11-24): zoom (`zoom`, Ctrl with plus, minus, 0 and the wheel), putting an idea on the map with the keyboard (`start-placing`, `placed`) or by dragging it from the app (`accept-drops`, `dropped`), and `ThreadGrid`, the same records as a chapter by thread table sharing the map's selection. Review of the first version fixed: a click selects a thread only on its line, not anywhere on its row; a right click on a thread's name asks for its menu; thread names sit under the marks and closer to their line when zoomed out. Gates: 231 crate tests; real input on the example `map-keys.ps1` 36 of 36 (keys, clicks, zoom, placing, a real mouse drag, the grid), NVDA `map-nvda.psd1` 19 of 19. Injected-Ctrl loss reported by Housecat: looked into, not a shell defect (a real Ctrl held across a window switch is still Ctrl, checked with real input); the likely cause on its side is `has-focus` being false while the window is inactive. |
| 6 | Lane reports: Modal and Escape, field names for screen readers, palette Enter | Done. A `Modal` now closes on Escape whichever control inside it has the focus (the dialog sits inside the Escape scope; reported by housecat). `TextField` and `TextArea` put their label, placeholder and helper text on the input that takes the focus, so NVDA says the name instead of "edit, blank" (reported by byron). Enter in the command palette runs the first match when nothing is highlighted (both lanes worked around it). Enter on the Close button still closes (review of #76). Gates: 208 crate tests, clippy clean, NVDA 55 of 55 on the spike before the review fix. The rest is on branch `shell/modal-focus`: `Modal.content-takes-focus` (a content component focuses its own field as the modal opens); Find and Replace pass over matches that touch an atomic tag; and shortcuts keep working after the focused control is removed, through a fork change (`jethac/slint` PR #84: key events go to what contained the focus when the focused item is gone). Review of the fork change found two faults, fixed before merging: a focus item that was hidden (not removed) forgot its ancestors, and a popup opened afterwards must keep its keys. Gates: 212 crate tests, clippy clean; fork `focus` 42, `text` 51, `input` 38, `popups` 51 cases; real-input suite on the final build: Google IME 23 and 17, Microsoft IME 18 and 12, Korean 6, clusters 26, editor 26, decorations 12, spelling 23, tags 14 all pass; NVDA 54 of 55, then 51 of 55, then 55 of 55 on three runs (a key NVDA did not pass on each time; different steps each run). |
| 7 | Harness: Microsoft's Japanese IME as well as Google Japanese Input (Jetha's decision, 2026-11-24) | Done. `Test-Ime.ps1 -JapaneseIme Microsoft` makes Microsoft's IME the only Japanese input method for the length of the check (`Set-HarnessInputMethod`, no administrator), runs the same steps, puts the user's list back and asserts it is as it was. Results: scene editor 18 of 18, target editor 12 of 12 (`ime-microsoft-scene.txt`, `ime-microsoft-target.txt`); the input list was en-US + ja with Google Japanese Input after every run. Two things differ from Google's IME: Microsoft's does not open for the IMM message and needs the IME-on key (the harness sends it), and its candidate list cannot be found, so where it opens is not checked. The first attempt failed 6 steps because the IME never opened; nothing was typed outside the test app. Review of #77 found that the input-language change was made outside the harness lock and was not undone if the check was interrupted during it; both fixed (`Save-HarnessInputLanguages` first and under the lock, restore before the lock is given up), and the Korean check uses the same. Rerun after that: Korean 7 of 7, Microsoft 12 of 12, list back each time. Chinese stays a known gap by decision: the Pinyin feature is not to be installed. |

Also done on request: the Tauri host plugin's file locations are configurable
(`init_with(HostOptions)`, PR #70, for Housecat's isolated runs).

## Fork work (`jethac/slint`), approved by the coordinator 2026-11-23

Branch `text/undoable-insert-incremental-shaping`, PR
[jethac/slint#80](https://github.com/jethac/slint/pull/80), tip `cf25089`.
Merged into the fork's master on 2026-11-23 as `94ac605`, on local gates
(listed in the merge commit). The branch is kept; jethaForge pins `cf25089`.

| Change | Tests run on Windows |
| --- | --- |
| Reuse the shaped paragraphs an edit leaves alone | `cargo test -p i-slint-core --lib`: 504 pass (3 new) |
| `TextInput.replace-selection()`, `replace-range()`; a replacement is one undo step; redo leaves the caret after the text | Rust driver, `SLINT_TEST_FILTER=text/`: 50 cases pass (new `replace_selection.slint`); interpreter driver: 46 pass |
| Ctrl+Right goes to the start of the next word on Windows | new `word_move.slint`, in the 50; `widgets/lineedit`, `textedit`, `spinbox` pass in four styles |

Also run for the fork, on the coordinator's request, before merging #80:

| Driver | Cases | Result |
| --- | --- | --- |
| C++ (MSVC, cmake from Visual Studio 2022, Qt backend off) | `text/` | 43 pass, 1 fail, 1 ignored. Both new cases pass. The failure, `text/embedded_glyphs` (MSVC C2466, a zero-size array in the generated code), fails the same way on the fork's master `d83d58e`, so it is not from this branch |
| C++ | `widgets/textedit`, `widgets/lineedit` (Fluent) | 4 pass |
| Node | `text/` and the cases without a style | 44 pass, 0 fail, 1 ignored |

Build-environment notes: `cmake` is not on PATH on this machine (used Visual
Studio's copy) and `pnpm` was not installed (provided by corepack shims in
`D:\build\jethaforge\corepack-bin`). Neither is a test failure. Not run: the
Python driver, the full suites, and any platform but Windows.

Typing sweep, before and after, back to back (`typing-before-after.txt`;
median ms per key, handling + next frame, marks on):

```text
scene                               before          after
2,000 words                         12.6 + 15.7     3.4 + 7.0
6,000 words                         28.5 + 30.9     4.4 + 5.6
12,000 words                        50.8 + 50.3     9.0 + 8.4
Japanese, 20,000 chars              43.9 + 45.3     6.1 + 7.8
one English paragraph, 5,000 chars   4.5 + 7.4      3.9 + 6.6
one Japanese paragraph, 5,000 chars  9.4 + 13.6     9.9 + 13.8
```

## Resumed 2026-11-25 (new jethaForge lane agent)

The run resumed after the usage-limit pause; this agent took over from the saved state above.

| Item | State | Evidence |
| --- | --- | --- |
| PR #80 `shell/thread-map` | Merged as `6ffe0ed` | The first CI run's Slint shell job failed on a `skia-bindings` binary download (curl error 6) with 222 crate tests passed; rerun green on all six checks. Byron lane told. |
| ThreadMap follow-up (zoom, placing or dropping an idea, `ThreadGrid`) | Merged as `53c1168` (PR #81), CI green on all six checks; Byron lane told | The previous agent's uncommitted work, reviewed and kept as `b7d90d6`. Rerun here: 231 crate tests, clippy clean, `map-keys.ps1` 36 of 36 (one earlier run stopped by the guard: another window over the click point). NVDA `map-nvda.psd1`: 19 of 19 from the previous agent on the same code; today's reruns are invalid: three were stopped by the foreground guard while the desktop was in use (a terminal kept taking the foreground), and on the fourth NVDA read another session's terminal output with the CPU at 100% (5 of 19). A rerun on a quiet machine is still owed. |
| Injected-Ctrl loss on foreground change (Housecat) | Settled, merged as `58b0caf` (PR #82): not lost by the shell; the real defect was Enter gated on `has-focus` | (1) Real-input check `checks/focus-modifiers.ps1`: Ctrl down by SendInput, a window of the harness's own takes the foreground, back, then A: Ctrl+A selects all, 10 of 10 at 300 ms away, 31 of 31 at 40 ms with no pause. Why: winit's Windows backend sends synthetic presses for held keys at `WM_SETFOCUS`. No fork change needed. (2) Window test: a whole chord dispatched in one call runs its shortcut while inactive, after reactivation, and with Ctrl cleared and re-sent. (3) Housecat's ctrl-loss log line showed control never unset, and found the real failure: plain Enter in the palette did nothing in an inactive window. Cause: the palette and the editor's find and replace fields ran Enter only `if field.has-focus`, and Slint sends the focus item `FocusOut(WindowActivation)` when the window deactivates, so `has-focus` is false while the field still gets the keys. Fixed: `SearchInput.accepted`, the fields act on Enter themselves, and the capture handler only records Shift or Ctrl+Alt. Two window tests reproduce it (both failed before the fix). Real input on the fixed build: `spike-editor.ps1` 26 of 26, `focus-modifiers.ps1` 10 of 10. |
| Harness | `PSModulePath` note | Started from a shell with PowerShell 7's `PSModulePath`, Windows PowerShell 5.1 cannot autoload `Import-PowerShellDataFile`, so `Test-Nvda.ps1` fails at once. Run it with `env -u PSModulePath`. In the README. |
| fmt | PR `chore/slint-fmt` | The Slint workspace was not rustfmt-clean (40 files) and CI did not run fmt for it. `cargo fmt --all` over it (formatting only) and a `cargo fmt --all -- --check` step in the Slint shell job. |
| Monitor list for Byron's B-49 (Map on the other monitor) | Merged as `d002950` (PR #83) | `windows::monitors(window)` (primary first, in the window's logical coordinates, through slint's `unstable-winit-030` accessor), `point_on_other_monitor`, and `WindowHost::detach_to` (a desktop point; `detach`'s point is a drop point inside the source window, which put a command-driven move off by the source window's position). 234 crate tests, clippy clean. `slint-shell-example --monitors` with real windows on two 4K monitors at 150%: the panel's window landed at exactly 2600,40 on the second monitor. Byron lane told. |
| Programmatic focus in an inactive window (Housecat, 2026-11-25) | Settled: not a shell defect | Reported: a form's field focused by `focus-input()` from a 30 ms timer, or `Modal.content-takes-focus`, did not get the keys in a window that never had the foreground. Two window tests (`a_modal_opened_in_an_inactive_window_still_takes_the_focus`, `a_focus_moved_from_a_timer_in_an_inactive_window_sticks`) show the shell moves the focus in an inactive window both ways. The cause was in Housecat's self-test: it typed as soon as the form appeared, under load before the 30 ms timer fired. Housecat switched to `content-takes-focus` with the field focusing itself in `init` (same event-loop turn as the open). The tests stay as regression tests. |
| PR #84 `chore/slint-fmt` | Merged as `9ba4f5f` | `cargo fmt --all` + CI formatting gate for `crates/tools-frontend-slint`. |
| PR #85 `shell/inactive-focus` | Merged as `cfcf7b7` | Added the two inactive-window focus regression tests above; CI green. |
| PR #86 `ds/design-system` | Merged as `e1db366` | Slint design system overhaul: semantic design tokens (light/dark + thread palette), 49 embedded Lucide SVG icons, 13 design-system components (`NavBar`, `SegmentedControl`, `PositionScrubber`, `Badge`, `StatusPill`, `Chip`, `Banner`, `CalloutCard`, `Card`, `CollapsibleSection`, `SplitHandle`, `HorizontalSplitPane`/`VerticalSplitPane`, `PathField`, `DiffBlock`, `InlineDiff`, `EmptyState`), `ThreadMap`/`ThreadGrid` polish (bands, writing position, kit bound cutoff, continuation chevrons, offstage/overdue styling & announcements), repinned `jethac/slint` to `769073f` (popup `init` focus preservation, `jethac/slint#85`), and `examples/slint-design-gallery`. All Devin Review findings fixed with regression tests; CI green. |
| Wave 3 QA verification (`e1db366`, 2026-11-26) | Release build verified; interactive `WinSta0\Default` NVDA rerun owed | `slint-thread-map.exe` built cleanly in release (`--locked`, `D:\build\qa\jethaforge\release\slint-thread-map.exe`, 24.6 MB). Automated workers run in an isolated `WinSta0\exebox-*` desktop where `GetForegroundWindow()` returns `0` and `tools/ui-harness` rightly refuses to send keys (`Set-HarnessForeground` fails). Run on Jetha's interactive `WinSta0\Default` desktop with `PSModulePath` unset (zero rebuild needed): `UI_HARNESS_LANE=jethaforge env -u PSModulePath powershell -NoProfile -ExecutionPolicy Bypass -File tools/ui-harness/checks/map-keys.ps1 -Exe D:\build\qa\jethaforge\release\slint-thread-map.exe` and `UI_HARNESS_LANE=jethaforge env -u PSModulePath powershell -NoProfile -ExecutionPolicy Bypass -File tools/ui-harness/Test-Nvda.ps1 -Exe D:\build\qa\jethaforge\release\slint-thread-map.exe -Steps tools/ui-harness/checks/map-nvda.psd1 -WorkDirectory D:\build\scratch\qa-jethaforge\nvda`. |

## Pull requests

| PR | Branch | State |
| --- | --- | --- |
| [#66](https://github.com/splatterfacegames/jethaforge/pull/66) | `slint/text-tools` | Merged 2026-11-23 with the coordinator's OK, CI green on all five jobs. Main is `f32c66fa7da728abe58bead6c12b682ee2d779b0`; the branch is deleted. |

| [#67](https://github.com/splatterfacegames/jethaforge/pull/67) | `tools/ui-harness` | Merged 2026-11-23 as `9c3c11b` on local gates (in the merge commit); CI had passed two of five jobs and the rest were queued. |
| [#68](https://github.com/splatterfacegames/jethaforge/pull/68) | `slint/repin-text-fork` | Merged 2026-11-23 as `57d2af0` on local gates (in the merge commit). Pins `jethac/slint` `cf25089`. |

Apps pin the shell by git revision: main
`57d2af0da8e7bddb3dd378222490a74568a6ad81` or later.

## NVDA failures: a tally

The NVDA steps on the spike fail now and then with no change to the code. A
single failure is treated as a rerun, not a regression, until the cause is
found. Every failing run is recorded here, by step and key, so a pattern can
show. Add a row for each new one. Counts before 2026-11-24 are from the
session's notes and are not exact per run.

| When | Step (line of `spike-nvda.psd1`) | Keys sent | What NVDA said | CPU load |
| --- | --- | --- | --- | --- |
| 2026-11-23, 2 runs | "jumping to a mark reads the marked text", then "a toast is read" | Ctrl+E, Ctrl+Home, F8; then F12 | The focus arrived in the editor at the old caret; F8 then selected "keeper", the next mark from there. The Ctrl+Home had no effect | 100% |
| 2026-11-23 to 24, 3 runs | "moving by word reads the word arrived at" | Ctrl+Right | "master" once (two words on), "The " twice (no move read) | 100%, 100%, 62% |
| 2026-11-23 to 24, 3 runs | "a typed character is echoed", then "a selection is read" | Ctrl+Home, type q; then Shift+Left | The first line of the scene, or nothing: the q was not typed or not echoed, so nothing was selected | 100%, 100%, 37% |
| 2026-11-24, 1 run (same run as the 37% row) | "jumping to a mark reads the marked text" | Ctrl+E, Ctrl+Home, F8 | "Scene text, edit" and the first line, no selection: the F8 had no effect | 37% |

| 2026-11-24 16:35, Byron lane | "the field says its name" (`byron-nvda.psd1`) | Ctrl+6, then Tab, Shift+Tab | Only the toast region re-read; neither focus move spoken | not measured |
| 2026-11-24 16:34, run 5 of 5 kept with NVDA's log | "a typed character is echoed", "a selection is read" | Ctrl+Home, type q; Shift+Left | Nothing. NVDA's log: `control+q`, `control+shift+leftArrow`, `control+backspace` for keys sent without Ctrl | 100% |
| 2026-11-24 16:40, run 11 (first fix only) | "jumping to a mark", "a toast is read" | Ctrl+E, Ctrl+Home, F8 | The same line again, then "keeper selected": the app got Home, not Ctrl+Home | 100% |
| 2026-11-24 16:44, run 14 (first fix only) | "moving by word" | Ctrl+Right | "The ": the app got Right, not Ctrl+Right | 99% |

### Cause, found 2026-11-24

NVDA's debug log of a failing run shows it. NVDA swallows any key it has a
command for (arrows, Home, End, Backspace, with or without Ctrl and Shift) and
sends it on itself a moment later. A chord sent in one instant, as the harness
sent keys, races with that in two ways:

1. NVDA sends on only the key and trusts the modifiers it saw go down to be
   held still. The harness had released Ctrl already, so the app got Home for
   Ctrl+Home (the caret went to the start of the line; F8 then found the wrong
   mark) or Right for Ctrl+Right ("The " read instead of "harbour").
2. While NVDA sends, it ignores every injected key event, and the harness's
   keys are injected. When the Ctrl-up landed in that moment NVDA never saw it
   and took Ctrl to be held from then on: a plain q was heard as Ctrl+Q and not
   echoed, Shift+Left as Ctrl+Shift+Left, until the next real Ctrl press.

Every row above is one of the two. Neither can happen to a person: a person
holds a modifier for a tenth of a second or more, and their keys are not
injected. So it was the harness, not the shell and not the apps.

Fix (harness, `Send-HarnessKeys`): with a screen reader running, the modifiers
of a chord stay down for 200 ms after the key, and are released once more
afterwards and before the next key. Measured on the spike, machine at 77 to
100% CPU throughout: before, 5 runs kept with logs gave 2 clean, 3 with
failures or stuck-Ctrl keys in the log; with the second race fixed only, 5
runs gave 2 failures of the first kind and no stuck Ctrl; with both, 8 runs gave 7 clean and 1 stopped because another window took the foreground, with no key lost or misheard in any of the 8 logs.
Two other failures seen in those runs are not this and stay as reruns: another
window taking the foreground mid-run (twice), and NVDA saying nothing at the
very first step once.
