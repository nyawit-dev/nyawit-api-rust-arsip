//! UI khas fitur response: judul seksi + panel viewer mono.

use ::ui::components;
use ::ui::theme::font;
use ::ui::Theme;
use gpui::{div, prelude::*, Div, SharedString};

pub fn section_title(theme: &Theme, label: &str) -> Div {
    div()
        .text_sm()
        .text_color(theme.text_muted)
        .font_family(font::SANS)
        .child(SharedString::from(label.to_uppercase()))
}

/// Viewer response: panel mono yang mengisi ruang tersisa.
pub fn response_viewer(theme: &Theme, text: SharedString) -> Div {
    components::panel(theme)
        .flex_1()
        .font_family(font::MONO)
        .text_sm()
        .child(text)
}
