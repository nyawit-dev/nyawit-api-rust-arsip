//! UI khas fitur history: baris riwayat + judul seksi.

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

/// Baris riwayat: badge method, URL ringkas, status berwarna.
pub fn history_row(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    method: &str,
    label: String,
    status: u16,
) -> Stateful<Div> {
    let status_color = if (200..300).contains(&status) {
        theme.success
    } else if status >= 400 {
        theme.danger
    } else {
        theme.warning
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded(radius::SM)
        .bg(theme.mantle)
        .cursor_pointer()
        .hover(|s| s.bg(theme.surface))
        .child(
            div()
                .text_sm()
                .font_family(font::MONO)
                .text_color(theme.method_color(method))
                .child(SharedString::from(method.to_string())),
        )
        .child(
            div()
                .flex_1()
                .text_sm()
                .font_family(font::SANS)
                .text_color(theme.text)
                .child(SharedString::from(label)),
        )
        .child(
            div()
                .text_sm()
                .font_family(font::MONO)
                .text_color(status_color)
                .child(SharedString::from(status.to_string())),
        )
}
