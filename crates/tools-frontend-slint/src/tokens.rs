// @generated from packages/ui/src/tokens.ts by crates/tools-frontend-slint/tests/tokens.rs. Do not edit; run `UPDATE_TOKENS=1 cargo test --test tokens`.

use crate::theme::{Palette, Rgba8};

/// The `light` palette.
pub const LIGHT: Palette = Palette {
    canvas: Rgba8::new(244, 245, 247, 255),
    surface: Rgba8::new(255, 255, 255, 255),
    surface_raised: Rgba8::new(250, 251, 252, 255),
    surface_hover: Rgba8::new(235, 236, 240, 255),
    text: Rgba8::new(23, 43, 77, 255),
    text_muted: Rgba8::new(107, 119, 140, 255),
    border: Rgba8::new(223, 225, 230, 255),
    border_strong: Rgba8::new(165, 173, 186, 255),
    accent: Rgba8::new(0, 82, 204, 255),
    on_accent: Rgba8::new(255, 255, 255, 255),
    accent_subtle: Rgba8::new(222, 235, 255, 255),
    danger: Rgba8::new(191, 38, 0, 255),
    success: Rgba8::new(0, 102, 68, 255),
    warning: Rgba8::new(151, 79, 12, 255),
    shadow: Rgba8::new(9, 30, 66, 41),
    surface_sunken: Rgba8::new(235, 236, 240, 255),
    border_subtle: Rgba8::new(235, 236, 240, 255),
    danger_subtle: Rgba8::new(255, 235, 230, 255),
    warning_subtle: Rgba8::new(255, 250, 230, 255),
    success_subtle: Rgba8::new(227, 252, 239, 255),
    info_subtle: Rgba8::new(230, 252, 255, 255),
    purple: Rgba8::new(101, 84, 192, 255),
    purple_subtle: Rgba8::new(234, 230, 255, 255),
    thread_1: Rgba8::new(0, 82, 204, 255),
    thread_2: Rgba8::new(201, 55, 44, 255),
    thread_3: Rgba8::new(165, 72, 0, 255),
    thread_4: Rgba8::new(31, 132, 90, 255),
    thread_5: Rgba8::new(110, 93, 198, 255),
    thread_6: Rgba8::new(174, 71, 135, 255),
    thread_7: Rgba8::new(29, 127, 140, 255),
    thread_8: Rgba8::new(182, 92, 2, 255),
};

/// The `dark` palette.
pub const DARK: Palette = Palette {
    canvas: Rgba8::new(13, 17, 23, 255),
    surface: Rgba8::new(22, 27, 34, 255),
    surface_raised: Rgba8::new(31, 41, 55, 255),
    surface_hover: Rgba8::new(48, 54, 61, 255),
    text: Rgba8::new(230, 237, 243, 255),
    text_muted: Rgba8::new(139, 148, 158, 255),
    border: Rgba8::new(48, 54, 61, 255),
    border_strong: Rgba8::new(110, 118, 129, 255),
    accent: Rgba8::new(88, 166, 255, 255),
    on_accent: Rgba8::new(13, 17, 23, 255),
    accent_subtle: Rgba8::new(56, 139, 253, 46),
    danger: Rgba8::new(248, 81, 73, 255),
    success: Rgba8::new(63, 185, 80, 255),
    warning: Rgba8::new(210, 153, 34, 255),
    shadow: Rgba8::new(0, 0, 0, 87),
    surface_sunken: Rgba8::new(9, 12, 16, 255),
    border_subtle: Rgba8::new(33, 38, 45, 255),
    danger_subtle: Rgba8::new(248, 81, 73, 38),
    warning_subtle: Rgba8::new(210, 153, 34, 41),
    success_subtle: Rgba8::new(63, 185, 80, 38),
    info_subtle: Rgba8::new(57, 197, 207, 41),
    purple: Rgba8::new(176, 140, 255, 255),
    purple_subtle: Rgba8::new(176, 140, 255, 41),
    thread_1: Rgba8::new(76, 154, 255, 255),
    thread_2: Rgba8::new(255, 143, 115, 255),
    thread_3: Rgba8::new(245, 205, 71, 255),
    thread_4: Rgba8::new(87, 217, 163, 255),
    thread_5: Rgba8::new(176, 140, 255, 255),
    thread_6: Rgba8::new(247, 151, 210, 255),
    thread_7: Rgba8::new(57, 197, 207, 255),
    thread_8: Rgba8::new(224, 130, 61, 255),
};

/// CSS stack: Inter, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif
pub const FONT_SANS: &str = "Inter";
/// CSS stack: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace
pub const FONT_MONO: &str = "monospace";
pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_5: f32 = 20.0;
pub const SPACE_6: f32 = 24.0;
pub const RADIUS: f32 = 4.0;
pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS_MD: f32 = 6.0;
pub const RADIUS_LG: f32 = 8.0;
pub const HEADER_HEIGHT: f32 = 38.0;
