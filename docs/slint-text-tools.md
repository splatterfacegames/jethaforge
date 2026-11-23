# The Slint shell for text tools: spike results

2026-11-23. Step 1 of the plan to move Byron and Housecat onto
`tools-frontend-slint`. The shell had only been used by Atelier, a 3D and 2D
editor. This spike runs it against what a writing tool and a translation tool
need, on the Slint revision the crate pins (`jethac/slint` `f40541c`, Slint
1.20, winit and Skia).

## Verdict: go, with caveats

The shell can carry both apps. Nothing found here blocks the ports, and prose
and IME editing do not need the stack decision reopened. Three things need
attention before either app ships:

1. **Typing slows down as one editor's text grows.** Every keystroke reshapes
   the whole text of the `TextInput`. It is fine up to about 2,000 words and
   lags visibly at 6,000 (see [Typing cost](#typing-cost)). Byron's scenes run
   to several thousand words, so this needs the fork fix described below, or
   Byron must keep each editor's text short.
2. **The real Windows IME and a real screen reader have not been tried.** The
   composition path and the accessibility tree were checked as far as they can
   be without a person. [Jetha's checklist](#manual-checks-for-jetha) is
   about 20 minutes and should be run before the ports go deep.
3. **Programmatic edits are not undoable.** Setting an editor's text from code
   (insert a glossary term, apply a QA fix, accept a suggestion) clears its
   undo history. This also needs a fork change.

The spike is `examples/slint-text-tools`. The shell gained an editor, marked
text, segment row parts and working action shortcuts on the branch
`slint/text-tools`.

## What was checked, and how

| Area | Checked by | Result |
| --- | --- | --- |
| Long-form prose editing | Unit tests on the testing backend; scripted typing, undo, selection and scrolling in the real window, timed per frame | Works. Typing cost grows with length. Undo is coarse. |
| IME, CJK, mixed scripts | Unit tests with synthesised composition events; Japanese typed through the key path; rendering checked in screenshots | Slint's composition handling works and the editor follows it. The OS IME itself is unchecked. |
| 50k-row segment grid | Scripted wheel scrolling, far jumps, keyboard selection and in-place row updates in the real window | Works. About 18 rows exist at a time; 5 ms a frame. |
| Inline marks | Pixel comparison of the mark overlay against the plain `TextInput`; unit tests of the Markdown the marks become | Works for underlines, colours, links and tags, with limits on what a mark can look like. |
| Keyboard-first workflow | Unit tests: shortcuts from inside an editor, Tab order, palette; the spike's key map | Works after a shell fix: shortcuts were displayed but never dispatched. |
| Windows accessibility | A UI Automation client walking the running window's tree | Editors expose text, caret, selection, lines and words. The grid is a list of selectable items. No screen reader was run. |

"Scripted" input is injected with `Window::dispatch_event`. It goes through
Slint's focus, key and scroll handling but not through Windows, so it says
nothing about the IME or a screen reader.

All timings are from one machine (Xeon W-2135, Windows 11, 1920x1200 at 150%
scale, release build) while two other agents were compiling on it. Repeated
runs of the same phase varied by up to 2x. Treat the numbers as upper bounds
of the right size, not as benchmarks.

## What the shell gained

All of this is on `slint/text-tools`, with tests in `src/tests.rs`,
`src/marks.rs` and `src/shortcuts.rs`.

- **`ProseEditor`** (`ui/editor.slint`): a scrolling multi-line editor. Word
  wrap in a centred column, a scroll bar, the view following the caret, undo
  and redo, clipboard functions, the caret and anchor as byte offsets, the
  IME's composing text, and optional inline marks. The shell's `TextArea`
  clips and can't scroll, so it is only good for a few lines.
- **`marks`** (`src/marks.rs`): `Mark { range, kind, target }` over byte
  ranges, `styled()` to build what `ProseEditor` and `MarkedText` draw,
  `mark_at()` for "what is under the caret", and `shift_marks()` to carry
  marks across an edit.
- **`MarkedText`, `TagChip`, `StatusBadge`**: read-only marked text for grid
  cells and reference panes, an inline tag as a chip, and a segment status dot.
- **Action shortcuts are dispatched** (`src/shortcuts.rs`). An action's
  `shortcut("Ctrl Enter")` was only shown in menus; only Ctrl+K was wired.
  `WorkspaceShell` now runs the matching enabled action. A chord needs Ctrl,
  Alt or Meta, or a function key, so typing is never taken from an editor.
  Shortcuts do nothing while a dialog or the palette is open.
- **Two Slint editing bugs worked around in `ProseEditor`:** redo left the
  caret before the re-inserted text, and Ctrl+Shift+Z did not redo on Windows
  (Slint only takes Ctrl+Y there).

## What the apps should use

### An editor surface

```slint
import { ProseEditor } from "@jethaforge";

scene := ProseEditor {
    label: "Scene text";            // accessible name
    text <=> root.scene-text;
    marks: root.scene-marks;        // styled-text, from Rust
    marks-text: root.scene-marks-text;
    show-marks: true;
    edited(text) => { root.scene-edited(text); }
    key-pressed(event) => { /* app keys first; return accept to take one */ reject }
}
```

```rust
use tools_frontend_slint::marks::{self, Mark, MarkColors, MarkKind};

let colors = MarkColors::from(theme.palette());
let found: Vec<Mark> = find_marks(&text);          // the app's own QA and glossary passes
window.set_scene_marks(marks::styled(&text, &found, &colors));
window.set_scene_marks_text(text.into());          // marks draw only while this equals the text
// Follow the link under the caret (keyboard):
if let Some(mark) = marks::mark_at(&found, window.get_scene_cursor() as usize) { /* ... */ }
```

- Offsets are UTF-8 bytes (`cursor-offset`, `anchor-offset`,
  `set-selection-offsets`), which is what Rust string slices use.
- Re-mark in `edited`, or debounce it for long text. Until `marks-text`
  matches the text again the editor shows the plain text, so stale marks can
  never cover what was typed.
- Keep the document in Rust. The editor's `text` is the editing buffer for one
  scene or one segment, not the store.
- For one line use `TextField`. For a few lines in a form use `TextArea`.

### A large grid

Use the std-widgets `ListView` with a `for` directly inside it, and give it a
model that builds rows on demand:

```slint
import { ListView } from "std-widgets.slint";
import { MarkedText, TagChip, StatusBadge } from "@jethaforge";

ListView {
    for row[index] in root.segments: Rectangle {
        height: 32px;                       // one height for every row
        accessible-role: list-item;
        accessible-label: "Segment " + row.id + ": " + row.source-plain;
        // StatusBadge, MarkedText { max-lines: 1; }, target Label, TagChips
    }
}
```

```rust
impl slint::Model for SegmentModel {
    type Data = SegmentRow;
    fn row_count(&self) -> usize { self.segments.borrow().len() }
    fn row_data(&self, row: usize) -> Option<SegmentRow> { self.build_row(row) } // only visible rows are asked for
    fn model_tracker(&self) -> &dyn slint::ModelTracker { &self.notify }       // row_changed(i) after an edit
}
```

`examples/slint-text-tools` has the whole pattern: the lazy model
(`SegmentModel` in `src/main.rs`), keyboard navigation with the selected row
kept in view, and an active-segment editor under the grid (`ui/app.slint`).
Slint only virtualizes a `for` written directly inside a `ListView`, so the
shell can't wrap the grid itself in a component; the row parts are what it
provides.

### Keyboard

Give every command an `Action` with a `shortcut`. The menu bar, the palette
(Ctrl+K) and the key dispatch all read the same catalogue. Don't bind Ctrl+Z,
Y, X, C, V or A: the shell sees keys before the focused editor, so an action
on one of those would take it away from text editing. Avoid Ctrl+Alt+letter:
on several keyboard layouts that is AltGr, which types characters.

## Results in detail

### Typing cost

Each edit makes Slint shape the `TextInput`'s whole text again. The cache of
shaped text is keyed by item, so one changed character invalidates all of it.
With marks on, the `StyledText` that draws them is shaped again as well, in
the next frame. Scrolling and caret movement do not reshape and stay cheap.

Median milliseconds per keystroke, typing in the middle of the scene
(`--bench --quick --words N`, one run each):

| Scene | Handling the key, marks off | Handling the key + next frame, marks on |
| --- | --- | --- |
| 500 words | 4.5 | 4.7 + 8.4 |
| 1,000 words | 7.4 | 6.7 + 9.4 |
| 2,000 words | 9.5 | 9.0 + 11.0 |
| 4,000 words | 17 | 24 + 25 |
| 6,000 words | 23 to 46 over five runs | 23 to 43, plus 24 to 41 |
| 12,000 words | 96 | 66 + 70 |

At 60 Hz a frame is 16.7 ms. So typing keeps up to roughly 2,000 words,
drops frames from there, and at 6,000 words each key takes 25 to 45 ms with
marks off and about twice that with marks on. It is usable but it feels
behind the fingers. Backspace, undo and redo cost the same as a typed key.

Everything that does not change the text is fast at 6,000 words (median
handling + render, ms): arrow keys 3.0 + 4.7, wheel scrolling 1.2 + 4.3,
Ctrl+End and Ctrl+Home 3.0 + 4.7. Finding 402 marks and building their styled
text takes about 2 ms.

**Fix (fork):** in `internal/core/textlayout/sharedparley`, shaping is already
per paragraph (`create_text_paragraphs`). When an item's entry is invalidated,
keep the previous `TextParagraph`s and reuse each one whose text and shaping
inputs are unchanged, so an edit reshapes one paragraph. That should take a
keystroke at 6,000 words from about 30 ms to about the cost of one paragraph.
The same change fixes the `StyledText` pass.

**Workarounds until then:**
- Keep one editor's text under about 2,000 words: one `ProseEditor` per
  scene section, or per paragraph block in a `ListView`. The second is a
  real block editor (selection and caret movement across blocks) and is not
  worth building if the fork fix lands.
- Debounce re-marking for long text. Because marks hide while `marks-text`
  lags, typing then costs the marks-off column; the marks come back when the
  writer pauses.

### Undo and redo

- Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z work in `ProseEditor`, also on a 6,000-word
  scene.
- **Undo steps are coarse.** Slint merges every insertion that directly
  follows the last one into the same step. A step ends at a line break or
  when the caret is moved and typing resumes elsewhere. A paragraph typed in
  one go, IME commits included, is undone in one keypress. The tests pin
  this behaviour. Fix (fork): end a step at a word boundary or after a pause.
- **Setting `text` from code clears the undo history**, and Slint has no
  "insert at the caret" function to call instead. So glossary insertion, tag
  insertion, QA auto-fix, accepting an MT suggestion and replace-all are not
  undoable with Ctrl+Z. Fix (fork): a `TextInput` function such as
  `replace-selection(text)` that records an undo step. Workaround: the app
  keeps the previous text for those operations and offers its own "Undo" (a
  toast action) that puts it back.
- The history is unbounded and lives in the widget. It is lost when the
  editor's `text` is replaced, which happens on every segment change in the
  spike's target editor. Housecat needs per-segment undo to be the app's.

### IME, CJK and mixed scripts

- Japanese, English and mixed text render correctly with system font
  fallback (the screenshots in `docs/evidence/slint-text-tools`). Inter has no
  CJK glyphs, so the Japanese face is whichever one the system fallback
  picks. Byron and Housecat may want to name a CJK face in the theme.
- The caret and Backspace step over whole characters, and offsets are bytes
  (test `prose_editor_takes_mixed_scripts_and_reports_byte_offsets`).
- Slint takes winit's `Ime::Preedit` and `Ime::Commit`, shows the composing
  text inline and keeps it out of `text` until it is committed. The test
  `ime_composition_stays_out_of_the_text_until_it_is_committed` sends those
  same events and checks composing, picking a candidate, committing, and
  cancelling in the middle of a line. `ProseEditor` reports `composing` and
  `preedit-text`, and hides the mark overlay while composing.
- Slint tells winit where the caret is (`set_ime_cursor_area`), which is what
  places the candidate window.
- **Not checked:** the Microsoft IME itself. Where the candidate window
  appears, whether composition underlines show, reconversion of existing
  text (変換 on a selection), Chinese and Korean input, and behaviour at the
  end of a wrapped line all need a person.
- Slint's own source notes that insertion does not respect grapheme
  boundaries yet. Emoji with modifiers and combining sequences are on the
  manual list.

### The 50,000-row grid

- Slint's `ListView` creates only the rows on screen. With 32 px rows in a
  pane about 540 px tall, the model was asked for 3 rows a frame while wheel scrolling 3
  rows a frame, and for 18 rows after a jump to a far offset.
- Median render time: 5.4 ms scrolling, 8.7 ms when every visible row is
  rebuilt each frame, 5.1 ms moving the selection with the arrow keys
  (which also loads the target editor), 4.5 ms typing into the target with
  the row updating in place (`ModelNotify::row_changed`).
- Memory: 50,000 segments are 8 MB of Rust strings. Building every row up
  front instead (marked source, tag list) adds 33 MB and 380 ms. The lazy
  model costs nothing up front. Building one row takes about 8 µs.
- The whole process is about 250 MB private once the window is drawing, and
  stays flat through about 2,400 scripted edits and scrolls. Nearly all of it is
  the renderer; 15 MB was in use before the window was shown.

Limits:
- **Rows were one fixed height.** Rows that wrap to different heights were
  not tested. `ListView` estimates heights for rows it has not created, so
  expect the scroll bar to shift. A grid of fixed-height rows with the
  active segment edited below (or in a taller selected row) is the safe
  design.
- **A tag can't be a component inside running text.** Slint text can't embed
  elements. In read-only text a tag is drawn as inline code inside the
  sentence, and the row shows its tags again as chips at the end. In an
  editor a tag is literal text (`{1}`) with a tag mark over it. Making a tag
  delete as one unit is app key handling on `key-pressed`, `cursor-offset`
  and `set-selection-offsets`. It was not built.
- One-line `MarkedText` cells cut at a word without an ellipsis: `StyledText`
  has `max-lines` but no `overflow: elide`.
- `ListView`'s scroll bar is the Fluent one, not the shell's.
- Sorting, filtering and column headers were not built. A filter is a
  different model over the same segments.

### Inline marks

`TextInput` draws one colour and no decorations, and it can't report where a
range of text is on screen. So marks are drawn by a `StyledText` that shows
the same text, placed exactly under a `TextInput` whose own glyphs are
transparent. The `TextInput` still draws the caret and a translucent
selection and takes all input.

- **The two layouts agree exactly.** The bench renders the scene pane with
  the plain `TextInput` and with the overlay showing the same text unmarked.
  0 of about 116,000 text pixels differ at the top of the scene and 0 of
  120,000 at the bottom, 12,700 px down. Blank lines, leading spaces and
  Markdown punctuation in the text are escaped so they survive
  (`marks.rs` tests).
- What a mark can look like: an underline in the text colour, a text colour,
  a link, inline code. Squiggles are red underlined text, glossary hits green
  underlined text, warnings amber.

Limits:
- No wavy underline, no background highlight, and the underline can't differ
  in colour from the text.
- **The line height is the font's own** (about 1.2 for Inter). `StyledText`
  has no `line-height`, and both layers must match, so `ProseEditor` can't
  offer the 1.5 or so that long prose wants.
- The mouse can't click a link in an editor, because the `TextInput` is on
  top, and there are no hover tooltips, because nothing reports where a mark
  is. The keyboard route works: put the caret in the mark and run "follow"
  (F12 in the spike). Read-only `MarkedText` passes `StyledText`'s
  `link-clicked` on; no test clicks one yet.
- Marks are not exposed to assistive technology.
- Fix (fork), which removes the overlay and all four limits: decoration
  ranges on `TextInput` (underline style and colour, background, per byte
  range) and a function that returns the rectangles of a byte range.

### Keyboard-first workflow

- The spike is fully keyboard driven: palette, focus moves (Ctrl+E, G, T),
  next mark (F8), follow mark (F12), grid navigation, Enter to edit and Esc
  to return, confirm and advance (Ctrl+Enter), next and previous segment
  from anywhere (Alt+Down, Alt+Up). The key map is in the example's README.
- Tests: shortcuts fire from inside an editor, a disabled action's shortcut
  does nothing, bare keys still type, nothing fires while the palette is
  open, Tab leaves an editor and Shift+Tab returns.
- Tab is focus traversal in a multi-line editor, as in a browser `textarea`.
  It can't be typed.

Limits:
- One global catalogue. A key can't mean different things by focus except
  through an action's `availability`, or by the focused component handling it
  in `key-pressed` (the grid's arrows and the target's Esc do that).
- No key sequences (Ctrl+K then Ctrl+S). Menu mnemonics (Alt+F) were not
  checked.
- Grid navigation is the app's code, about 25 lines in `ui/app.slint`.
- **No spell checking.** The webview gave both apps the browser's for free.
  Here it has to be an app feature that produces squiggle marks.
- No right-click menu in `ProseEditor` yet. The cut, copy, paste, undo and
  redo functions are there for the shell's `ContextMenu`.

### Accessibility on Windows

`examples/slint-text-tools/tools/uia-dump.ps1` walks the running window with
the UI Automation client API, which is what Narrator, NVDA and JAWS read.
The full output is `docs/evidence/slint-text-tools/uia-tree.txt`.

- Each `ProseEditor` is an `Edit` control named by its `label`, focusable,
  with the Value and Text patterns. Through the Text pattern a client gets
  the whole text (35,186 UTF-16 units for the scene), the caret and
  selection, a bounding rectangle for the caret, and the line and the word at
  the caret. Those are what a screen reader needs to read by character, word
  and line.
- The grid is a `List` named "Segments, 50000 rows" with the Selection
  pattern. Each row is a `ListItem` with SelectionItem, named with its
  number, status and source.
- Menus and the palette trigger are buttons with Invoke. The status bar is a
  group named "Application status". UIA reported the focused element as the
  scene editor.

Limits:
- **No screen reader was run.** What is announced while typing, moving the
  caret, composing with the IME or moving through the grid is unknown.
- Only rows that exist are in the tree: 17 of 50,000. A screen reader can't
  browse the list beyond what is on screen. It follows the selection as the
  arrow keys move it, if selection changes are announced, which needs
  checking.
- Keyboard focus stays on the grid's `FocusScope` while the selection moves.
  A screen reader may expect focus to move to the row.
- Elements given `accessible-role: none` still show up as unnamed or
  duplicate `Custom` children of each row (82 in the dump). They may be read
  as noise.
- Marks are invisible to assistive technology. A QA finding has to be
  announced another way: a status item or a toast (toasts are live regions).

### Build and size

- A cold debug build and test run of the crate took 12 min 19 s on this
  machine with other builds running. Skia is most of it. An incremental test
  run is about a minute.
- The release build of the spike is a single 28 MB executable.
- `cargo test --workspace --locked`: 179 tests in the crate pass, plus the
  tokens test. `cargo clippy --workspace --all-targets --locked -- -D warnings`
  is clean.

## Gaps and what to do about each

"Fork" means a change in `jethac/slint`. None has been made; this lane has
not touched the fork.

| # | Gap | Hurts | Fix or workaround | Where |
| --- | --- | --- | --- | --- |
| 1 | An edit reshapes the whole text; typing lags past about 2,000 words | Byron | Reuse unchanged shaped paragraphs. Until then, short editors and debounced marks | Fork |
| 2 | Setting `text` clears undo; no insert function | Both | `replace-selection(text)` that records undo. Until then, app-level "Undo" for programmatic edits | Fork |
| 3 | Undo steps are a whole run of typing | Both | End a step at word boundaries or pauses | Fork |
| 4 | Marks limited to underline, colour, link, code; fixed line height; no mouse or hover on marks in an editor | Both | Decoration ranges and range rectangles on `TextInput`. Until then, the overlay | Fork |
| 5 | Real IME unchecked | Housecat first | Manual check below | Jetha |
| 6 | Screen reader unchecked; marks not exposed; grid rows off screen not exposed | Both | Manual check below; announce findings through status or toasts | Jetha, apps |
| 7 | Redo left the caret before the text; Ctrl+Shift+Z did nothing on Windows | Both | Fixed in `ProseEditor`. Worth fixing in the fork too | Done (shell) |
| 8 | Action shortcuts were display only | Both | Fixed: `ShellCommands.shortcut`, `shortcuts.rs` | Done (shell) |
| 9 | `TextArea` can't scroll | Both | Use `ProseEditor` | Done (shell) |
| 10 | No spell checking | Both | App feature feeding squiggle marks | Apps |
| 11 | Variable-height grid rows untested | Housecat | Fixed-height rows and an active-segment editor | Apps |
| 12 | Tags are text, not atomic chips, inside an editor | Housecat | App key handling over tag marks | Apps |
| 13 | No ellipsis on one-line marked text | Housecat | `overflow: elide` on `StyledText` | Fork |
| 14 | No context menu, find and replace, or key sequences | Both | Build on the shell when an app asks | Shell, on request |
| 15 | `ListView` scroll bar is not the shell's | Both | Cosmetic. Restyle or accept | Shell, later |

## Manual checks for Jetha

Run the spike:

```sh
cargo run --release --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-text-tools-spike
```

None of these has been done. Each is pass or fail by eye or ear.

IME (Microsoft Japanese IME; then Pinyin or Hangul if you have them):
1. In the scene, type `nihongo` and convert. The composing text shows inline
   with its underline, the candidate window opens next to the caret, and the
   status bar shows "IME composing".
2. Commit with Enter. The text lands at the caret, once, and marks come back.
3. Start a composition and press Esc. Nothing is inserted.
4. Compose at the end of a wrapped line and at the very end of the scene.
   The candidate window stays next to the caret.
5. Select a committed word and press 変換 (reconversion). Expected to do
   nothing; note what happens.
6. While composing, press Ctrl+S and F8. Note whether the shortcut fires or
   the IME swallows it.
7. Repeat steps 1 to 3 in the target editor, then press Ctrl+Enter.
8. Type an emoji with a skin tone (Win+.) and a combining accent. Arrow over
   them and Backspace them: one keypress each, no broken characters.

Screen reader (Narrator with Ctrl+Win+Enter, then NVDA if installed):
1. Tab through the window. Each stop is named: the menus, "Search commands",
   "Scene text", the grid, "Target text".
2. In the scene, type and arrow by character, word (Ctrl+arrows) and line.
   Narrator echoes what it should.
3. Select text with Shift+arrows. The selection is read.
4. Ctrl+G, then arrow down the grid. Each row's number, status and source is
   read as the selection moves. Note whether the row's children are also read
   as noise.
5. Ctrl+K, type, arrow, Enter. The palette's field and options are read.
6. F12 on a marked word. The toast is announced.

Feel:
1. Type a paragraph in the middle of the 6,000-word scene, with marks on
   (Ctrl+M toggles). Is the lag acceptable? Try `--words 2000` and
   `--words 12000` for comparison.
2. Type a paragraph, press Ctrl+Z once, and see how much goes.
3. Drag the grid's scroll bar from top to bottom and back.

## Reproducing

```sh
# Tests and lints (what CI runs)
cd crates/tools-frontend-slint
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings

# The measurements: writes report.txt and screenshots
cargo build --release --locked -p slint-text-tools-spike
target/release/slint-text-tools-spike --bench ../../docs/evidence/slint-text-tools

# Typing cost against scene length
target/release/slint-text-tools-spike --bench out --quick --words 2000 --rows 1000

# The UI Automation tree
target/release/slint-text-tools-spike --hold 60 &
powershell -NoProfile -File ../../examples/slint-text-tools/tools/uia-dump.ps1 -ProcessId <pid> -MaxChildren 30
```

Evidence from the runs behind this document is in
`docs/evidence/slint-text-tools`: `report.txt`, `typing-sweep.txt`,
`uia-tree.txt`, `spike-light.png` and `spike-dark.png`.
