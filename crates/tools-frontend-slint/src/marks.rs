//! Inline marks over plain text: QA squiggles, glossary hits, links and tag
//! placeholders.
//!
//! Slint's `TextInput` and `Text` draw one colour and no decorations, so marks
//! are drawn by a `StyledText` that shows the same text. [`styled`] turns the
//! text and its marks into that `StyledText`; `ProseEditor` and `MarkedText`
//! (`ui/editor.slint`) lay it out exactly where the plain text would be.
//!
//! Marks are byte ranges into the text. They are app data: the app keeps them,
//! moves them when the text changes and answers "what is under the caret" with
//! [`mark_at`], which is how a keyboard user follows a link.

use std::fmt::Write as _;
use std::ops::Range;

use crate::theme::{Palette, Rgba8};

/// What a mark means, which decides how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkKind {
    /// A QA or spelling problem: underlined in the danger colour.
    Squiggle,
    /// A softer warning: underlined in the warning colour.
    Warning,
    /// A glossary term hit: underlined in the success colour.
    Glossary,
    /// A link (Byron marker, cross-reference): the accent colour, underlined.
    Link,
    /// An inline tag placeholder: drawn as inline code, or as a box in an editor.
    Tag,
    /// A highlighted range (a search hit, a changed passage). Only editors'
    /// decorations draw it; in styled text it is left plain.
    Highlight,
}

/// One mark over `range` (bytes). `target` is the app's id for it: the link
/// destination, the QA finding or the glossary entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub range: Range<usize>,
    pub kind: MarkKind,
    pub target: String,
    /// What the mark is, in words, for a tooltip and a screen reader. Empty
    /// for the default: the kind and the target.
    pub label: String,
    /// One unit in an editor: see `EditorMark.atomic`.
    pub atomic: bool,
}

/// Where the emoji that ends at byte `offset` of `text` starts, when it is made
/// of several characters: a flag, a skin tone, a sequence joined with
/// zero-width joiners, a keycap. Backspace removes such an emoji whole, because
/// what one character less leaves is a different or a broken emoji. `None` for
/// anything else, including a letter with combining marks, where Backspace
/// taking only the last mark is what people expect.
pub fn emoji_start(text: &str, offset: usize) -> Option<usize> {
    use unicode_segmentation::UnicodeSegmentation;
    let before = text.get(..offset)?;
    let (start, cluster) = before.grapheme_indices(true).next_back()?;
    // A zero-width joiner alone does not make an emoji: Indic scripts join letters with it.
    let pictograph = |ch: char| matches!(ch as u32, 0x2190..=0x2BFF | 0x3030 | 0x303D | 0x3297 | 0x3299 | 0x1F000..=0x1FAFF);
    let joined = |ch: char| matches!(ch as u32, 0xFE0F | 0x20E3 | 0x1F3FB..=0x1F3FF | 0x1F1E6..=0x1F1FF | 0xE0020..=0xE007F);
    let emoji = cluster.chars().any(joined)
        || (cluster.contains('\u{200D}') && cluster.chars().any(pictograph));
    (cluster.chars().count() > 1 && emoji).then_some(start)
}

/// Where a word deletion from `offset` (Ctrl+Delete forward, Ctrl+Backspace
/// back) has to stop so that it does not take part of an atomic mark: the
/// near edge of the first atom within reach. `None` when no atom is within
/// reach and the text field's own word deletion is safe. Reach is generous:
/// the next word and whatever lies between it and the word after, because
/// platforms differ on where a word deletion ends.
pub fn word_delete_stop(
    text: &str,
    offset: usize,
    forward: bool,
    atoms: impl IntoIterator<Item = (i32, i32)>,
) -> Option<usize> {
    use unicode_segmentation::UnicodeSegmentation;
    text.get(..offset)?;
    let atoms = atoms
        .into_iter()
        .map(|(start, end)| (start.max(0) as usize, end.max(0) as usize))
        .filter(|(start, end)| start < end);
    if forward {
        let mut words = text[offset..]
            .unicode_word_indices()
            .map(|(at, _)| offset + at);
        let reach = words.nth(1).unwrap_or(text.len());
        let stop = atoms
            .filter(|&(start, end)| start < reach && end > offset && start > offset)
            .map(|(start, _)| start)
            .min()?;
        // Not past the end of the line: a word deletion leaves the paragraph break. At the
        // end of a line it takes the break itself and no more.
        Some(match text[offset..stop].find('\n') {
            Some(0) => offset + 1,
            Some(line_end) => offset + line_end,
            None => stop,
        })
    } else {
        let mut words = text[..offset]
            .unicode_word_indices()
            .rev()
            .map(|(at, word)| at + word.len());
        let reach = words.nth(1).unwrap_or(0);
        let stop = atoms
            .filter(|&(start, end)| end > reach && start < offset && end < offset)
            .map(|(_, end)| end)
            .max()?;
        Some(match text[stop..offset].rfind('\n') {
            Some(line_start) if stop + line_start + 1 == offset => offset - 1,
            Some(line_start) => stop + line_start + 1,
            None => stop,
        })
    }
}

/// Which of `atoms` (start and end offsets) `offset` is strictly inside
/// (`edge` 0), is the end of (`edge` below 0) or is the start of (`edge` above
/// 0). The editor asks this to keep the caret out of atomic marks.
pub fn atom_at(
    atoms: impl IntoIterator<Item = (i32, i32)>,
    offset: i32,
    edge: i32,
) -> Option<(i32, i32)> {
    atoms.into_iter().find(|&(start, end)| match edge {
        0 => start < offset && offset < end,
        edge if edge < 0 => end == offset && start < end,
        _ => start == offset && start < end,
    })
}

impl Mark {
    pub fn new(range: Range<usize>, kind: MarkKind, target: impl Into<String>) -> Self {
        Self {
            range,
            kind,
            target: target.into(),
            label: String::new(),
            atomic: false,
        }
    }

    /// Makes it one unit in an editor: the caret steps over it and Backspace
    /// removes all of it. For inline tags.
    pub fn atomic(mut self) -> Self {
        self.atomic = true;
        self
    }

    /// Says what the mark is: "Spelling: teh, did you mean the?".
    pub fn labelled(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// The label, or the kind and the target when none was given.
    pub fn label(&self) -> String {
        if !self.label.is_empty() {
            return self.label.clone();
        }
        let kind = match self.kind {
            MarkKind::Squiggle => "Problem",
            MarkKind::Warning => "Warning",
            MarkKind::Glossary => "Glossary",
            MarkKind::Link => "Link",
            MarkKind::Tag => "Tag",
            MarkKind::Highlight => "Highlight",
        };
        format!("{kind}: {}", self.target)
    }
}

/// The `[EditorMark]` model for `ProseEditor.decorations` from a list of
/// marks. It is a macro because `EditorMark` and `MarkStyle` are generated in
/// the application: export both from the app's root `.slint` file and call it
/// where they are in scope.
///
/// ```ignore
/// window.set_scene_decorations(tools_frontend_slint::editor_marks!(&marks));
/// ```
#[macro_export]
macro_rules! editor_marks {
    ($marks:expr) => {{
        let marks: &[$crate::marks::Mark] = $marks;
        $crate::slint::ModelRc::new($crate::slint::VecModel::from(
            marks
                .iter()
                .map(|mark| EditorMark {
                    start: mark.range.start as i32,
                    end: mark.range.end as i32,
                    style: match mark.kind {
                        $crate::marks::MarkKind::Squiggle => MarkStyle::Squiggle,
                        $crate::marks::MarkKind::Warning => MarkStyle::Warning,
                        $crate::marks::MarkKind::Glossary => MarkStyle::Glossary,
                        $crate::marks::MarkKind::Link => MarkStyle::Link,
                        $crate::marks::MarkKind::Tag => MarkStyle::Tag,
                        $crate::marks::MarkKind::Highlight => MarkStyle::Highlight,
                    },
                    label: mark.label().into(),
                    target: mark.target.as_str().into(),
                    interactive: mark.kind == $crate::marks::MarkKind::Link,
                    atomic: mark.atomic,
                })
                .collect::<Vec<_>>(),
        ))
    }};
}

/// Colours of the marks, from a theme palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkColors {
    pub squiggle: Rgba8,
    pub warning: Rgba8,
    pub glossary: Rgba8,
}

impl From<&Palette> for MarkColors {
    fn from(palette: &Palette) -> Self {
        Self {
            squiggle: palette.danger,
            warning: palette.warning,
            glossary: palette.success,
        }
    }
}

/// The mark covering byte `offset`, for "follow the link under the caret".
/// A caret at either edge of a mark counts as inside it.
pub fn mark_at(marks: &[Mark], offset: usize) -> Option<&Mark> {
    marks
        .iter()
        .find(|mark| mark.range.start <= offset && offset <= mark.range.end)
}

/// Moves marks across an edit that replaced `removed` bytes at `at` with
/// `inserted` bytes. Marks the edit touches are dropped (the app recomputes
/// them); marks after it shift.
pub fn shift_marks(marks: &mut Vec<Mark>, at: usize, removed: usize, inserted: usize) {
    let end = at + removed;
    marks.retain_mut(|mark| {
        if mark.range.end <= at {
            return true;
        }
        if mark.range.start >= end {
            mark.range = mark.range.start - removed + inserted..mark.range.end - removed + inserted;
            return true;
        }
        false
    });
}

fn floor_boundary(text: &str, mut index: usize) -> usize {
    index = index.min(text.len());
    while !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

/// Sorted, clamped to the text and to character boundaries, without overlaps
/// (the earlier mark wins) and split at line breaks.
fn normalise<'a>(text: &str, marks: &'a [Mark]) -> Vec<(Range<usize>, &'a Mark)> {
    let mut sorted: Vec<&Mark> = marks.iter().collect();
    sorted.sort_by_key(|mark| (mark.range.start, mark.range.end));
    let mut out = Vec::new();
    let mut cursor = 0;
    for mark in sorted {
        let start = floor_boundary(text, mark.range.start).max(cursor);
        let end = floor_boundary(text, mark.range.end);
        if start >= end {
            continue;
        }
        let mut piece = start;
        for (offset, _) in text[start..end].match_indices('\n') {
            if start + offset > piece {
                out.push((piece..start + offset, mark));
            }
            piece = start + offset + 1;
        }
        if end > piece {
            out.push((piece..end, mark));
        }
        cursor = end;
    }
    out
}

fn escape_into(out: &mut String, text: &str) {
    for ch in text.chars() {
        // CommonMark lets any ASCII punctuation be backslash-escaped.
        if ch.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(ch);
    }
}

fn link_target(target: &str) -> String {
    let mut out = String::new();
    for byte in target.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b':' | b'/' | b'#' | b'-') {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn hex(color: Rgba8) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

fn open(out: &mut String, mark: &Mark, colors: &MarkColors) {
    match mark.kind {
        MarkKind::Squiggle => {
            let _ = write!(out, "<font color=\"{}\"><u>", hex(colors.squiggle));
        }
        MarkKind::Warning => {
            let _ = write!(out, "<font color=\"{}\"><u>", hex(colors.warning));
        }
        MarkKind::Glossary => {
            let _ = write!(out, "<font color=\"{}\"><u>", hex(colors.glossary));
        }
        MarkKind::Link => out.push('['),
        MarkKind::Tag | MarkKind::Highlight => {}
    }
}

fn close(out: &mut String, mark: &Mark) {
    match mark.kind {
        MarkKind::Squiggle | MarkKind::Warning | MarkKind::Glossary => out.push_str("</u></font>"),
        MarkKind::Link => {
            let _ = write!(out, "]({})", link_target(&mark.target));
        }
        MarkKind::Tag | MarkKind::Highlight => {}
    }
}

/// One line of the text as Markdown that renders as exactly that line.
fn line_markdown(
    out: &mut String,
    text: &str,
    line: Range<usize>,
    marks: &[(Range<usize>, &Mark)],
    colors: &MarkColors,
) {
    let content = &text[line.clone()];
    if content.is_empty() {
        // An empty Markdown line ends the paragraph instead of making an empty
        // one; a zero-width space keeps the line.
        out.push('\u{200B}');
        return;
    }
    // Markdown strips a line's leading and trailing spaces (and indents make
    // code blocks), so those are written as character references.
    let lead = content.len() - content.trim_start_matches([' ', '\t']).len();
    let trail = content.len() - content.trim_end_matches([' ', '\t']).len();
    let (lead, trail) = if lead == content.len() {
        (lead, 0)
    } else {
        (lead, trail)
    };
    let plain = |out: &mut String, range: Range<usize>| {
        let mut index = range.start;
        for ch in text[range.clone()].chars() {
            let local = index - line.start;
            if (ch == ' ' || ch == '\t') && (local < lead || local >= content.len() - trail) {
                let _ = write!(out, "&#{};", ch as u32);
            } else if ch.is_ascii_punctuation() {
                out.push('\\');
                out.push(ch);
            } else {
                out.push(ch);
            }
            index += ch.len_utf8();
        }
    };
    let mut cursor = line.start;
    for (range, mark) in marks
        .iter()
        .filter(|(range, _)| range.start >= line.start && range.end <= line.end)
    {
        plain(out, cursor..range.start);
        if mark.kind == MarkKind::Tag {
            // Inline code: the backtick run must be longer than any in the content.
            let content = &text[range.clone()];
            let longest = content
                .split(|ch| ch != '`')
                .map(str::len)
                .max()
                .unwrap_or(0);
            let fence = "`".repeat(longest + 1);
            let pad = if content.starts_with('`') || content.ends_with('`') {
                " "
            } else {
                ""
            };
            let _ = write!(out, "{fence}{pad}{content}{pad}{fence}");
        } else {
            open(out, mark, colors);
            let mut inner = String::new();
            escape_into(&mut inner, &text[range.clone()]);
            out.push_str(&inner);
            close(out, mark);
        }
        cursor = range.end;
    }
    plain(out, cursor..line.end);
}

/// The Markdown `StyledText` parses back into `text` with `marks` styled.
/// Every line of `text` becomes one paragraph, so the layout matches a
/// `TextInput` showing `text`.
pub fn marked_markdown(text: &str, marks: &[Mark], colors: &MarkColors) -> String {
    let marks = normalise(text, marks);
    let mut out = String::with_capacity(text.len() + text.len() / 8 + marks.len() * 40);
    let mut start = 0;
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        line_markdown(&mut out, text, start..start + line.len(), &marks, colors);
        start += line.len() + 1;
    }
    out
}

/// `text` with `marks` as a `StyledText` for `ProseEditor.marks` or
/// `MarkedText.text`. Falls back to the unmarked text if the styled form
/// can't be built, so marks never hide text.
pub fn styled(text: &str, marks: &[Mark], colors: &MarkColors) -> slint::StyledText {
    slint::StyledText::from_markdown(&marked_markdown(text, marks, colors))
        .unwrap_or_else(|_| slint::StyledText::from_plain_text(text))
}

/// One token of a word-level inline diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffToken {
    Equal(String),
    Removed(String),
    Added(String),
}

/// Computes a word-level diff between `before` and `after` using LCS over
/// whitespace-delimited tokens, merging consecutive tokens of the same kind.
pub fn word_diff(before: &str, after: &str) -> Vec<DiffToken> {
    let a: Vec<&str> = before.split_inclusive(char::is_whitespace).collect();
    let b: Vec<&str> = after.split_inclusive(char::is_whitespace).collect();
    let (n, m) = (a.len(), b.len());
    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if a[i] == b[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let mut raw: Vec<DiffToken> = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            raw.push(DiffToken::Equal(a[i].to_owned()));
            i += 1;
            j += 1;
        } else if i < n && (j == m || dp[i + 1][j] >= dp[i][j + 1]) {
            raw.push(DiffToken::Removed(a[i].to_owned()));
            i += 1;
        } else {
            raw.push(DiffToken::Added(b[j].to_owned()));
            j += 1;
        }
    }
    let mut merged: Vec<DiffToken> = Vec::with_capacity(raw.len());
    for token in raw {
        match (merged.last_mut(), token) {
            (Some(DiffToken::Equal(prev)), DiffToken::Equal(s))
            | (Some(DiffToken::Removed(prev)), DiffToken::Removed(s))
            | (Some(DiffToken::Added(prev)), DiffToken::Added(s)) => prev.push_str(&s),
            (_, next) => merged.push(next),
        }
    }
    merged
}

/// Renders a word-level diff between `before` and `after` as a `StyledText` for
/// `InlineDiff.styled` (red strikethrough removals, green underlined additions).
pub fn inline_diff_styled(before: &str, after: &str, palette: &Palette) -> slint::StyledText {
    let mut md = String::new();
    let danger = hex(palette.danger);
    let success = hex(palette.success);
    let wrap_trimmed = |out: &mut String, text: &str, open: &str, close: &str| {
        let lead_len = text.len() - text.trim_start_matches(char::is_whitespace).len();
        let trimmed = text[lead_len..].trim_end_matches(char::is_whitespace);
        let trail_start = lead_len + trimmed.len();
        escape_into(out, &text[..lead_len]);
        if !trimmed.is_empty() {
            out.push_str(open);
            escape_into(out, trimmed);
            out.push_str(close);
        }
        escape_into(out, &text[trail_start..]);
    };
    for token in word_diff(before, after) {
        match token {
            DiffToken::Equal(text) => escape_into(&mut md, &text),
            DiffToken::Removed(text) => {
                let open = format!("<font color=\"{danger}\">~~");
                wrap_trimmed(&mut md, &text, &open, "~~</font>");
            }
            DiffToken::Added(text) => {
                let open = format!("<font color=\"{success}\"><u>");
                wrap_trimmed(&mut md, &text, &open, "</u></font>");
            }
        }
    }
    slint::StyledText::from_markdown(&md)
        .unwrap_or_else(|_| slint::StyledText::from_plain_text(after))
}

/// Accessible plain-text transcript of the word diff between `before` and `after`,
/// naming removed and added runs for screen readers (`InlineDiff.plain-text`).
pub fn inline_diff_transcript(before: &str, after: &str) -> String {
    let mut parts = Vec::new();
    for token in word_diff(before, after) {
        match token {
            DiffToken::Equal(text) => {
                let t = text.trim();
                if !t.is_empty() {
                    parts.push(t.to_owned());
                }
            }
            DiffToken::Removed(text) => {
                let t = text.trim();
                if !t.is_empty() {
                    parts.push(format!("Removed: {t}"));
                }
            }
            DiffToken::Added(text) => {
                let t = text.trim();
                if !t.is_empty() {
                    parts.push(format!("Added: {t}"));
                }
            }
        }
    }
    parts.join(". ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors() -> MarkColors {
        MarkColors {
            squiggle: Rgba8::new(255, 0, 0, 255),
            warning: Rgba8::new(255, 170, 0, 255),
            glossary: Rgba8::new(0, 128, 0, 255),
        }
    }

    #[test]
    fn plain_text_is_escaped_line_by_line() {
        let markdown = marked_markdown("# Title *not* bold\n\n  1. item_one <b>", &[], &colors());
        assert_eq!(
            markdown,
            "\\# Title \\*not\\* bold\n\u{200B}\n&#32;&#32;1\\. item\\_one \\<b\\>"
        );
    }

    #[test]
    fn marks_wrap_their_ranges() {
        let text = "The cat sat.";
        let marks = [
            Mark::new(4..7, MarkKind::Glossary, "g1"),
            Mark::new(8..11, MarkKind::Link, "marker 7"),
            Mark::new(0..3, MarkKind::Squiggle, "q"),
        ];
        let markdown = marked_markdown(text, &marks, &colors());
        assert_eq!(
            markdown,
            "<font color=\"#ff0000\"><u>The</u></font> <font color=\"#008000\"><u>cat</u></font> [sat](marker%207)\\."
        );
    }

    #[test]
    fn overlapping_marks_keep_the_first_and_marks_split_at_line_breaks() {
        let text = "ab\ncd";
        let marks = [
            Mark::new(0..5, MarkKind::Squiggle, "a"),
            Mark::new(1..2, MarkKind::Link, "b"),
        ];
        let markdown = marked_markdown(text, &marks, &colors());
        assert_eq!(
            markdown,
            "<font color=\"#ff0000\"><u>ab</u></font>\n<font color=\"#ff0000\"><u>cd</u></font>"
        );
    }

    #[test]
    fn ranges_inside_a_character_are_clamped() {
        let text = "日本語";
        let markdown =
            marked_markdown(text, &[Mark::new(1..4, MarkKind::Glossary, "g")], &colors());
        // 1 floors to 0 and 4 to 3: the first character.
        assert_eq!(markdown, "<font color=\"#008000\"><u>日</u></font>本語");
    }

    #[test]
    fn tags_are_inline_code() {
        assert_eq!(
            marked_markdown("a {1} b", &[Mark::new(2..5, MarkKind::Tag, "1")], &colors()),
            "a `{1}` b"
        );
        assert_eq!(
            marked_markdown("`x`", &[Mark::new(0..3, MarkKind::Tag, "1")], &colors()),
            "`` `x` ``"
        );
    }

    #[test]
    fn mark_at_includes_both_edges() {
        let marks = [Mark::new(4..7, MarkKind::Link, "x")];
        assert!(mark_at(&marks, 3).is_none());
        assert_eq!(mark_at(&marks, 4).unwrap().target, "x");
        assert_eq!(mark_at(&marks, 7).unwrap().target, "x");
        assert!(mark_at(&marks, 8).is_none());
    }

    #[test]
    fn edits_shift_later_marks_and_drop_touched_ones() {
        let mut marks = vec![
            Mark::new(0..2, MarkKind::Link, "before"),
            Mark::new(4..6, MarkKind::Link, "touched"),
            Mark::new(10..12, MarkKind::Link, "after"),
        ];
        shift_marks(&mut marks, 5, 1, 3);
        assert_eq!(
            marks
                .iter()
                .map(|mark| (mark.target.as_str(), mark.range.clone()))
                .collect::<Vec<_>>(),
            [("before", 0..2), ("after", 12..14)]
        );
    }

    #[test]
    fn styled_text_keeps_every_line() {
        let text = "one\n\n  two *x*\nthree";
        let styled = styled(text, &[Mark::new(0..3, MarkKind::Squiggle, "q")], &colors());
        assert_ne!(
            styled,
            slint::StyledText::from_plain_text(text),
            "the markdown parsed"
        );
        assert_ne!(styled, slint::StyledText::default());
    }

    #[test]
    fn word_diff_marks_removed_and_added_tokens() {
        let tokens = word_diff("The old pilot watched.", "Teodor Hale watched.");
        assert_eq!(
            tokens,
            vec![
                DiffToken::Removed("The old pilot ".into()),
                DiffToken::Added("Teodor Hale ".into()),
                DiffToken::Equal("watched.".into()),
            ]
        );
        let rendered = inline_diff_styled(
            "The old pilot watched.",
            "Teodor Hale watched.",
            &crate::tokens::DARK,
        );
        assert_ne!(rendered, slint::StyledText::default());
        assert_eq!(
            inline_diff_transcript("The old pilot watched.", "Teodor Hale watched."),
            "Removed: The old pilot. Added: Teodor Hale. watched."
        );
    }
}
