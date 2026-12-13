//! UI khas fitur editor: tab Headers/Body + opsi dropdown method.

use ::ui::theme::{font, radius};
use ::ui::Theme;
use gpui::{div, prelude::*, Div, SharedString, Stateful};

/// Tab editor (Headers/Body).
pub fn editor_tab(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    label: &str,
    selected: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_3()
        .py_2()
        .rounded(radius::SM)
        .bg(if selected { theme.surface } else { theme.bg })
        .border_1()
        .border_color(if selected { theme.accent_dim } else { theme.bg })
        .text_color(if selected {
            theme.text
        } else {
            theme.text_muted
        })
        .font_family(font::SANS)
        .text_sm()
        .cursor_pointer()
        .child(SharedString::from(label.to_string()))
}

/// Satu opsi di dropdown method, berwarna token method.
pub fn method_option(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    method: &str,
    selected: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .px_2()
        .py_1()
        .rounded(radius::SM)
        .bg(if selected {
            theme.surface
        } else {
            theme.mantle
        })
        .border_1()
        .border_color(theme.method_color(method))
        .text_color(theme.method_color(method))
        .font_family(font::MONO)
        .text_sm()
        .cursor_pointer()
        .hover(|s| s.bg(theme.surface))
        .child(SharedString::from(method.to_string()))
}

/// Indikator validasi JSON body.
pub fn json_indicator(theme: &Theme, status: &Result<(), String>) -> Div {
    let (text, color) = match status {
        Ok(()) => ("JSON valid".to_string(), theme.success),
        Err(message) => (format!("JSON tidak valid: {message}"), theme.danger),
    };
    div()
        .text_sm()
        .text_color(color)
        .font_family(font::MONO)
        .child(SharedString::from(text))
}
