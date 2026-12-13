//! UI khas fitur environments: baris environment + judul seksi.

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

/// Baris environment; titik cyan menandai yang aktif.
pub fn environment_row(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    name: String,
    active: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded(radius::SM)
        .bg(if active { theme.surface } else { theme.mantle })
        .border_1()
        .border_color(if active {
            theme.accent_dim
        } else {
            theme.mantle
        })
        .cursor_pointer()
        .hover(|s| s.bg(theme.surface))
        .child(
            div()
                .text_sm()
                .font_family(font::MONO)
                .text_color(if active {
                    theme.accent
                } else {
                    theme.text_muted
                })
                .child(if active { "●" } else { "○" }),
        )
        .child(
            div()
                .text_sm()
                .font_family(font::SANS)
                .text_color(theme.text)
                .child(SharedString::from(name)),
        )
}
