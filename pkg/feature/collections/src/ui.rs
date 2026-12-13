//! UI khas fitur collections: item drawer + chip method + judul.
//! Dibangun dari primitif M3 pkg/ui (drawer item, chip, ikon).

use ::ui::components;
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{font, mix, radius, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, SharedString, Stateful};

/// Chip method HTTP: container berwarna method, label mono.
pub fn method_badge(theme: &Theme, method: &str) -> gpui::Div {
    let color = theme.method_color(method);
    div()
        .flex()
        .items_center()
        .h(gpui::px(24.))
        .px_2()
        .rounded(radius::SM)
        .bg(mix(theme.surface_container_low, color, 0.18))
        .text_color(color)
        .font_family(font::MONO)
        .text_size(typography::LABEL_MEDIUM.size)
        .font_weight(typography::LABEL_MEDIUM.weight)
        .child(SharedString::from(method.to_string()))
}

/// Item pohon collection/request sebagai navigation drawer item
/// M3: folder untuk collection, send untuk request + chip method.
pub fn tree_item(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    method: Option<&str>,
    label: impl Into<SharedString>,
    selected: bool,
) -> Stateful<gpui::Div> {
    let (bg, fg) = if selected {
        (theme.secondary_container, theme.on_secondary_container)
    } else {
        (theme.surface_container_low, theme.on_surface)
    };
    let hover = mix(bg, fg, ::ui::theme::state_layer::HOVER);
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .min_h(gpui::px(40.))
        .px_3()
        .py_1()
        .rounded(radius::FULL)
        .bg(bg)
        .text_color(fg)
        .font_family(font::SANS)
        .text_size(typography::LABEL_LARGE.size)
        .cursor_pointer()
        .hover(move |s| s.bg(hover));
    row = row.child(icon(
        if method.is_some() {
            Icon::Send
        } else {
            Icon::Folder
        },
        icon_size::MEDIUM,
        if selected { fg } else { theme.primary },
    ));
    if let Some(method) = method {
        row = row.child(method_badge(theme, method));
    }
    row.child(div().flex_1().child(label.into())).child(icon(
        Icon::ChevronRight,
        icon_size::SMALL,
        theme.on_surface_variant,
    ))
}

/// Judul seksi sidebar berikon folder.
pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::Folder, label)
}
