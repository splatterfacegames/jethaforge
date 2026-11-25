//! Helpers the Slint library calls through the `ShellRuntime` global.

/// Case-insensitive substring test, the `label.toLocaleLowerCase().includes(query.toLocaleLowerCase())`
/// filter the React palette, settings and select use.
pub fn contains_text(haystack: &str, needle: &str) -> bool {
    needle.is_empty() || haystack.to_lowercase().contains(&needle.to_lowercase())
}

/// Keyboard stepping through a list, wrapping.
///
/// `candidates` are the keys that can take the highlight, in order. With an
/// empty or unknown `current`, a positive or zero `direction` gives the first
/// candidate and a negative one the last. Returns an empty string when there
/// are no candidates.
pub fn step_key<'a>(
    candidates: impl IntoIterator<Item = &'a str>,
    current: &str,
    direction: i32,
) -> String {
    let keys: Vec<&str> = candidates.into_iter().collect();
    if keys.is_empty() {
        return String::new();
    }
    let len = keys.len() as i64;
    let next = match keys.iter().position(|key| *key == current) {
        Some(index) if direction != 0 && !current.is_empty() => {
            (index as i64 + i64::from(direction.signum())).rem_euclid(len) as usize
        }
        Some(index) if direction == 0 => index,
        _ if direction < 0 => keys.len() - 1,
        _ => 0,
    };
    keys[next].to_owned()
}

/// The family Chromium shows for the token stack `ui-monospace, SFMono-Regular,
/// Menlo, Monaco, Consolas, monospace` on this platform. Slint does not
/// resolve CSS generic families, so the shell sets `Theme.font-mono` to this.
pub fn monospace_family() -> &'static str {
    static FAMILY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    FAMILY.get_or_init(|| {
        if cfg!(target_os = "macos") {
            return "Menlo".to_owned();
        }
        if cfg!(windows) {
            return "Consolas".to_owned();
        }
        // Linux and other fontconfig platforms: what `monospace` matches.
        std::process::Command::new("fc-match")
            .args(["-f", "%{family[0]}", "monospace"])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .map(|family| family.trim().to_owned())
            .filter(|family| !family.is_empty())
            .unwrap_or_else(|| "DejaVu Sans Mono".to_owned())
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn contains_text_is_case_insensitive() {
        assert!(super::contains_text("Open Project", "proj"));
        assert!(super::contains_text("anything", ""));
        assert!(!super::contains_text("Save", "load"));
    }

    #[test]
    fn step_key_wraps_and_starts_at_either_end() {
        use super::step_key;
        let keys = ["a", "b", "c"];
        assert_eq!(step_key(keys, "", 1), "a");
        assert_eq!(step_key(keys, "", 0), "a");
        assert_eq!(step_key(keys, "", -1), "c");
        assert_eq!(step_key(keys, "c", 1), "a");
        assert_eq!(step_key(keys, "a", -1), "c");
        assert_eq!(step_key(keys, "b", 0), "b");
        assert_eq!(step_key(keys, "gone", 1), "a");
        assert_eq!(step_key([], "a", 1), "");
    }
}
