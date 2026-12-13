//! UI khas shell app: status bar bawah.

use ::ui::theme::font;
use ::ui::Theme;
use gpui::{div, prelude::*, Div, SharedString};

pub fn status_bar(
    theme: &Theme,
    left: impl Into<SharedString>,
    right: impl Into<SharedString>,
) -> Div {
    div()
        .flex()
        .justify_between()
        .items_center()
        .px_3()
        .py_1()
        .bg(theme.mantle)
        .border_t_1()
        .border_color(theme.border)
        .text_sm()
        .text_color(theme.text_muted)
        .font_family(font::MONO)
        .child(left.into())
        .child(right.into())
}
