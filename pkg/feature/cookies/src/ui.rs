//! UI khas fitur cookies: baris cookie + judul seksi.

use ::ui::theme::{font, radius};
use ::ui::Theme;
use gpui::{div, prelude::*, Div, SharedString};

pub fn section_title(theme: &Theme, label: &str) -> Div {
    div()
        .text_sm()
        .text_color(theme.text_muted)
        .font_family(font::SANS)
        .child(SharedString::from(label.to_uppercase()))
}

/// Satu baris cookie: domain/path, nama=nilai, flag Secure/HttpOnly.
pub fn cookie_row(theme: &Theme, label: String, flags: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded(radius::SM)
        .bg(theme.mantle)
        .child(
            div()
                .flex_1()
                .text_sm()
                .font_family(font::MONO)
                .text_color(theme.text)
                .child(SharedString::from(label)),
        )
        .child(
            div()
                .text_sm()
                .font_family(font::MONO)
                .text_color(theme.text_muted)
                .child(SharedString::from(flags.to_string())),
        )
}
