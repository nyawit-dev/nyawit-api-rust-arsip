//! UI khas shell app: status bar, tab bar request, panel settings.

use ::ui::components;
use ::ui::theme::{font, radius};
use ::ui::Theme;
use gpui::{div, prelude::*, Div, SharedString, Stateful};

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

/// Satu tab request; titik menandai perubahan belum disimpan.
pub fn request_tab(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    title: String,
    active: bool,
    dirty: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .rounded(radius::SM)
        .bg(if active { theme.surface } else { theme.mantle })
        .border_1()
        .border_color(if active {
            theme.accent_dim
        } else {
            theme.border
        })
        .text_color(if active { theme.text } else { theme.text_muted })
        .font_family(font::SANS)
        .text_sm()
        .cursor_pointer()
        .hover(|s| s.bg(theme.surface))
        .child(SharedString::from(title))
        .child(
            div()
                .text_color(theme.warning)
                .child(if dirty { "●" } else { "" }),
        )
}

/// Baris toggle settings: label + nilai ON/OFF berwarna.
pub fn toggle_row(theme: &Theme, id: &'static str, label: &str, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .justify_between()
        .items_center()
        .px_3()
        .py_2()
        .rounded(radius::SM)
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .cursor_pointer()
        .child(
            div()
                .text_sm()
                .font_family(font::SANS)
                .text_color(theme.text)
                .child(SharedString::from(label.to_string())),
        )
        .child(
            div()
                .text_sm()
                .font_family(font::MONO)
                .text_color(if on { theme.success } else { theme.danger })
                .child(if on { "ON" } else { "OFF" }),
        )
}

/// Panel settings sederhana (timeout, redirect, TLS).
pub fn settings_panel(theme: &Theme, timeout_secs: u64) -> Div {
    components::panel(theme).flex().flex_col().gap_2().child(
        div()
            .text_sm()
            .font_family(font::SANS)
            .text_color(theme.text)
            .child(SharedString::from(format!(
                "Settings — timeout {timeout_secs} detik (klik -/+ untuk ubah)"
            ))),
    )
}
