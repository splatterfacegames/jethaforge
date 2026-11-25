//! `packages/ui/src/tokens.ts` is the single source of truth for the shared
//! semantic tokens. This test regenerates the Slint and Rust token tables from
//! it and fails when the committed copies differ.
//!
//! Regenerate after changing tokens.ts:
//! `UPDATE_TOKENS=1 cargo test -p tools-frontend-slint --test tokens`

use std::{fs, path::PathBuf};

const HEADER: &str = "@generated from packages/ui/src/tokens.ts by crates/tools-frontend-slint/tests/tokens.rs. Do not edit; run `UPDATE_TOKENS=1 cargo test --test tokens`.";

struct Token {
    name: String,
    value: String,
}

struct Tokens {
    light: Vec<Token>,
    dark: Vec<Token>,
    shared: Vec<Token>,
}

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn parse(source: &str) -> Tokens {
    let mut section: Option<&str> = None;
    let (mut light, mut dark, mut shared) = (Vec::new(), Vec::new(), Vec::new());
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(name) = ["light", "dark", "shared"]
            .into_iter()
            .find(|name| trimmed == format!("{name}: {{"))
        {
            section = Some(name);
            continue;
        }
        if trimmed.starts_with('}') {
            section = None;
            continue;
        }
        let Some(current) = section else { continue };
        let Some(rest) = trimmed.strip_prefix('"') else {
            continue;
        };
        let (name, rest) = rest.split_once("\":").expect("token entry");
        let value = rest.trim().trim_end_matches(',').trim();
        let value = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .expect("quoted token value");
        let token = Token {
            name: name.to_owned(),
            value: value.to_owned(),
        };
        match current {
            "light" => light.push(token),
            "dark" => dark.push(token),
            _ => shared.push(token),
        }
    }
    assert!(
        !light.is_empty() && !dark.is_empty() && !shared.is_empty(),
        "tokens.ts layout changed; update the parser"
    );
    let names = |list: &[Token]| list.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
    assert_eq!(
        names(&light),
        names(&dark),
        "light and dark palettes must define the same tokens in the same order"
    );
    Tokens {
        light,
        dark,
        shared,
    }
}

/// CSS color (#rrggbb or rgba(r, g, b, a)) to RGBA8, rounding alpha like Chromium.
fn rgba(value: &str) -> [u8; 4] {
    if let Some(hex) = value.strip_prefix('#') {
        assert_eq!(hex.len(), 6, "unsupported color {value}");
        let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
        return [channel(0), channel(2), channel(4), 255];
    }
    let inner = value
        .strip_prefix("rgba(")
        .and_then(|v| v.strip_suffix(')'))
        .unwrap_or_else(|| panic!("unsupported color {value}"));
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    assert_eq!(parts.len(), 4, "unsupported color {value}");
    let alpha: f64 = parts[3].parse().unwrap();
    [
        parts[0].parse().unwrap(),
        parts[1].parse().unwrap(),
        parts[2].parse().unwrap(),
        (alpha * 255.0).round() as u8,
    ]
}

fn field(name: &str) -> &str {
    name.strip_prefix("color-")
        .unwrap_or_else(|| panic!("palette token {name} must start with color-"))
}

fn px(value: &str) -> f32 {
    value
        .strip_suffix("px")
        .unwrap_or_else(|| panic!("expected px length, got {value}"))
        .parse()
        .unwrap()
}

fn first_family(stack: &str) -> &str {
    stack
        .split(',')
        .next()
        .unwrap()
        .trim()
        .trim_matches('\'')
        .trim_matches('"')
}

fn slint(tokens: &Tokens) -> String {
    let mut out =
        format!("// {HEADER}\n\n/// Semantic colours of one theme.\nexport struct Palette {{\n");
    for token in &tokens.light {
        out += &format!("    {}: color,\n", field(&token.name));
    }
    out += "}\n\nexport global Tokens {\n";
    for (theme, list) in [("light", &tokens.light), ("dark", &tokens.dark)] {
        out += &format!("    out property <Palette> {theme}: {{\n");
        for token in list.iter() {
            let [r, g, b, a] = rgba(&token.value);
            out += &format!(
                "        {}: #{r:02x}{g:02x}{b:02x}{a:02x}, // {}\n",
                field(&token.name),
                token.value
            );
        }
        out += "    };\n";
    }
    for token in &tokens.shared {
        if token.name.starts_with("font-") {
            // Slint takes one family; the CSS stack's first entry is the bundled font.
            out += &format!(
                "    /// CSS stack: {}\n    out property <string> {}: \"{}\";\n",
                token.value,
                token.name,
                slint_family(&token.name, &token.value)
            );
        } else {
            out += &format!(
                "    out property <length> {}: {}px;\n",
                token.name,
                px(&token.value)
            );
        }
    }
    out + "}\n"
}

/// `font-sans` resolves to bundled Inter. `font-mono` names only platform
/// faces (ui-monospace, SFMono, Menlo, Consolas), so Slint asks fontconfig for
/// the generic monospace face, which is what Chromium falls back to as well.
fn slint_family<'a>(name: &str, stack: &'a str) -> &'a str {
    if name == "font-mono" {
        "monospace"
    } else {
        first_family(stack)
    }
}

fn rust(tokens: &Tokens) -> String {
    let mut out = format!("// {HEADER}\n\nuse crate::theme::{{Palette, Rgba8}};\n\n");
    for (constant, list) in [("LIGHT", &tokens.light), ("DARK", &tokens.dark)] {
        out += &format!(
            "/// The `{}` palette.\npub const {constant}: Palette = Palette {{\n",
            constant.to_lowercase()
        );
        for token in list.iter() {
            let [r, g, b, a] = rgba(&token.value);
            out += &format!(
                "    {}: Rgba8::new({r}, {g}, {b}, {a}),\n",
                field(&token.name).replace('-', "_")
            );
        }
        out += "};\n\n";
    }
    for token in &tokens.shared {
        let constant = token.name.to_uppercase().replace('-', "_");
        if token.name.starts_with("font-") {
            out += &format!(
                "/// CSS stack: {}\npub const {constant}: &str = \"{}\";\n",
                token.value,
                slint_family(&token.name, &token.value)
            );
        } else {
            out += &format!("pub const {constant}: f32 = {:?};\n", px(&token.value));
        }
    }
    out
}

#[test]
fn generated_tokens_match_tokens_ts() {
    let source = fs::read_to_string(crate_dir().join("../../packages/ui/src/tokens.ts"))
        .expect("read packages/ui/src/tokens.ts");
    let tokens = parse(&source);
    let outputs = [
        (crate_dir().join("ui/theme/tokens.slint"), slint(&tokens)),
        (crate_dir().join("src/tokens.rs"), rust(&tokens)),
    ];
    let update = std::env::var_os("UPDATE_TOKENS").is_some();
    let mut stale = Vec::new();
    for (path, expected) in outputs {
        let current = fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        if current != expected {
            if update {
                fs::write(&path, expected).unwrap();
            } else {
                stale.push(path.display().to_string());
            }
        }
    }
    assert!(
        stale.is_empty(),
        "token tables are stale: {stale:?}; run UPDATE_TOKENS=1 cargo test --test tokens"
    );
}
