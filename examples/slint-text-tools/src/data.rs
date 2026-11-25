//! Deterministic sample text: a long mixed English and Japanese scene and
//! 50,000 translation segments, with glossary terms, typos, marker links and
//! inline tags for the marks to find.

use std::ops::Range;

use tools_frontend_slint::marks::{Mark, MarkKind};

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }
    pub fn next(&mut self) -> u64 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

const SUBJECTS: &[&str] = &[
    "The keeper",
    "Mara",
    "The old lighthouse",
    "Her brother",
    "The harbour master",
    "A stranger",
    "The tide",
    "Every lamp in the village",
];
const VERBS: &[&str] = &[
    "watched",
    "remembered",
    "counted",
    "ignored",
    "followed",
    "repaired",
    "wrote down",
    "waited for",
    "listened to",
    "carried",
];
const OBJECTS: &[&str] = &[
    "the lighthouse beam",
    "the letters from the mainland",
    "a boat that never arrived",
    "the names carved into the stair",
    "the weather glass",
    "what the keeper had promised",
    "the last ferry of the season",
    "a lamp nobody had lit",
    "the sound under the floor",
    "three winters of logbooks",
];
const TAILS: &[&str] = &[
    "until the fog came in",
    "as if nothing had changed",
    "while the gulls argued on the roof",
    "long after the others had gone to bed",
    "without saying a word about it",
    "because someone had to",
    "and did not look back",
    "although it was already too late",
];
const JAPANESE: &[&str] = &[
    "灯台守は毎晩、同じ時刻に階段を上った。",
    "港の人々は灯台の光を当たり前のものだと思っていた。",
    "「まだ帰ってこないの？」と彼女は小さな声で尋ねた。",
    "霧が海から上がってくると、村は音を失った。",
    "古い日誌には、三年分の天気と名前だけが書かれていた。",
    "ランプに火を入れるのは、いつも灯台守の仕事だった。",
    "彼は答えず、窓の外のフェリーを見ていた。",
    "手紙は本土から届いたが、誰も封を切らなかった。",
];
const MIXED: &[&str] = &[
    "Mara called it 灯台 even in her letters, never the lighthouse.",
    "The sign read 「立入禁止」 and, underneath, KEEP OUT in flaking paint.",
    "He signed the logbook 灯台守 — keeper — and the date, 1987年11月3日.",
    "\"お疲れさま,\" the harbour master said, in an accent nobody could place.",
];

fn sentence(rng: &mut Rng, out: &mut String) {
    out.push_str(rng.pick(SUBJECTS));
    out.push(' ');
    // A typo now and then for the QA squiggle.
    if rng.below(40) == 0 {
        out.push_str("recieved teh news and ");
    }
    out.push_str(rng.pick(VERBS));
    out.push(' ');
    out.push_str(rng.pick(OBJECTS));
    if rng.below(3) > 0 {
        out.push(' ');
        out.push_str(rng.pick(TAILS));
    }
    out.push('.');
}

/// A scene of at least `words` whitespace-separated words, with a Japanese or
/// mixed-script paragraph about every fifth paragraph and a marker link in
/// about every fourth.
pub fn scene(words: usize) -> String {
    let mut rng = Rng::new(7);
    let mut out = String::new();
    let mut marker = 1;
    let mut paragraph = 0;
    while out.split_whitespace().count() < words {
        if paragraph > 0 {
            out.push_str("\n\n");
        }
        if paragraph % 5 == 3 {
            for index in 0..3 + rng.below(3) {
                if index > 0 && paragraph % 10 == 8 {
                    out.push(' ');
                }
                out.push_str(if paragraph % 10 == 8 {
                    rng.pick(MIXED)
                } else {
                    rng.pick(JAPANESE)
                });
            }
        } else {
            for index in 0..3 + rng.below(4) {
                if index > 0 {
                    out.push(' ');
                }
                sentence(&mut rng, &mut out);
            }
            if paragraph % 4 == 1 {
                out.push_str(&format!(" [[marker-{marker}]]"));
                marker += 1;
            }
        }
        paragraph += 1;
    }
    out
}

/// A Japanese scene of at least `chars` characters: no spaces, paragraphs of three to five
/// sentences separated by a blank line.
pub fn scene_japanese(chars: usize) -> String {
    let mut rng = Rng::new(13);
    let mut out = String::new();
    let mut count = 0;
    while count < chars {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        for _ in 0..3 + rng.below(3) {
            let sentence = rng.pick(JAPANESE);
            count += sentence.chars().count();
            out.push_str(sentence);
        }
    }
    out
}

/// One paragraph of at least `chars` characters with no line break in it.
pub fn one_paragraph(chars: usize, japanese: bool) -> String {
    let mut rng = Rng::new(17);
    let mut out = String::new();
    let mut count = 0;
    while count < chars {
        let before = out.len();
        if japanese {
            out.push_str(rng.pick(JAPANESE));
        } else {
            if !out.is_empty() {
                out.push(' ');
            }
            sentence(&mut rng, &mut out);
        }
        count += out[before..].chars().count();
    }
    out
}

pub const GLOSSARY: &[&str] = &["灯台守", "灯台", "lighthouse", "keeper", "harbour master"];
const TYPOS: &[&str] = &["teh", "recieved"];

fn push_all(text: &str, needle: &str, kind: MarkKind, marks: &mut Vec<Mark>) {
    for (start, found) in text.match_indices(needle) {
        marks.push(Mark::new(start..start + found.len(), kind, found));
    }
}

fn tag_ranges(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut ranges = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'{' {
            let mut end = index + 1;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end > index + 1 && end < bytes.len() && bytes[end] == b'}' {
                ranges.push(index..end + 1);
                index = end + 1;
                continue;
            }
        }
        index += 1;
    }
    ranges
}

/// The tags (`{1}`, `{2}`) of a segment, in order.
pub fn tags(text: &str) -> Vec<String> {
    tag_ranges(text)
        .into_iter()
        .map(|range| text[range].to_owned())
        .collect()
}

/// Every mark in `text`: glossary hits, typos, `[[marker-N]]` links and tags.
/// Overlaps are resolved by the styling (the earlier, longer mark wins).
pub fn find_marks(text: &str) -> Vec<Mark> {
    let mut marks = find_structure(text);
    for typo in TYPOS {
        push_all(text, typo, MarkKind::Squiggle, &mut marks);
    }
    sort_marks(&mut marks);
    marks
}

/// Longer marks first among those starting together, so "灯台守" beats "灯台".
pub fn sort_marks(marks: &mut [Mark]) {
    marks.sort_by_key(|mark| (mark.range.start, std::cmp::Reverse(mark.range.end)));
}

/// The marks of `text` other than spelling, for a text a spell checker reads.
pub fn find_structure(text: &str) -> Vec<Mark> {
    let mut marks = Vec::new();
    for term in GLOSSARY {
        push_all(text, term, MarkKind::Glossary, &mut marks);
    }
    push_all(text, "  ", MarkKind::Warning, &mut marks);
    for (start, _) in text.match_indices("[[") {
        if let Some(length) = text[start..].find("]]") {
            marks.push(Mark::new(
                start..start + length + 2,
                MarkKind::Link,
                &text[start + 2..start + length],
            ));
        }
    }
    for range in tag_ranges(text) {
        let target = text[range.clone()].to_owned();
        marks.push(Mark::new(range, MarkKind::Tag, target).atomic());
    }
    sort_marks(&mut marks);
    marks
}

pub struct Segment {
    pub source: String,
    pub target: String,
    /// 0 untranslated, 1 draft, 2 translated, 3 reviewed, 4 rejected.
    pub status: u8,
}

/// `count` segments. About a third are Japanese sources, a fifth carry
/// inline tags and 60% already have a target.
pub fn segments(count: usize) -> Vec<Segment> {
    let mut rng = Rng::new(11);
    (0..count)
        .map(|index| {
            let japanese = index % 3 == 1;
            let mut source = String::new();
            if japanese {
                source.push_str(rng.pick(JAPANESE));
            } else {
                sentence(&mut rng, &mut source);
            }
            if index % 5 == 2 {
                let split = source
                    .char_indices()
                    .nth(source.chars().count() / 2)
                    .map_or(0, |(at, _)| at);
                source.insert_str(split, "{1}");
                source.push_str("{2}");
            }
            let status = match rng.below(10) {
                0..=3 => 0,
                4 | 5 => 1,
                6 | 7 => 2,
                8 => 3,
                _ => 4,
            };
            let mut target = String::new();
            if status > 0 {
                if japanese {
                    sentence(&mut rng, &mut target);
                } else {
                    target.push_str(rng.pick(JAPANESE));
                }
                // Some translations drop a tag: the row's chips turn red.
                if index % 5 == 2 {
                    target.push_str(if index % 10 == 2 { "{1}{2}" } else { "{1}" });
                }
            }
            Segment {
                source,
                target,
                status,
            }
        })
        .collect()
}
