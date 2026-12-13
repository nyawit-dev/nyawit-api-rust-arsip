//! UI khas fitur grpc: judul seksi, baris method, panel hasil.

use ::ui::components;
use ::ui::theme::{font, radius};
use ::ui::Theme;
use gpui::{div, prelude::*, Div, SharedString, Stateful};

pub fn section_title(theme: &Theme, label: &str) -> Div {
    div()
        .text_sm()
        .text_color(theme.text_muted)
        .font_family(font::SANS)
        .child(SharedString::from(label.to_uppercase()))
}

/// Satu method dalam daftar, ter-highlight bila terpilih.
pub fn method_row(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    spec: &str,
    selected: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded(radius::SM)
        .bg(if selected {
            theme.surface
        } else {
            theme.mantle
        })
        .border_1()
        .border_color(if selected {
            theme.accent_dim
        } else {
            theme.border
        })
        .text_sm()
        .font_family(font::MONO)
        .text_color(theme.text)
        .cursor_pointer()
        .hover(|style| style.border_color(theme.divider))
        .child(SharedString::from(spec.to_string()))
}

/// Panel hasil panggilan (mono, mengisi ruang).
pub fn result_panel(theme: &Theme, text: &str) -> Div {
    components::panel(theme)
        .flex_1()
        .font_family(font::MONO)
        .text_sm()
        .text_color(theme.text)
        .child(SharedString::from(text.to_string()))
}
