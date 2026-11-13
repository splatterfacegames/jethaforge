//! Slint version of the jethaforge application shell.
//!
//! The visual language is ported from `packages/ui`; colours, spacing and fonts
//! are generated from `packages/ui/src/tokens.ts` (see `tests/tokens.rs`).
//!
//! # Using the Slint library
//!
//! The components are a Slint library that the application compiles into its
//! own windows. In the application's `build.rs`:
//!
//! ```ignore
//! let ui = std::path::PathBuf::from(std::env::var_os("DEP_TOOLS_FRONTEND_SLINT_UI").unwrap());
//! let config = slint_build::CompilerConfiguration::new()
//!     .with_library_paths(std::collections::HashMap::from([("jethaforge".to_string(), ui)]));
//! slint_build::compile_with_config("ui/app.slint", config).unwrap();
//! ```
//!
//! The root `.slint` file re-exports the shell globals (`export { Theme } from "@jethaforge";`)
//! and the Rust side implements [`ShellWindow`] for the generated window with
//! [`shell_window!`].

pub mod runtime;
pub mod theme;
pub mod tokens;

pub use slint;
pub use theme::{Palette, Rgba8, ThemeName};

/// Absolute path of the Slint library entry (`ui/index.slint`), the same value
/// build scripts receive as `DEP_TOOLS_FRONTEND_SLINT_UI`.
pub fn slint_library_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("index.slint")
}

/// The name the library is registered under: `import { .. } from "@jethaforge";`.
pub const SLINT_LIBRARY_NAME: &str = "jethaforge";

/// Shell operations on an application window generated from `.slint`.
/// Implement it with [`shell_window!`].
pub trait ShellWindow: slint::ComponentHandle {
    /// Installs the Rust helpers the Slint library calls (`ShellRuntime`).
    /// Call once after creating the window.
    fn install_runtime(&self);
    fn set_theme(&self, theme: ThemeName);
    fn theme(&self) -> ThemeName;
}

/// Implements [`ShellWindow`] for a generated window type. The window's root
/// `.slint` file must re-export the shell globals:
/// `export { Theme, ShellRuntime } from "@jethaforge";`.
#[macro_export]
macro_rules! shell_window {
    ($window:ty) => {
        impl $crate::ShellWindow for $window {
            fn install_runtime(&self) {
                use $crate::slint::Model as _;
                let runtime = $crate::slint::ComponentHandle::global::<ShellRuntime>(self);
                runtime.on_contains_text(|haystack, needle| $crate::runtime::contains_text(&haystack, &needle));
                runtime.on_step_option(|options, query, value, current, direction| {
                    let shown: Vec<SelectOption> = options
                        .iter()
                        .filter(|option| option.enabled && (query.is_empty() || option.value == value || $crate::runtime::contains_text(&option.label, &query)))
                        .collect();
                    $crate::runtime::step_key(shown.iter().map(|option| option.value.as_str()), &current, direction).into()
                });
            }
            fn set_theme(&self, theme: $crate::ThemeName) {
                $crate::slint::ComponentHandle::global::<Theme>(self).set_dark(theme == $crate::ThemeName::Dark);
            }
            fn theme(&self) -> $crate::ThemeName {
                if $crate::slint::ComponentHandle::global::<Theme>(self).get_dark() { $crate::ThemeName::Dark } else { $crate::ThemeName::Light }
            }
        }
    };
}

#[cfg(test)]
mod generated {
    slint::include_modules!();
}

#[cfg(test)]
mod tests;
