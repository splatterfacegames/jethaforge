//! Theme names and the semantic palette shared with `packages/ui/src/tokens.ts`.

use crate::tokens;

/// The two shipped themes, matching `ThemeName` in `packages/ui`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemeName {
    #[default]
    Light,
    Dark,
}

impl ThemeName {
    pub const ALL: [ThemeName; 2] = [ThemeName::Light, ThemeName::Dark];

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeName::Light => "light",
            ThemeName::Dark => "dark",
        }
    }

    /// The opposite theme, for a toggle command.
    pub fn toggled(self) -> Self {
        match self {
            ThemeName::Light => ThemeName::Dark,
            ThemeName::Dark => ThemeName::Light,
        }
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            ThemeName::Light => &tokens::LIGHT,
            ThemeName::Dark => &tokens::DARK,
        }
    }
}

impl std::str::FromStr for ThemeName {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "light" => Ok(ThemeName::Light),
            "dark" => Ok(ThemeName::Dark),
            other => Err(format!("unknown theme {other:?}")),
        }
    }
}

/// An 8-bit sRGB colour with straight alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba8 {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn to_slint(self) -> slint::Color {
        slint::Color::from_argb_u8(self.a, self.r, self.g, self.b)
    }

    /// Linear-light RGBA in 0..=1, for GPU clear colours.
    pub fn to_linear_f64(self) -> [f64; 4] {
        let linear = |c: u8| {
            let c = c as f64 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        [
            linear(self.r),
            linear(self.g),
            linear(self.b),
            self.a as f64 / 255.0,
        ]
    }
}

/// Semantic colours of one theme. Field names drop the `color-` prefix of the CSS tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub canvas: Rgba8,
    pub surface: Rgba8,
    pub surface_raised: Rgba8,
    pub surface_hover: Rgba8,
    pub text: Rgba8,
    pub text_muted: Rgba8,
    pub border: Rgba8,
    pub border_strong: Rgba8,
    pub accent: Rgba8,
    pub on_accent: Rgba8,
    pub accent_subtle: Rgba8,
    pub danger: Rgba8,
    pub success: Rgba8,
    pub warning: Rgba8,
    pub shadow: Rgba8,
    pub surface_sunken: Rgba8,
    pub border_subtle: Rgba8,
    pub danger_subtle: Rgba8,
    pub warning_subtle: Rgba8,
    pub success_subtle: Rgba8,
    pub info_subtle: Rgba8,
    pub purple: Rgba8,
    pub purple_subtle: Rgba8,
    pub thread_1: Rgba8,
    pub thread_2: Rgba8,
    pub thread_3: Rgba8,
    pub thread_4: Rgba8,
    pub thread_5: Rgba8,
    pub thread_6: Rgba8,
    pub thread_7: Rgba8,
    pub thread_8: Rgba8,
}
