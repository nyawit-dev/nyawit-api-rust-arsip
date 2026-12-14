//! UI khas fitur history: baris riwayat berikon clock + chip method.

use ::ui::components;
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{font, mix, state_layer, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, SharedString, Stateful};

pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::History, label)
}

/// Baris riwayat: ikon clock, chip method, URL ringkas, badge status.
pub fn history_row(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    method: &str,
    label: String,
    status: u16,
    selected: bool,
) -> Stateful<gpui::Div> {
    let status_color = if (200..300).contains(&status) {
        theme.success
    } else if status >= 400 {
        theme.error
    } else {
        theme.warning
    };
    let method_color = theme.method_color(method);
    let bg = if selected {
        theme.secondary_container
    } else {
        theme.surface_container_low
    };
    let hover = mix(bg, theme.on_surface, state_layer::HOVER);
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .min_w_0()
        .min_h(gpui::px(40.))
        .px_3()
        .py_1()
        .rounded(gpui::px(theme.tokens().radius_nav))
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(icon(
            Icon::Clock,
            icon_size::MEDIUM,
            theme.on_surface_variant,
        ))
        .child(
            div()
                .flex_shrink_0()
                .px_2()
                .py_1()
                .rounded(gpui::px(theme.tokens().radius_chip))
                .bg(mix(bg, method_color, 0.18))
                .font_family(font::MONO)
                .text_size(theme.text(typography::LABEL_MEDIUM))
                .text_color(method_color)
                .child(SharedString::from(method.to_string())),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(theme.tokens().label_font())
                .text_size(theme.text(typography::BODY_MEDIUM))
                .text_color(theme.on_surface)
                .child(SharedString::from(label)),
        )
        .child(
            div()
                .flex_shrink_0()
                .px_2()
                .py_1()
                .rounded(gpui::px(theme.tokens().radius_nav))
                .bg(mix(bg, status_color, 0.18))
                .font_family(font::MONO)
                .text_size(theme.text(typography::LABEL_MEDIUM))
                .text_color(status_color)
                .child(SharedString::from(status.to_string())),
        )
}
