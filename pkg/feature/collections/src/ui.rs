//! UI khas fitur collections: item pohon + badge method + judul seksi.
//! Tinggal di feature ini karena hanya sidebar yang memakainya.

use ::ui::theme::{font, radius};
use ::ui::Theme;
use gpui::{div, prelude::*, Div, SharedString, Stateful};

/// Badge method HTTP berwarna sesuai token.
pub fn method_badge(theme: &Theme, method: &str) -> Div {
    div()
        .px_2()
        .py_1()
        .rounded(radius::SM)
        .bg(theme.surface)
        .border_1()
        .border_color(theme.method_color(method))
        .text_color(theme.method_color(method))
        .font_family(font::MONO)
        .text_sm()
        .child(SharedString::from(method.to_string()))
}

/// Item pohon collection di sidebar.
pub fn tree_item(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    method: Option<&str>,
    label: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded(radius::SM)
        .bg(if selected {
            theme.surface
        } else {
            theme.mantle
        })
        .text_color(theme.text)
        .font_family(font::SANS)
        .text_sm()
        .cursor_pointer()
        .hover(|s| s.bg(theme.surface));
    if let Some(method) = method {
        row = row.child(method_badge(theme, method));
    }
    row.child(label.into())
}

/// Judul seksi sidebar.
pub fn section_title(theme: &Theme, label: &str) -> Div {
    div()
        .text_sm()
        .text_color(theme.text_muted)
        .font_family(font::SANS)
        .child(SharedString::from(label.to_uppercase()))
}
