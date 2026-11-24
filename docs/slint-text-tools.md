# The Slint shell for text tools: spike results

2026-11-23. Step 1 of the plan to move Byron and Housecat onto
`tools-frontend-slint`. The shell had only been used by Atelier, a 3D and 2D
editor. This spike runs it against what a writing tool and a translation tool
need, on the Slint revision the crate pins (`jethac/slint` `f40541c`, Slint
1.20, winit and Skia).

## Verdict: go, with caveats

The shell can carry both apps. Nothing found here blocks the ports, and prose
and IME editing do not need the stack decision reopened. The three things the
spike flagged have since been dealt with (2026-11-23):

1. **Typing slowed down as one editor's text grew.** Every keystroke reshaped
   the whole text of the `TextInput`. Fixed in the Slint fork
   (`jethac/slint` PR #80, pinned here): an edit now reshapes the paragraph
   it touches. A 12,000-word scene went from about 100 ms a key to about 17
   (see [Typing cost](#typing-cost)). One very long paragraph is not helped.
2. **The IME and the screen reader are now tested for real, and automatically.**
   The Japanese IME this machine has (Google Japanese Input, not Microsoft's as
   earlier versions of this page said) and NVDA are driven with real key presses by
   `tools/ui-harness` (see [Automated IME and screen reader
   checks](#automated-ime-and-screen-reader-checks)). Both pass on the spike
   after four shell fixes they led to. What they do not cover is listed there.
3. **Programmatic edits were not undoable.** Setting an editor's text from
   code clears its undo history. Fixed in the same fork PR:
   `ProseEditor.replace-selection(text)` and `replace-range(start, end, text)`
   insert a glossary term, apply a QA fix or accept a suggestion as one
   undoable step.

The spike is `examples/slint-text-tools`. The shell gained an editor, marked
text, segment row parts and working action shortcuts on the branch
`slint/text-tools`.

## What was checked, and how

| Area | Checked by | Result |
| --- | --- | --- |
| Long-form prose editing | Unit tests on the testing backend; scripted typing, undo, selection and scrolling in the real window, timed per frame | Works. Typing cost grows with length. Undo is coarse. |
| IME, CJK, mixed scripts | The real Japanese IME (Google Japanese Input) and the Microsoft Korean IME driven with key presses (`tools/ui-harness`); unit tests with synthesised composition events; rendering checked in screenshots | Composing, converting, committing, cancelling and undo all work in both editors. |
| 50k-row segment grid | Scripted wheel scrolling, far jumps, keyboard selection and in-place row updates in the real window | Works. About 18 rows exist at a time; 5 ms a frame. |
| Inline marks | Pixel comparison of the mark overlay against the plain `TextInput`; unit tests of the Markdown the marks become | Works for underlines, colours, links and tags, with limits on what a mark can look like. |
| Keyboard-first workflow | Unit tests: shortcuts from inside an editor, Tab order, palette; the spike's key map | Works after a shell fix: shortcuts were displayed but never dispatched. |
| Windows accessibility | NVDA run on the spike with its speech read back (`tools/ui-harness`); a UI Automation client walking the tree | NVDA reads the editors by character, line and selection, the grid rows, the palette, menus, toasts and the shell's controls. |

The bench's "scripted" input is injected with `Window::dispatch_event`. It
goes through Slint's focus, key and scroll handling but not through Windows.
The IME and screen reader checks are different: they send real key presses
with `SendInput` to the running app.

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
- **Three Slint editing behaviours worked around in `ProseEditor`:** redo left
  the caret before the re-inserted text, Ctrl+Shift+Z did not redo on Windows
  (Slint only takes Ctrl+Y there), and Tab into a text input selected its
  whole text, so the next key would have replaced a scene.
- **`Announcement`** (`ui/primitives.slint`): a live region for what a screen
  reader should say when a highlight moves but the focus does not. The
  command palette and the menus use it; an app's keyboard-driven list should.
- **`tools/ui-harness`**: the automated IME and screen reader checks, usable
  against any app.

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

**After the fork fix** (`jethac/slint` PR #80; the numbers that hold now).
Median milliseconds per keystroke typed in the middle of the scene, marks on,
as handling the key + rendering the next frame. Both columns were run back to
back on the same machine (`typing-before-after.txt`):

| Scene | Before | After |
| --- | --- | --- |
| 2,000 words, 40 paragraphs | 12.6 + 15.7 | 3.4 + 7.0 |
| 6,000 words, 120 paragraphs | 28.5 + 30.9 | 4.4 + 5.6 |
| 12,000 words, 240 paragraphs | 50.8 + 50.3 | 9.0 + 8.4 |
| Japanese, 20,000 characters, 214 paragraphs | 43.9 + 45.3 | 6.1 + 7.8 |
| One English paragraph, 5,000 characters | 4.5 + 7.4 | 3.9 + 6.6 |
| One Japanese paragraph, 5,000 characters | 9.4 + 13.6 | 9.9 + 13.8 |

With marks off the 12,000-word scene costs 10.5 + 4.8 ms a key (55 + 4
before). At 60 Hz a frame is 16.7 ms, so typing now keeps up through 12,000
words, with little to spare at that size.

What is left grows with the text but slowly: every paragraph's lines are
broken again after an edit, and the app re-marks the whole scene. An edit
inside one paragraph still shapes that whole paragraph, so a scene written as
a single 5,000-character Japanese paragraph gains nothing and costs about 24
ms a key with marks on. Break such text into paragraphs, or debounce the
marks, which takes the second number down to about 6.

The rest of this section is the spike's original measurement, before the
fix. It is why the fix was made.

Each edit made Slint shape the `TextInput`'s whole text again. The cache of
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

**Fix (done in the fork):** in `internal/core/textlayout/sharedparley`,
shaping is per paragraph (`create_text_paragraphs`). When an item's entry is
invalidated, the previous `TextParagraph`s are kept and each one whose text
and shaping inputs are unchanged is reused, so an edit reshapes one
paragraph. The same change serves the `StyledText` pass.

**Workarounds, still useful for very long single paragraphs:**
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
- **Setting `text` from code clears the undo history.** That is right for
  loading another document and wrong for an edit. Fixed in the fork:
  `TextInput.replace-selection(text)` and `replace-range(start, end, text)`,
  surfaced on `ProseEditor`, change the text as one step of the undo history.
  Glossary and tag insertion, a QA auto-fix, an accepted suggestion and a
  replace-all go through them and are undone with Ctrl+Z. A replacement
  (typed over a selection, pasted, or made from code) is now one undo step,
  where Slint took two.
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
- **The real Japanese IME (Google Japanese Input) works in both editors.**
  `tools/ui-harness/Test-Ime.ps1` switches the window to the Japanese layout,
  opens the IME in hiragana mode and types with real key presses. On the
  scene editor (17 checks) and the target editor (11 checks), all pass:
  `nihongo` composes to にほんご, shown at the caret; Space converts it to
  日本語; Enter commits it once, at the caret, with the caret after it; Ctrl+Z
  takes it out; Esc cancels a composition and inserts nothing; with the IME
  closed the same keys type Latin letters. The spike's status bar, bound to
  `ProseEditor.composing` and `preedit-text`, agreed at each step.
- While composing, UI Automation reports the field's text with the
  composition in it, as shown. The editor's `text` does not contain it until
  the commit, and `cursor-offset` is where it will go. The unit test
  `ime_composition_stays_out_of_the_text_until_it_is_committed` pins that
  with synthesised events.
- `ProseEditor` hides the mark overlay while composing.

Not covered by the automated check:
- Where the candidate window appears on screen. Slint passes the caret
  rectangle to winit (`set_ime_cursor_area`); nothing reads the window's
  position back.
- Reconversion of committed text (変換 on a selection), Chinese and Korean
  input, and composing across a wrapped line end.
- Emoji with modifiers and combining sequences. Slint's source notes that
  insertion does not respect grapheme boundaries yet.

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
- **Spell checking** was missing in the spike (the webview gave both apps
  the browser's for free). It is in the shell now; see gap row 10.
- `ProseEditor` has a context menu and find and replace (added after the
  spike; see gap row 14).

### Accessibility on Windows

`tools/ui-harness/Test-Nvda.ps1` runs the spike under NVDA 2026.3.1, presses
real keys, and checks what NVDA says, read from NVDA's own log. The steps are
`tools/ui-harness/checks/spike-nvda.psd1`; the full transcript is
`docs/evidence/slint-text-tools/nvda-speech.txt`. 55 checks pass.

What NVDA says:
- **Editors.** Focus: "Scene text, edit" and the line at the caret. Moving by
  character reads the character, by word the word arrived at, by line the
  line. A typed character is
  echoed. A selection is read ("q, selected"). The empty target editor reads
  its placeholder.
- **Grid.** "Segment grid, grouping", then each row as the arrow keys move:
  "Segment 3, untranslated: The keeper followed...". Confirming a segment
  reads the next one.
- **Palette.** "Command palette, grouping, dialog", "Search commands, edit",
  typed characters, and the highlighted command as the arrows move.
- **Menus.** A menu's first item when it opens and each item as the arrows
  move; the menu button again when it closes.
- **Shell controls.** Tab reads each stop with its role: the menu buttons,
  "Search commands, button", the editors.
- **Marks and toasts.** Jumping to a mark reads the marked text as selected.
  A toast is read when it appears. Moving the caret into a decoration
  announces it ("Glossary: harbour master").
- **Find and the context menu.** "Find and replace, grouping", "Find, edit",
  each typed character, and the match count as it changes ("1 of 7").
  The context menu reads its first item when it opens and each item moved
  to.

The first run found four things, fixed on the branch with the harness:
- **Nothing was said in the grid.** Focus sits on one element while the
  selection moves, and the selection was not announced. The spike now names
  that element and announces the row through `Announcement`. An app's grid
  must do the same.
- **The palette and the menus did not say which item was highlighted.** Both
  now announce it.
- **Tab into an editor selected its whole text** ("selected 1906
  characters"). `ProseEditor` now puts the caret back where it was.

Found by the same run and fixed in the fork:
- **Moving by word read the wrong word.** Ctrl+Right stopped at the end of
  the word it left, where Windows convention is the start of the next, so
  NVDA read the word behind the caret. With the fork change it reads the word
  arrived at, and the steps file checks that.

Also checked, with the UI Automation client in
`examples/slint-text-tools/tools/uia-dump.ps1` (output in `uia-tree.txt`):
editors are `Edit` controls with the Value and Text patterns; the grid is a
`List` of `ListItem`s with SelectionItem.

Limits:
- NVDA only. Narrator and JAWS were not run.
- Only rows that exist are in the tree: 17 of 50,000. A screen reader's
  browse mode can't walk the list beyond the screen; the keyboard route above
  is the way through it.
- Elements given `accessible-role: none` still show up as unnamed or
  duplicate `Custom` children of each row (82 in the dump).
- Marks are not exposed as such. A finding has to be said through an
  `Announcement` or a toast, as the spike does for F12.
- The `Select` control's highlighted option is not announced yet.

### Build and size

- A cold debug build and test run of the crate took 12 min 19 s on this
  machine with other builds running. Skia is most of it. An incremental test
  run is about a minute.
- The release build of the spike is a single 28 MB executable.
- `cargo test --workspace --locked`: 179 tests in the crate pass, plus the
  tokens test. `cargo clippy --workspace --all-targets --locked -- -D warnings`
  is clean.

## Gaps and what to do about each

"Fork" means a change in `jethac/slint`. Rows marked "fork PR #80" are in
`jethac/slint` PR #80, merged into the fork's master and pinned here by
revision. The other fork rows are not started.

| # | Gap | Hurts | Fix or workaround | Where |
| --- | --- | --- | --- | --- |
| 1 | An edit reshaped the whole text; typing lagged past about 2,000 words | Byron | Unchanged shaped paragraphs are reused. One very long paragraph is still shaped whole | Done (fork PR #80) |
| 2 | Setting `text` clears undo; there was no insert function | Both | `replace-selection(text)`, `replace-range(start, end, text)` | Done (fork PR #80) |
| 3 | Undo steps are a whole run of typing | Both | End a step at word boundaries or pauses | Fork |
| 4 | Marks were limited to underline, colour, link, code; fixed line height; no mouse or hover on marks in an editor | Both | `ProseEditor.decorations`: wavy underlines, straight underlines, background highlights and tag boxes drawn from the text's own layout (three geometry queries added to `TextInput` in the fork, PR #81); a tooltip on hover, a click on links, and the mark under the caret announced to screen readers. Checked with the real mouse (`marks.txt`) and NVDA. The `StyledText` overlay remains for apps that use it | Done (fork PR #81, shell) |
| 5 | Real IME was unchecked | Housecat first | Now an automated check; passes | Done (harness) |
| 6 | Screen reader was unchecked | Both | Now an automated NVDA check; passes after the fixes in rows 16 and 17 | Done (harness) |
| 7 | Redo left the caret before the text; Ctrl+Shift+Z did nothing on Windows | Both | Redo caret fixed in the fork; `ProseEditor` maps Ctrl+Shift+Z | Done (fork PR #80, shell) |
| 8 | Action shortcuts were display only | Both | Fixed: `ShellCommands.shortcut`, `shortcuts.rs` | Done (shell) |
| 9 | `TextArea` can't scroll | Both | Use `ProseEditor` | Done (shell) |
| 10 | No spell checking | Both | `tools_frontend_slint::spell`: the Windows spell checker (`ISpellChecker`) on Windows and a Hunspell dictionary elsewhere, as squiggle decorations with corrections, Add and Ignore in the editor's context menu. One language per editor; text in scripts without word spaces is never checked. Checked with the real mouse against the Windows checker (`spell.txt`). Cost with the Windows checker: 217 ms for a 6,000-word scene once, then about 5 to 8 ms per key for the paragraph being edited (measured on a busy machine). The Hunspell path has unit tests on a small dictionary only: it has not run against a system dictionary on Linux or macOS | Done (shell) |
| 11 | Variable-height grid rows untested | Housecat | Fixed-height rows and an active-segment editor | Apps |
| 12 | Tags are text, not atomic chips, inside an editor | Housecat | Atomic marks (`Mark::atomic()`): the caret steps over the tag, a selection takes all of it, Backspace and Delete remove all of it in one undo step. The tag is still text in the document, drawn as a box. Checked with real keys and the real mouse (`tags.txt`). Replace all can still change text inside a tag | Done (shell) |
| 13 | No ellipsis on one-line marked text | Housecat | `overflow: elide` on `StyledText` | Fork |
| 14 | No context menu or find and replace in the editor | Both | Built into `ProseEditor`: Ctrl+F and Ctrl+H with match case and regular expressions, Replace all as one undo step; a context menu with the app's items above the standard ones. Checked with real keys and a real right click (`editor.txt`). Key sequences (Ctrl+K then Ctrl+S) are still not there | Done (shell) |
| 15 | `ListView` scroll bar is not the shell's | Both | Cosmetic. Restyle or accept | Shell, later |
| 16 | A highlight that moves without the focus (grid rows, palette, menus) was silent in NVDA | Both | `Announcement`; done for the palette and menus, apps do it for their lists | Done (shell), apps |
| 17 | Tab into an editor selected all its text | Both | `ProseEditor` restores the caret | Done (shell) |
| 18 | Ctrl+Right stopped at the end of a word, so NVDA read the wrong word | Both | On Windows it goes to the start of the next word | Done (fork PR #80) |
| 19 | Off-screen grid rows are not exposed to assistive technology | Both | Navigate the grid by keyboard. (Decorations are announced when the caret enters them; marks drawn with the older overlay are not) | Apps |
| 20 | **Known limit:** one very long paragraph with no line break is shaped whole on every key. One Japanese paragraph of 5,000 characters costs 9.9 ms to handle a key plus 13.8 ms for the next frame with marks on (9.4 + 13.6 before the fix), over a 60 Hz frame; 5,000 English characters cost 3.9 + 6.6 | Byron, if a scene is written as one paragraph | Break the text into paragraphs, or debounce the marks (the second number drops to about 6). No further work planned unless it is hit in real use | Accepted |

## Automated IME and screen reader checks

There are no manual checks. What a person would have tried is run by
`tools/ui-harness` (its README has the details and the API):

```sh
cargo build --release --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-text-tools-spike
powershell -NoProfile -ExecutionPolicy Bypass -File tools/ui-harness/checks/run-spike-checks.ps1 -Exe <target>/release/slint-text-tools-spike.exe
```

| Check | What drives it | Result on 2026-11-23 |
| --- | --- | --- |
| Japanese IME, scene editor | Real key presses into Google Japanese Input (layout 0411, hiragana mode), including where its candidate list opens | 23 of 23 pass (`ime-scene.txt`) |
| Japanese IME, target editor | The same | 17 of 17 pass (`ime-target.txt`) |
| Find, replace and the context menu | Real keys and a real right click on the scene editor | 26 of 26 pass (`editor.txt`) |
| Decorations | The real mouse and keys: hover, click, the mark under the caret | 12 of 12 pass (`marks.txt`) |
| Atomic tags | Real keys and the real mouse on the target editor: arrows, Shift+arrows, Backspace, Delete, Ctrl+Z, a click in a tag | 14 of 14 pass (`tags.txt`) |
| Candidate list | Google Japanese Input: a second Space opens the list at the caret, also straight after switching input language | part of the two IME checks. It found that the list did not open after a switch of input language until the caret moved; fixed in the fork (PR #82) |
| Microsoft Japanese IME | The same steps with Microsoft's IME made the Japanese input method for the run, then the user's list restored and checked | 18 of 18 and 12 of 12 pass (`ime-microsoft-scene.txt`, `ime-microsoft-target.txt`) |
| Korean IME | Real key presses into the Microsoft Korean IME, added to the input languages for the length of the check | 6 of 6 pass (`ime-korean.txt`) |
| Emoji and combining sequences | Set through UI Automation and typed: arrive whole, arrows and Shift+arrows step over them, Backspace | 26 of 26 pass with 4 known gaps noted (`clusters.txt`) |
| Spell checking | The real mouse against the Windows spell checker: the squiggle, a correction chosen from the context menu, Ctrl+Z, Ignore, typed Japanese left alone | 23 of 23 pass (`spell.txt`) |
| Screen reader | NVDA 2026.3.1 portable, speech read from its log | 55 of 55 pass (`nvda.txt`, `nvda-speech.txt`) |

The machine needs the Japanese keyboard layout with an IME (Google Japanese Input was
already installed here, so no administrator was needed) and an unlocked
desktop, because real key presses go to the foreground window. NVDA is
downloaded as a portable copy on first use, after its signature is checked.

What is still not covered, and why:
- Where the Microsoft Japanese IME's candidate list opens: it is drawn where
  a test cannot find it. (The IME itself is checked: it is made the Japanese
  input method for the length of the run, since this machine's own is Google
  Japanese Input.)
- Chinese input. Microsoft Pinyin's files are on the machine but its language
  feature is not installed, so the keys type Latin letters; installing it is
  a Windows feature install.
- Reconversion.
- Emoji typed as Unicode key input (on-screen keyboards, text expanders):
  characters outside the basic plane are lost, because winit gets each half
  of the pair as its own key. Emoji already in the text are fine. The Windows emoji panel
  could not be opened by injected keys, so that path is not checked.
- Narrator and JAWS.
- How typing feels on a long scene. That is a number, not a check: see
  [Typing cost](#typing-cost).
- CI. The checks need an interactive Windows session, which the repository's
  runners (Linux) are not. They are run by hand, or by an agent, on a
  Windows desktop.

Byron and Housecat reuse the harness by pointing `Test-Ime.ps1` at their own
editor's accessible name and writing their own NVDA steps file.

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
`uia-tree.txt`, `spike-light.png`, `spike-dark.png`, and from the harness
`ime-scene.txt`, `ime-target.txt`, `nvda.txt` and `nvda-speech.txt`.
