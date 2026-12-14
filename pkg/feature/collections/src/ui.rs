//! UI khas fitur collections: item drawer + chip method + judul.
//! Dibangun dari kontrak style pkg/ui (drawer item, chip, ikon);
//! radius/font mengikuti token style aktif.

use ::ui::components;
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{font, mix, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, SharedString, Stateful};

/// Chip method HTTP: container berwarna method, label mono.
pub fn method_badge(theme: &Theme, method: &str) -> gpui::Div {
    let color = theme.method_color(method);
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .h(gpui::px(24.))
        .px_2()
        .rounded(gpui::px(theme.tokens().radius_chip))
        .bg(mix(theme.surface_container_low, color, 0.18))
        .text_color(color)
        .font_family(font::MONO)
        .text_size(theme.text(typography::LABEL_MEDIUM))
        .font_weight(typography::LABEL_MEDIUM.weight)
        .child(SharedString::from(method.to_string()))
}

/// Item pohon collection/request: folder untuk collection,
/// send untuk request + chip method; bentuk mengikuti style.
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
        .rounded(gpui::px(theme.tokens().radius_nav))
        .bg(bg)
        .text_color(fg)
        .font_family(theme.tokens().label_font())
        .text_size(theme.text(typography::LABEL_LARGE))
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
    row.child(div().flex_1().min_w_0().truncate().child(label.into()))
        .child(icon(
            Icon::ChevronRight,
            icon_size::SMALL,
            theme.on_surface_variant,
        ))
}

/// Judul seksi sidebar berikon folder.
pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::Folder, label)
}
