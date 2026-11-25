//! Keyboard shortcuts for the action catalogue.
//!
//! An [`Action`](crate::Action) carries its shortcut as display text
//! (`"Ctrl N"`, `"Ctrl Shift P"`, `"F2"`, `"Alt Enter"`), the same text the
//! menus and the palette show. `WorkspaceShell` passes every key press to
//! `ShellCommands.shortcut`, which [`Commands::invoke_shortcut`] answers: the
//! first enabled action whose shortcut matches runs, and the key is consumed.
//!
//! Only chords that can't be text input are dispatched: a chord needs Ctrl,
//! Alt or Meta, or its key must be a function key. A bare letter, Enter, Tab or
//! Escape is never taken from the focused element.

use slint::platform::Key;

use crate::commands::Commands;

/// A parsed shortcut: modifiers and one key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyChord {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
    /// The key as Slint reports it in `KeyEvent.text`, letters in lower case.
    pub key: String,
}

fn key_text(key: Key) -> String {
    slint::SharedString::from(key).to_string()
}

fn named_key(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let key = match lower.as_str() {
        "enter" | "return" => Key::Return,
        "esc" | "escape" => Key::Escape,
        "tab" => Key::Tab,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "up" => Key::UpArrow,
        "down" => Key::DownArrow,
        "left" => Key::LeftArrow,
        "right" => Key::RightArrow,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "insert" => Key::Insert,
        "space" => return Some(" ".to_owned()),
        "f1" => Key::F1,
        "f2" => Key::F2,
        "f3" => Key::F3,
        "f4" => Key::F4,
        "f5" => Key::F5,
        "f6" => Key::F6,
        "f7" => Key::F7,
        "f8" => Key::F8,
        "f9" => Key::F9,
        "f10" => Key::F10,
        "f11" => Key::F11,
        "f12" => Key::F12,
        _ => return None,
    };
    Some(key_text(key))
}

fn is_function_key(key: &str) -> bool {
    [
        Key::F1,
        Key::F2,
        Key::F3,
        Key::F4,
        Key::F5,
        Key::F6,
        Key::F7,
        Key::F8,
        Key::F9,
        Key::F10,
        Key::F11,
        Key::F12,
    ]
    .into_iter()
    .any(|candidate| key_text(candidate) == key)
}

fn normalise_key(text: &str) -> String {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        // A single character: letters compare in lower case (Shift+P arrives as "P").
        (Some(only), None) => only.to_lowercase().collect(),
        _ => text.to_owned(),
    }
}

impl KeyChord {
    /// Parses display text such as `"Ctrl Shift P"`, `"Ctrl+,"`, `"Alt Enter"`
    /// or `"F2"`. Parts are separated by spaces or `+`; `Cmd`, `⌘`, `Super` and
    /// `Win` are Meta. Returns `None` when there is no key or an unknown name.
    pub fn parse(shortcut: &str) -> Option<Self> {
        let mut chord = KeyChord {
            control: false,
            alt: false,
            shift: false,
            meta: false,
            key: String::new(),
        };
        // "Ctrl++" and "Ctrl +" both mean the plus key.
        let trimmed = shortcut.trim();
        let (body, plus_key) = match trimmed.strip_suffix('+') {
            Some(rest) if rest.is_empty() || rest.ends_with(['+', ' ']) => (rest, true),
            _ => (trimmed, false),
        };
        for part in body.split([' ', '+']).filter(|part| !part.is_empty()) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => chord.control = true,
                "alt" | "option" | "⌥" => chord.alt = true,
                "shift" | "⇧" => chord.shift = true,
                "cmd" | "meta" | "super" | "win" | "⌘" => chord.meta = true,
                _ => {
                    if !chord.key.is_empty() {
                        return None;
                    }
                    chord.key = match named_key(part) {
                        Some(key) => key,
                        None if part.chars().count() == 1 => normalise_key(part),
                        None => return None,
                    };
                }
            }
        }
        if plus_key {
            if !chord.key.is_empty() {
                return None;
            }
            chord.key = "+".to_owned();
        }
        (!chord.key.is_empty()).then_some(chord)
    }

    /// The chord of a key event (`KeyEvent.text` and its modifiers).
    pub fn from_event(text: &str, control: bool, alt: bool, shift: bool, meta: bool) -> Self {
        KeyChord {
            control,
            alt,
            shift,
            meta,
            key: normalise_key(text),
        }
    }

    /// Whether the shell may take this chord from the focused element: it
    /// can't be text input.
    pub fn dispatchable(&self) -> bool {
        self.control || self.alt || self.meta || is_function_key(&self.key)
    }

    fn matches(&self, pressed: &KeyChord) -> bool {
        // Shift is part of a symbol's identity on most layouts ("Ctrl ?"), so
        // it only has to match for letters and named keys.
        let shift_matters =
            self.key.chars().count() != 1 || self.key.chars().all(char::is_alphanumeric);
        self.control == pressed.control
            && self.alt == pressed.alt
            && self.meta == pressed.meta
            && self.key == pressed.key
            && (!shift_matters || self.shift == pressed.shift)
    }
}

impl Commands {
    /// The id of the first enabled action whose shortcut is `pressed`.
    pub fn action_for_chord(&self, pressed: &KeyChord) -> Option<&str> {
        if !pressed.dispatchable() {
            return None;
        }
        self.actions
            .iter()
            .filter(|action| {
                action
                    .shortcut
                    .as_deref()
                    .and_then(KeyChord::parse)
                    .is_some_and(|chord| chord.matches(pressed))
            })
            .find(|action| !action.is_disabled())
            .map(|action| action.id.as_str())
    }

    /// Runs the action bound to a key event. Returns true when one ran (the
    /// shell then consumes the key).
    pub fn invoke_shortcut(
        &self,
        text: &str,
        control: bool,
        alt: bool,
        shift: bool,
        meta: bool,
    ) -> bool {
        let pressed = KeyChord::from_event(text, control, alt, shift, meta);
        match self.action_for_chord(&pressed).map(str::to_owned) {
            Some(id) => self.invoke(&id),
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;
    use crate::Action;

    #[test]
    fn parses_display_text() {
        let chord = KeyChord::parse("Ctrl Shift P").unwrap();
        assert!(chord.control && chord.shift && !chord.alt && !chord.meta);
        assert_eq!(chord.key, "p");
        assert_eq!(KeyChord::parse("Ctrl+,").unwrap().key, ",");
        assert_eq!(KeyChord::parse("Ctrl +").unwrap().key, "+");
        assert_eq!(KeyChord::parse("Ctrl++").unwrap().key, "+");
        assert_eq!(KeyChord::parse("F2").unwrap().key, key_text(Key::F2));
        assert_eq!(
            KeyChord::parse("Alt Enter").unwrap().key,
            key_text(Key::Return)
        );
        assert!(
            KeyChord::parse("⌘K").is_none(),
            "glyph shortcuts need a separator"
        );
        assert!(KeyChord::parse("⌘ K").unwrap().meta);
        assert!(KeyChord::parse("Ctrl").is_none());
        assert!(KeyChord::parse("Ctrl Banana").is_none());
        assert!(KeyChord::parse("Ctrl A B").is_none());
    }

    #[test]
    fn only_chords_that_are_not_text_input_dispatch() {
        assert!(!KeyChord::from_event("a", false, false, false, false).dispatchable());
        assert!(!KeyChord::from_event("A", false, false, true, false).dispatchable());
        assert!(
            !KeyChord::from_event(&key_text(Key::Return), false, false, false, false)
                .dispatchable()
        );
        assert!(KeyChord::from_event("a", true, false, false, false).dispatchable());
        assert!(
            KeyChord::from_event(&key_text(Key::F2), false, false, false, false).dispatchable()
        );
    }

    #[test]
    fn runs_the_first_enabled_match() {
        let count = Rc::new(Cell::new(0));
        let bump = |by: u32| {
            let count = count.clone();
            move || count.set(count.get() + by)
        };
        let commands = Commands::new(
            vec![
                Action::new("a", "Disabled")
                    .shortcut("Ctrl N")
                    .disabled(Some("no"))
                    .on_invoke(bump(100)),
                Action::new("b", "New")
                    .shortcut("Ctrl N")
                    .on_invoke(bump(1)),
                Action::new("c", "Palette")
                    .shortcut("Ctrl Shift P")
                    .on_invoke(bump(10)),
                Action::new("d", "Bare").shortcut("N").on_invoke(bump(1000)),
            ],
            Vec::new(),
        );
        assert!(commands.invoke_shortcut("n", true, false, false, false));
        assert_eq!(count.get(), 1);
        // Shift+P arrives upper-cased.
        assert!(commands.invoke_shortcut("P", true, false, true, false));
        assert_eq!(count.get(), 11);
        // Ctrl+P without Shift is a different chord, and a bare N is typing.
        assert!(!commands.invoke_shortcut("p", true, false, false, false));
        assert!(!commands.invoke_shortcut("n", false, false, false, false));
        assert_eq!(count.get(), 11);
    }
}
