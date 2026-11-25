//! Find and replace over plain text, for `ProseEditor`'s find bar.
//!
//! A query is literal text or a regular expression, matched with or without
//! regard to case. Offsets are UTF-8 bytes, like the editor's. The Slint side
//! reaches these through `ShellRuntime` (`find-step`, `find-error`,
//! `find-replacement`, `find-replace-all`); an app can call them directly to
//! search text that is not in an editor.

use std::ops::Range;

use regex::{Regex, RegexBuilder};

/// How a query is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FindOptions {
    /// Upper and lower case are different letters.
    pub match_case: bool,
    /// The query is a regular expression; otherwise it is literal text.
    pub regex: bool,
}

/// A compiled query.
#[derive(Clone, Debug)]
pub struct Query {
    pattern: Regex,
    regex: bool,
}

impl Query {
    /// Compiles `query`. An empty query finds nothing and is `Ok(None)`. An
    /// invalid regular expression is an error with a one-line reason.
    pub fn new(query: &str, options: FindOptions) -> Result<Option<Self>, String> {
        if query.is_empty() {
            return Ok(None);
        }
        let source = if options.regex {
            query.to_owned()
        } else {
            regex::escape(query)
        };
        RegexBuilder::new(&source)
            .case_insensitive(!options.match_case)
            // `^` and `$` are line ends: an editor's text is many lines.
            .multi_line(true)
            .build()
            .map(|pattern| {
                Some(Self {
                    pattern,
                    regex: options.regex,
                })
            })
            .map_err(|error| {
                // The regex crate's message is several lines with a diagram; keep the reason.
                let message = error.to_string();
                let reason = message
                    .lines()
                    .rev()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or("invalid regular expression");
                reason.trim().trim_start_matches("error: ").to_owned()
            })
    }

    /// Every match in `text`, in order. Empty matches (a pattern such as `x*`
    /// between characters) are left out: there is nothing to select or replace.
    pub fn matches(&self, text: &str) -> Vec<Range<usize>> {
        self.pattern
            .find_iter(text)
            .map(|found| found.range())
            .filter(|range| !range.is_empty())
            .collect()
    }

    /// The matches that touch none of the `protected` ranges (atomic marks:
    /// inline tags). A match that reaches into a tag could not be selected or
    /// replaced without breaking the tag, so it is not a match.
    pub fn matches_outside(&self, text: &str, protected: &[Range<usize>]) -> Vec<Range<usize>> {
        self.scan(text, protected).0
    }

    /// How many candidates were passed over because they touch a `protected`
    /// range, so that an editor can say so ("2 in tags").
    pub fn skipped(&self, text: &str, protected: &[Range<usize>]) -> usize {
        self.scan(text, protected).1
    }

    /// One pass over `text`: the matches clear of every `protected` range, and
    /// how many candidates were rejected for touching one.
    fn scan(&self, text: &str, protected: &[Range<usize>]) -> (Vec<Range<usize>>, usize) {
        if protected.is_empty() {
            return (self.matches(text), 0);
        }
        let touches = |found: &Range<usize>| {
            protected
                .iter()
                .any(|range| found.start < range.end && range.start < found.end)
        };
        let mut matches = Vec::new();
        let mut skipped = 0;
        let mut from = 0;
        while from <= text.len() {
            // `find_at` keeps the whole text as context, for anchors and word boundaries.
            let Some(found) = self.pattern.find_at(text, from).map(|found| found.range()) else {
                break;
            };
            let next_character = |at: usize| {
                text[at..]
                    .chars()
                    .next()
                    .map_or(text.len() + 1, |ch| at + ch.len_utf8())
            };
            if found.is_empty() {
                from = next_character(found.start);
            } else if touches(&found) {
                // Not from the candidate's end: a shorter match may start further on, clear
                // of the tag (`\d.*` in "{1} 23" is "1} 23", and "23" is still there to find).
                skipped += 1;
                from = next_character(found.start);
            } else {
                from = found.end;
                matches.push(found);
            }
        }
        (matches, skipped)
    }

    /// What `template` becomes for the match at `range`. With a regular
    /// expression, `$1`, `${name}` and `$0` are the match's groups; with a
    /// literal query the template is taken as it is.
    pub fn replacement(&self, text: &str, range: Range<usize>, template: &str) -> String {
        if !self.regex {
            return template.to_owned();
        }
        match self.pattern.captures_at(text, range.start) {
            Some(captures) if captures.get(0).is_some_and(|whole| whole.range() == range) => {
                let mut out = String::new();
                captures.expand(template, &mut out);
                out
            }
            _ => template.to_owned(),
        }
    }

    /// `text` with every match replaced, and how many there were.
    pub fn replace_all(&self, text: &str, template: &str) -> (String, usize) {
        self.replace_all_outside(text, template, &[])
    }

    /// The same, leaving alone every match that touches a `protected` range.
    pub fn replace_all_outside(
        &self,
        text: &str,
        template: &str,
        protected: &[Range<usize>],
    ) -> (String, usize) {
        let matches = self.matches_outside(text, protected);
        let mut out = String::with_capacity(text.len());
        let mut cursor = 0;
        for range in &matches {
            out.push_str(&text[cursor..range.start]);
            out.push_str(&self.replacement(text, range.clone(), template));
            cursor = range.end;
        }
        out.push_str(&text[cursor..]);
        (out, matches.len())
    }
}

/// The match to go to from byte offset `from`: forward, the first one starting
/// at or after it; backward, the last one starting before it. Both wrap around.
/// Returns the match's index among `matches`.
pub fn step(matches: &[Range<usize>], from: usize, forward: bool) -> Option<usize> {
    if matches.is_empty() {
        return None;
    }
    Some(if forward {
        matches
            .iter()
            .position(|range| range.start >= from)
            .unwrap_or(0)
    } else {
        matches
            .iter()
            .rposition(|range| range.start < from)
            .unwrap_or(matches.len() - 1)
    })
}

/// `find-step` for Slint: `[start, end, index, count]` of the match to go to,
/// or `[-1, -1, -1, count]` when there is none (`count` is 0 for an empty or
/// invalid query).
pub fn step_for_slint(
    text: &str,
    query: &str,
    options: FindOptions,
    from: i32,
    direction: i32,
) -> [i32; 4] {
    step_outside_for_slint(text, query, options, from, direction, &[])
}

/// The same, among the matches that touch no `protected` range.
pub fn step_outside_for_slint(
    text: &str,
    query: &str,
    options: FindOptions,
    from: i32,
    direction: i32,
    protected: &[Range<usize>],
) -> [i32; 4] {
    let Ok(Some(query)) = Query::new(query, options) else {
        return [-1, -1, -1, 0];
    };
    let matches = query.matches_outside(text, protected);
    match step(&matches, from.max(0) as usize, direction >= 0) {
        Some(index) => [
            matches[index].start as i32,
            matches[index].end as i32,
            index as i32,
            matches.len() as i32,
        ],
        None => [-1, -1, -1, 0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_that_touch_a_protected_range_are_not_matches() {
        let text = "1 {11} a1b <b>b</b>";
        let tags = [2..6, 11..14, 15..19];
        let one = Query::new("1", FindOptions::default()).unwrap().unwrap();
        assert_eq!(one.matches(text).len(), 4);
        assert_eq!(one.matches_outside(text, &tags), [0..1, 8..9]);
        assert_eq!(one.skipped(text, &tags), 2);
        assert_eq!(one.skipped(text, &[]), 0);
        assert_eq!(
            one.replace_all_outside(text, "2", &tags),
            ("2 {11} a2b <b>b</b>".to_owned(), 2)
        );
        // A match that only reaches into a tag is out too.
        let reaching = Query::new("b <", FindOptions::default()).unwrap().unwrap();
        assert!(reaching.matches_outside(text, &tags).is_empty());
        assert_eq!(
            step_outside_for_slint(text, "b", FindOptions::default(), 0, 1, &tags),
            [9, 10, 0, 2]
        );
        assert_eq!(
            step_outside_for_slint(text, "11", FindOptions::default(), 0, 1, &tags),
            [-1, -1, -1, 0]
        );
        // A candidate that starts in a tag and runs on does not hide what follows the tag.
        let digits = Query::new(
            r"\d.*",
            FindOptions {
                match_case: false,
                regex: true,
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            digits.matches_outside("{1} 23", &ranges(&[(0, 3)])),
            ranges(&[(4, 6)])
        );
        assert_eq!(
            digits.replace_all_outside("{1} 23", "n", &ranges(&[(0, 3)])),
            ("{1} n".to_owned(), 1)
        );
        // Every candidate that was rejected is counted, also behind a greedy one.
        assert_eq!(digits.skipped("{1} {2} 23", &ranges(&[(0, 3), (4, 7)])), 2);
        assert_eq!(
            digits.matches_outside("{1} {2} 23", &ranges(&[(0, 3), (4, 7)])),
            ranges(&[(8, 10)])
        );
        // Anchors still see the whole text.
        let word = Query::new(
            r"\bb\b",
            FindOptions {
                match_case: false,
                regex: true,
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            word.matches_outside("ab b <b>", &ranges(&[(5, 8)])),
            ranges(&[(3, 4)])
        );
    }

    fn literal(query: &str, match_case: bool) -> Query {
        Query::new(
            query,
            FindOptions {
                match_case,
                regex: false,
            },
        )
        .unwrap()
        .unwrap()
    }

    fn ranges(pairs: &[(usize, usize)]) -> Vec<Range<usize>> {
        pairs.iter().map(|(start, end)| *start..*end).collect()
    }

    fn regex(query: &str) -> Query {
        Query::new(
            query,
            FindOptions {
                match_case: true,
                regex: true,
            },
        )
        .unwrap()
        .unwrap()
    }

    #[test]
    fn literal_queries_match_text_as_typed() {
        let text = "The cat. the CAT? a.b a+b (cat)";
        assert_eq!(literal("cat", false).matches(text), [4..7, 13..16, 27..30]);
        assert_eq!(literal("cat", true).matches(text), [4..7, 27..30]);
        // Regex punctuation in a literal query is just punctuation.
        assert_eq!(literal("a.b", true).matches(text), ranges(&[(18, 21)]));
        assert_eq!(literal("(cat)", true).matches(text), ranges(&[(26, 31)]));
        assert!(Query::new("", FindOptions::default()).unwrap().is_none());
    }

    #[test]
    fn regular_expressions_match_lines_and_skip_empty_matches() {
        let text = "one\ntwo\nthree";
        assert_eq!(regex("^t\\w+").matches(text), [4..7, 8..13]);
        assert_eq!(regex("x*").matches(text), Vec::<Range<usize>>::new());
        let error = Query::new(
            "(unclosed",
            FindOptions {
                match_case: false,
                regex: true,
            },
        )
        .unwrap_err();
        assert!(error.contains("unclosed group"), "{error}");
        assert!(!error.contains('\n'));
    }

    #[test]
    fn japanese_text_is_found_by_byte_offsets() {
        let text = "灯台守は灯台へ行った。";
        assert_eq!(literal("灯台", false).matches(text), [0..6, 12..18]);
    }

    #[test]
    fn stepping_wraps_in_both_directions() {
        let matches = [2..4, 10..12, 20..22];
        assert_eq!(step(&matches, 0, true), Some(0));
        assert_eq!(step(&matches, 3, true), Some(1));
        assert_eq!(
            step(&matches, 21, true),
            Some(0),
            "forward from the last wraps to the first"
        );
        assert_eq!(step(&matches, 20, false), Some(1));
        assert_eq!(
            step(&matches, 2, false),
            Some(2),
            "backward from the first wraps to the last"
        );
        assert_eq!(step(&[], 0, true), None);
        assert_eq!(
            step_for_slint("a b a", "a", FindOptions::default(), 1, 1),
            [4, 5, 1, 2]
        );
        assert_eq!(
            step_for_slint("a b a", "z", FindOptions::default(), 0, 1),
            [-1, -1, -1, 0]
        );
        assert_eq!(
            step_for_slint(
                "a b a",
                "(",
                FindOptions {
                    regex: true,
                    ..Default::default()
                },
                0,
                1
            ),
            [-1, -1, -1, 0]
        );
    }

    #[test]
    fn replacements_expand_groups_only_for_regular_expressions() {
        let text = "2026-11-23 and 2025-01-02";
        let dates = regex("(\\d+)-(\\d+)-(\\d+)");
        assert_eq!(dates.replacement(text, 0..10, "$3/$2/$1"), "23/11/2026");
        assert_eq!(
            dates.replace_all(text, "$3/$2/$1"),
            ("23/11/2026 and 02/01/2025".to_owned(), 2)
        );
        // A literal query takes the template as it is, dollar signs included.
        let plain = literal("and", true);
        assert_eq!(
            plain.replace_all(text, "$1 &"),
            ("2026-11-23 $1 & 2025-01-02".to_owned(), 1)
        );
        // Replacing with something that contains the query does not loop.
        assert_eq!(
            literal("a", true).replace_all("aaa", "aa"),
            ("aaaaaa".to_owned(), 3)
        );
    }
}
