//! Helpers the Slint library calls through the `ShellRuntime` global.

/// Case-insensitive substring test, the `label.toLocaleLowerCase().includes(query.toLocaleLowerCase())`
/// filter the React palette, settings and select use.
pub fn contains_text(haystack: &str, needle: &str) -> bool {
    needle.is_empty() || haystack.to_lowercase().contains(&needle.to_lowercase())
}

#[cfg(test)]
mod tests {
    #[test]
    fn contains_text_is_case_insensitive() {
        assert!(super::contains_text("Open Project", "proj"));
        assert!(super::contains_text("anything", ""));
        assert!(!super::contains_text("Save", "load"));
    }
}
