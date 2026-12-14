//! UI khas fitur cookies: baris cookie sebagai kartu filled style aktif.

use ::ui::components::{self, CardVariant};
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{font, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, SharedString};

pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::Cookie, label)
}

/// Satu baris cookie: ikon cookie, domain/path + nama=nilai,
/// badge flag Secure/HttpOnly.
pub fn cookie_row(theme: &Theme, label: String, flags: &str) -> gpui::Div {
    let mut row = components::card(theme, CardVariant::Filled)
        .p_2()
        .flex()
        .items_center()
        .gap_2()
        .child(icon(Icon::Cookie, icon_size::MEDIUM, theme.primary))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(font::MONO)
                .text_size(theme.text(typography::BODY_SMALL))
                .text_color(theme.on_surface)
                .child(SharedString::from(label)),
        );
    if !flags.trim().is_empty() {
        row = row.child(
            div()
                .flex_shrink_0()
                .child(components::badge(theme, flags.trim().to_string())),
        );
    }
    row
}
