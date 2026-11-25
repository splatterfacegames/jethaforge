//! Spell checking for editors.
//!
//! A [`SpellChecker`] answers for one language. On Windows the system's
//! checker is used (`ISpellChecker`, the one behind Windows' own text boxes,
//! with the user's dictionaries); elsewhere, or when asked, a Hunspell
//! dictionary read from disk ([`DictionaryChecker`]). Neither is ever asked
//! about text in a script without word spaces (Japanese, Chinese, Korean), so a
//! Japanese sentence in an English document is left alone.
//!
//! [`SpellSession`] is what an app holds: it turns text into squiggle
//! [`Mark`]s for `ProseEditor.decorations`, checks only the paragraphs that
//! changed, and offers the suggestions for the word under the caret as items
//! for the editor's context menu.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use crate::marks::{Mark, MarkKind};

/// A spell checker for one language.
pub trait SpellChecker {
    /// The BCP 47 tag it checks, such as `en-US`.
    fn language(&self) -> &str;
    /// The misspelled stretches of `text`, as UTF-8 byte ranges, in order.
    fn check(&self, text: &str) -> Vec<Range<usize>>;
    /// Corrections for `word`, best first.
    fn suggest(&self, word: &str) -> Vec<String>;
    /// Accepts `word` from now on, in the user's dictionary where there is one.
    fn add(&self, word: &str);
    /// Accepts `word` until the checker is dropped.
    fn ignore(&self, word: &str);
}

/// Scripts written without spaces between words: no word-based checker has
/// anything to say about them.
fn is_unspaced_script(ch: char) -> bool {
    matches!(ch as u32,
        0x2E80..=0x303F   // CJK radicals, punctuation
        | 0x3040..=0x30FF // hiragana, katakana
        | 0x3100..=0x31FF // bopomofo, kana extensions
        | 0x3400..=0x4DBF // CJK extension A
        | 0x4E00..=0x9FFF // CJK unified ideographs
        | 0xAC00..=0xD7AF // hangul syllables
        | 0x1100..=0x11FF // hangul jamo
        | 0xF900..=0xFAFF // CJK compatibility ideographs
        | 0xFF00..=0xFFEF // half- and full-width forms
        | 0x0E00..=0x0E7F // Thai
        | 0x20000..=0x2FA1F // CJK extensions B and later
    )
}

/// Whether a checker should be asked about this stretch of text at all.
fn checkable(word: &str) -> bool {
    word.chars().any(char::is_alphabetic)
        && !word
            .chars()
            .any(|ch| is_unspaced_script(ch) || ch.is_numeric())
}

/// The system's spell checker for `language`, if it has one.
///
/// On Windows that is the Windows spell checker with the user's custom
/// dictionaries. Elsewhere a Hunspell dictionary named after the language
/// (`en_US.aff` and `en_US.dic`) is looked for in the usual places and in
/// `DICPATH`.
pub fn system_checker(language: &str) -> Option<Box<dyn SpellChecker>> {
    #[cfg(windows)]
    {
        windows_checker::WindowsChecker::new(language)
            .map(|checker| Box::new(checker) as Box<dyn SpellChecker>)
    }
    #[cfg(not(windows))]
    {
        DictionaryChecker::from_system(language)
            .map(|checker| Box::new(checker) as Box<dyn SpellChecker>)
    }
}

/// A checker over a Hunspell dictionary (an `.aff` and a `.dic` file).
pub struct DictionaryChecker {
    language: String,
    dictionary: RefCell<spellbook::Dictionary>,
    ignored: RefCell<HashSet<String>>,
}

impl DictionaryChecker {
    /// From the contents of the two files.
    pub fn new(language: impl Into<String>, aff: &str, dic: &str) -> Result<Self, String> {
        let dictionary = spellbook::Dictionary::new(aff, dic).map_err(|error| error.to_string())?;
        Ok(Self {
            language: language.into(),
            dictionary: RefCell::new(dictionary),
            ignored: RefCell::default(),
        })
    }

    /// From the two files as they are on disk. Many dictionaries are not
    /// UTF-8 (LibreOffice's Polish one is ISO-8859-2): the affix file's `SET`
    /// line names the encoding of both, ISO-8859-1 when it has none.
    pub fn from_bytes(language: impl Into<String>, aff: &[u8], dic: &[u8]) -> Result<Self, String> {
        let name = aff
            .split(|&byte| byte == b'\n')
            .find_map(|line| line.strip_prefix(b"SET"))
            .map(|rest| String::from_utf8_lossy(rest).trim().to_ascii_lowercase())
            .unwrap_or_else(|| "iso8859-1".into());
        let label = name.replace("microsoft-cp", "windows-");
        let encoding = encoding_rs::Encoding::for_label(label.as_bytes())
            .ok_or_else(|| format!("the dictionary's encoding {name} is not known"))?;
        let (aff, _, _) = encoding.decode(aff);
        let (dic, _, _) = encoding.decode(dic);
        Self::new(language, &aff, &dic)
    }

    /// From `<directory>/<name>.aff` and `.dic`, where name is the language
    /// with `_` (`en_US`), in each of `directories`.
    pub fn from_directories(language: &str, directories: &[std::path::PathBuf]) -> Option<Self> {
        // As given, and as dictionaries are named: `en_US` for `en-us` or `EN-US`.
        let given = language.replace('-', "_");
        let mut parts = given.split('_');
        let usual = match (parts.next(), parts.next()) {
            (Some(tongue), Some(region)) => {
                format!("{}_{}", tongue.to_lowercase(), region.to_uppercase())
            }
            _ => given.to_lowercase(),
        };
        let names = if usual == given {
            vec![given]
        } else {
            vec![given, usual]
        };
        directories
            .iter()
            .flat_map(|directory| names.iter().map(move |name| (directory, name)))
            .find_map(|(directory, name)| {
                let aff = std::fs::read(directory.join(format!("{name}.aff"))).ok()?;
                let dic = std::fs::read(directory.join(format!("{name}.dic"))).ok()?;
                Self::from_bytes(language, &aff, &dic).ok()
            })
    }

    /// From where Hunspell dictionaries are installed on this system, and from
    /// the directories in the `DICPATH` environment variable.
    pub fn from_system(language: &str) -> Option<Self> {
        let mut directories: Vec<std::path::PathBuf> = std::env::var_os("DICPATH")
            .map(|paths| std::env::split_paths(&paths).collect())
            .unwrap_or_default();
        for known in [
            "/usr/share/hunspell",
            "/usr/share/myspell",
            "/usr/share/myspell/dicts",
            "/Library/Spelling",
            "/usr/local/share/hunspell",
            "/opt/homebrew/share/hunspell",
        ] {
            directories.push(known.into());
        }
        if let Some(home) = std::env::var_os("HOME") {
            directories.push(std::path::Path::new(&home).join("Library/Spelling"));
            directories.push(std::path::Path::new(&home).join(".local/share/hunspell"));
        }
        Self::from_directories(language, &directories)
    }
}

impl SpellChecker for DictionaryChecker {
    fn language(&self) -> &str {
        &self.language
    }

    fn check(&self, text: &str) -> Vec<Range<usize>> {
        let dictionary = self.dictionary.borrow();
        let ignored = self.ignored.borrow();
        let accepted =
            |word: &str| !checkable(word) || ignored.contains(word) || dictionary.check(word);
        let words: Vec<(usize, &str)> = text.unicode_word_indices().collect();
        let mut wrong = Vec::new();
        let mut index = 0;
        while index < words.len() {
            // Words joined by hyphens are tried whole first: "alley-oop" is in a dictionary
            // that has no "oop".
            let mut last = index;
            while last + 1 < words.len()
                && &text[words[last].0 + words[last].1.len()..words[last + 1].0] == "-"
            {
                last += 1;
            }
            let whole = &text[words[index].0..words[last].0 + words[last].1.len()];
            // `accepted` is also true of what is not checked at all (digits, Japanese): that
            // says nothing about the Latin words joined to it.
            if last == index || !checkable(whole) || !accepted(whole) {
                wrong.extend(
                    words[index..=last]
                        .iter()
                        .filter(|(_, word)| !accepted(word))
                        .map(|&(start, word)| start..start + word.len()),
                );
            }
            index = last + 1;
        }
        wrong
    }

    fn suggest(&self, word: &str) -> Vec<String> {
        let mut suggestions = Vec::new();
        self.dictionary.borrow().suggest(word, &mut suggestions);
        suggestions
    }

    fn add(&self, word: &str) {
        // A word the dictionary can't take (bad flags) is ignored instead.
        if self.dictionary.borrow_mut().add(word).is_err() {
            self.ignore(word);
        }
    }

    fn ignore(&self, word: &str) {
        self.ignored.borrow_mut().insert(word.to_owned());
    }
}

#[cfg(windows)]
mod windows_checker {
    use std::ops::Range;

    use windows::Win32::Foundation::S_OK;
    use windows::Win32::Globalization::{ISpellChecker, ISpellCheckerFactory, SpellCheckerFactory};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree,
    };
    use windows::core::{HSTRING, PWSTR};

    /// The Windows spell checker (`ISpellChecker`) for one language.
    pub struct WindowsChecker {
        language: String,
        checker: ISpellChecker,
    }

    impl WindowsChecker {
        pub fn new(language: &str) -> Option<Self> {
            // SAFETY: plain COM calls on the calling thread. `CoInitializeEx` on a thread
            // that is already initialised (the UI thread is) only adds a reference.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let factory: ISpellCheckerFactory =
                    CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER).ok()?;
                let tag = HSTRING::from(language);
                if !factory.IsSupported(&tag).ok()?.as_bool() {
                    return None;
                }
                let checker = factory.CreateSpellChecker(&tag).ok()?;
                Some(Self {
                    language: language.to_owned(),
                    checker,
                })
            }
        }
    }

    impl super::SpellChecker for WindowsChecker {
        fn language(&self) -> &str {
            &self.language
        }

        fn check(&self, text: &str) -> Vec<Range<usize>> {
            // Windows counts in UTF-16 units; the editor in UTF-8 bytes.
            let mut byte_at_unit = Vec::with_capacity(text.len() + 1);
            for (byte, ch) in text.char_indices() {
                for _ in 0..ch.len_utf16() {
                    byte_at_unit.push(byte);
                }
            }
            byte_at_unit.push(text.len());
            let mut ranges = Vec::new();
            // SAFETY: COM calls with a valid string; every interface is released on drop.
            unsafe {
                let Ok(errors) = self.checker.Check(&HSTRING::from(text)) else {
                    return ranges;
                };
                loop {
                    let mut error = None;
                    if errors.Next(&mut error) != S_OK {
                        break;
                    }
                    let Some(error) = error else { break };
                    let (Ok(start), Ok(length)) = (error.StartIndex(), error.Length()) else {
                        continue;
                    };
                    let (start, end) = (start as usize, (start + length) as usize);
                    if end < byte_at_unit.len() && start < end {
                        let range = byte_at_unit[start]..byte_at_unit[end];
                        if super::checkable(&text[range.clone()]) {
                            ranges.push(range);
                        }
                    }
                }
            }
            ranges
        }

        fn suggest(&self, word: &str) -> Vec<String> {
            let mut suggestions = Vec::new();
            // SAFETY: as above; each returned string is freed with `CoTaskMemFree`.
            unsafe {
                let Ok(found) = self.checker.Suggest(&HSTRING::from(word)) else {
                    return suggestions;
                };
                loop {
                    let mut item = [PWSTR::null()];
                    let mut fetched = 0;
                    if found.Next(&mut item, Some(&mut fetched)) != S_OK
                        || fetched == 0
                        || item[0].is_null()
                    {
                        break;
                    }
                    if let Ok(text) = item[0].to_string() {
                        suggestions.push(text);
                    }
                    CoTaskMemFree(Some(item[0].0 as *const _));
                }
            }
            suggestions
        }

        fn add(&self, word: &str) {
            // SAFETY: as above.
            unsafe {
                let _ = self.checker.Add(&HSTRING::from(word));
            }
        }

        fn ignore(&self, word: &str) {
            // SAFETY: as above.
            unsafe {
                let _ = self.checker.Ignore(&HSTRING::from(word));
            }
        }
    }
}

/// An entry for the editor's context menu, offered for a misspelled word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpellMenuItem {
    /// Pass it back to [`SpellSession::resolve`] when it is chosen.
    pub action_id: String,
    pub label: String,
}

/// The `[MenuEntry]` model for `ProseEditor.context-items` from a session's
/// menu items, with a separator after them. A macro because `MenuEntry` and
/// `MenuItemKind` are generated in the application: call it where they are in
/// scope.
///
/// ```ignore
/// window.set_context_items(tools_frontend_slint::spell_menu!(&session.menu(word)));
/// ```
#[macro_export]
macro_rules! spell_menu {
    ($items:expr) => {{
        let items: &[$crate::spell::SpellMenuItem] = $items;
        let mut entries: Vec<MenuEntry> = items
            .iter()
            .enumerate()
            .map(|(index, item)| MenuEntry {
                kind: MenuItemKind::Action,
                key: format!("spell/{index}").into(),
                action_id: item.action_id.as_str().into(),
                label: item.label.as_str().into(),
                enabled: !item.action_id.is_empty(),
                ..Default::default()
            })
            .collect();
        if !entries.is_empty() {
            entries.push(MenuEntry {
                kind: MenuItemKind::Separator,
                key: "spell/separator".into(),
                ..Default::default()
            });
        }
        $crate::slint::ModelRc::new($crate::slint::VecModel::from(entries))
    }};
}

/// What choosing a [`SpellMenuItem`] asks the app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpellAction {
    /// Replace `range` of the text with `with` (`ProseEditor.replace-range`).
    Replace { range: Range<usize>, with: String },
    /// The word is accepted now: check the text again.
    Recheck,
}

/// Spell checking for one editor: marks for its text and menu items for the
/// word under the caret.
pub struct SpellSession {
    checker: Box<dyn SpellChecker>,
    /// Misspelled ranges per paragraph already checked, relative to it.
    paragraphs: RefCell<HashMap<String, Vec<Range<usize>>>>,
    /// How many paragraphs the last [`Self::marks`] had to check.
    checked: std::cell::Cell<usize>,
}

const SUGGEST: &str = "spell.suggest:";
const ADD: &str = "spell.add:";
const IGNORE: &str = "spell.ignore:";

impl SpellSession {
    pub fn new(checker: Box<dyn SpellChecker>) -> Self {
        Self {
            checker,
            paragraphs: RefCell::default(),
            checked: Default::default(),
        }
    }

    /// For the system's checker of `language`; `None` if there is none.
    pub fn for_language(language: &str) -> Option<Self> {
        system_checker(language).map(Self::new)
    }

    pub fn language(&self) -> &str {
        self.checker.language()
    }

    /// A squiggle for every misspelled word of `text`. Only paragraphs (lines)
    /// that were not in the previous text are checked, so calling this on
    /// every edit costs one paragraph.
    pub fn marks(&self, text: &str) -> Vec<Mark> {
        let mut known = self.paragraphs.borrow_mut();
        let mut next = HashMap::with_capacity(known.len());
        let mut marks = Vec::new();
        let mut checked = 0;
        let mut start = 0;
        for paragraph in text.split('\n') {
            if !next.contains_key(paragraph) {
                let ranges = known.remove(paragraph).unwrap_or_else(|| {
                    checked += 1;
                    self.checker.check(paragraph)
                });
                next.insert(paragraph.to_owned(), ranges);
            }
            for range in &next[paragraph] {
                let word = &paragraph[range.clone()];
                marks.push(
                    Mark::new(
                        start + range.start..start + range.end,
                        MarkKind::Squiggle,
                        word,
                    )
                    .labelled(format!("Spelling: {word}")),
                );
            }
            start += paragraph.len() + 1;
        }
        *known = next;
        self.checked.set(checked);
        marks
    }

    /// The misspelled word of `text` that `offset` is in or at the end of.
    pub fn misspelling_at(&self, text: &str, offset: usize) -> Option<Range<usize>> {
        let checked = self.checked.get();
        let found = self
            .marks(text)
            .into_iter()
            .map(|mark| mark.range)
            .find(|range| range.start <= offset && offset <= range.end);
        self.checked.set(checked);
        found
    }

    /// How many paragraphs the last call to [`Self::marks`] checked.
    pub fn paragraphs_checked(&self) -> usize {
        self.checked.get()
    }

    /// Menu items for the misspelled `word`: up to five suggestions, then
    /// "Add to dictionary" and "Ignore".
    pub fn menu(&self, word: &str) -> Vec<SpellMenuItem> {
        let mut items: Vec<SpellMenuItem> = self
            .checker
            .suggest(word)
            .into_iter()
            .take(5)
            .map(|suggestion| SpellMenuItem {
                action_id: format!("{SUGGEST}{suggestion}"),
                label: suggestion,
            })
            .collect();
        if items.is_empty() {
            items.push(SpellMenuItem {
                action_id: String::new(),
                label: "No suggestions".into(),
            });
        }
        items.push(SpellMenuItem {
            action_id: format!("{ADD}{word}"),
            label: format!("Add \u{201c}{word}\u{201d} to the dictionary"),
        });
        items.push(SpellMenuItem {
            action_id: format!("{IGNORE}{word}"),
            label: format!("Ignore \u{201c}{word}\u{201d}"),
        });
        items
    }

    /// Carries out a chosen menu item for the misspelling at `range`. Returns
    /// `None` when `action_id` is not one of this session's.
    pub fn resolve(&self, action_id: &str, range: Range<usize>) -> Option<SpellAction> {
        if let Some(suggestion) = action_id.strip_prefix(SUGGEST) {
            return Some(SpellAction::Replace {
                range,
                with: suggestion.to_owned(),
            });
        }
        if let Some(word) = action_id.strip_prefix(ADD) {
            self.checker.add(word);
        } else {
            self.checker.ignore(action_id.strip_prefix(IGNORE)?);
        }
        self.paragraphs.borrow_mut().clear();
        Some(SpellAction::Recheck)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny English dictionary in Hunspell's format.
    fn english() -> DictionaryChecker {
        let aff = "SET UTF-8\nTRY esianrtolcdugmphbyfvkwz\nSFX S Y 1\nSFX S 0 s .\n";
        let dic = "9\nthe\ncat/S\nsat\nkeeper/S\nreceived\nnews\nlighthouse\ntime\nmat\n";
        DictionaryChecker::new("en-US", aff, dic).unwrap()
    }

    fn words<'a>(text: &'a str, ranges: &[Range<usize>]) -> Vec<&'a str> {
        ranges.iter().map(|range| &text[range.clone()]).collect()
    }

    #[test]
    fn a_dictionary_finds_misspellings_and_suggests() {
        let checker = english();
        let text = "the keepers recieved teh news";
        assert_eq!(words(text, &checker.check(text)), ["recieved", "teh"]);
        assert!(
            checker.suggest("teh").contains(&"the".to_owned()),
            "{:?}",
            checker.suggest("teh")
        );
        checker.ignore("teh");
        assert_eq!(words(text, &checker.check(text)), ["recieved"]);
        checker.add("recieved");
        assert!(checker.check(text).is_empty());
    }

    #[test]
    fn a_dictionary_is_found_whatever_the_case_of_the_tag() {
        let directory =
            std::env::temp_dir().join(format!("jethaforge-spell-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("en_US.aff"), "SET UTF-8\n").unwrap();
        std::fs::write(directory.join("en_US.dic"), "1\ncat\n").unwrap();
        for tag in ["en-US", "en-us", "EN_us"] {
            let checker =
                DictionaryChecker::from_directories(tag, std::slice::from_ref(&directory))
                    .unwrap_or_else(|| panic!("{tag} finds en_US"));
            assert!(checker.check("cat").is_empty());
        }
        assert!(
            DictionaryChecker::from_directories("fr-FR", std::slice::from_ref(&directory))
                .is_none()
        );
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_hyphenated_word_the_dictionary_has_is_accepted_whole() {
        let aff = "SET UTF-8\nTRY esianrtolcdugmphbyfvkwz\n";
        let checker = DictionaryChecker::new("en-GB", aff, "3\nalley-oop\nthe\ncat\n").unwrap();
        let text = "the alley-oop cat-oop the-cat oop";
        assert_eq!(
            words(text, &checker.check(text)),
            ["oop", "oop"],
            "only where it is not the whole word"
        );
        checker.ignore("cat-oop");
        assert_eq!(words(text, &checker.check(text)), ["oop"]);
        // Joined to a number or to Japanese, a word is still checked.
        let text = "teh-2 teh-猫 cat-2";
        assert_eq!(words(text, &checker.check(text)), ["teh", "teh"]);
    }

    #[test]
    fn a_dictionary_in_a_legacy_encoding_is_read() {
        // "żółw" (turtle) in ISO-8859-2, as LibreOffice ships Polish.
        let aff = b"SET ISO8859-2\nTRY aeiou\n";
        let dic = b"2\n\xbf\xf3\xb3w\nkot\n";
        let checker = DictionaryChecker::from_bytes("pl-PL", aff, dic).unwrap();
        let text = "kot żółw zolw";
        assert_eq!(words(text, &checker.check(text)), ["zolw"]);
        // No SET line means ISO-8859-1; UTF-8 still reads.
        let latin = DictionaryChecker::from_bytes("fr", b"TRY aeiou\n", b"1\n\xe9t\xe9\n").unwrap();
        assert!(latin.check("été").is_empty());
        let utf8 =
            DictionaryChecker::from_bytes("fr", "SET UTF-8\n".as_bytes(), "1\nété\n".as_bytes())
                .unwrap();
        assert!(utf8.check("été").is_empty());
        assert!(DictionaryChecker::from_bytes("xx", b"SET KLINGON-1\n", b"0\n").is_err());
    }

    #[test]
    fn text_in_scripts_without_word_spaces_is_never_flagged() {
        let checker = english();
        let text = "the cat 猫は灯台へ行った。 sat 한국어 ภาษาไทย time 2026年 the3rd";
        assert!(
            checker.check(text).is_empty(),
            "{:?}",
            words(text, &checker.check(text))
        );
        assert!(
            checkable("naïve")
                && !checkable("灯台")
                && !checkable("ｆｕｌｌ")
                && !checkable("2026")
                && !checkable("x86")
        );
    }

    #[test]
    fn a_session_checks_only_what_changed_and_offers_a_menu() {
        let session = SpellSession::new(Box::new(english()));
        let text = "the cat sat\nteh keeper\n猫は sat";
        let marks = session.marks(text);
        assert_eq!(marks.len(), 1);
        assert_eq!(
            (
                marks[0].range.clone(),
                marks[0].target.as_str(),
                marks[0].label().as_str()
            ),
            (12..15, "teh", "Spelling: teh")
        );
        assert_eq!(session.paragraphs_checked(), 3);
        // An edit to the first line: one paragraph is checked again, and the mark moves with its line.
        let edited = "the cats sat\nteh keeper\n猫は sat";
        let marks = session.marks(edited);
        assert_eq!(session.paragraphs_checked(), 1);
        assert_eq!(marks[0].range, 13..16);

        let menu = session.menu("teh");
        assert_eq!(menu.first().map(|item| item.label.as_str()), Some("the"));
        assert!(
            menu.iter().any(|item| item.label.starts_with("Add"))
                && menu.iter().any(|item| item.label.starts_with("Ignore"))
        );
        assert_eq!(
            session.resolve(&menu[0].action_id, 13..16),
            Some(SpellAction::Replace {
                range: 13..16,
                with: "the".into()
            })
        );
        assert_eq!(session.resolve("editor.copy", 0..1), None);
        assert_eq!(session.misspelling_at(edited, 13), Some(13..16));
        assert_eq!(session.misspelling_at(edited, 16), Some(13..16));
        assert_eq!(session.misspelling_at(edited, 5), None);
        assert_eq!(
            session.paragraphs_checked(),
            1,
            "asking where a misspelling is checks nothing again"
        );
        // Ignoring the word clears its marks at the next check.
        let ignore = menu
            .iter()
            .find(|item| item.label.starts_with("Ignore"))
            .unwrap();
        assert_eq!(
            session.resolve(&ignore.action_id, 13..16),
            Some(SpellAction::Recheck)
        );
        assert!(session.marks(edited).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn the_windows_checker_flags_english_and_leaves_japanese_alone() {
        // The machine's own checker. Skipped (with a note) where English is not installed.
        let Some(checker) = system_checker("en-US") else {
            eprintln!("no en-US spell checker on this machine; not tested");
            return;
        };
        assert_eq!(checker.language(), "en-US");
        let text = "The keeper recieved teh news. 灯台守は毎晩、同じ時刻に階段を上った。 Mara called it 灯台 again.";
        let found = checker.check(text);
        assert_eq!(words(text, &found), ["recieved", "teh"]);
        assert!(
            checker.suggest("recieved").contains(&"received".to_owned()),
            "{:?}",
            checker.suggest("recieved")
        );
        checker.ignore("teh");
        assert_eq!(words(text, &checker.check(text)), ["recieved"]);
    }
}
