//! UI khas shell app: status bar, tab request M3, baris switch
//! settings, panel settings sebagai permukaan dialog M3.

use ::ui::components::{self, CardVariant};
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{font, mix, radius, state_layer, typography};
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
        .px_4()
        .py_1()
        .bg(theme.surface_container_low)
        .border_t_1()
        .border_color(theme.outline_variant)
        .font_family(font::MONO)
        .text_size(typography::LABEL_MEDIUM.size)
        .text_color(theme.on_surface_variant)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(icon(Icon::Bolt, icon_size::SMALL, theme.primary))
                .child(left.into()),
        )
        .child(right.into())
}

/// Satu tab request M3: ikon, judul, titik dirty, indikator aktif.
pub fn request_tab(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    title: String,
    active: bool,
    dirty: bool,
) -> Stateful<Div> {
    let (bg, fg) = if active {
        (theme.secondary_container, theme.on_secondary_container)
    } else {
        (theme.surface_container_low, theme.on_surface_variant)
    };
    let hover = mix(bg, fg, state_layer::HOVER);
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .h(gpui::px(40.))
        .px_4()
        .rounded(radius::FULL)
        .bg(bg)
        .text_color(fg)
        .font_family(font::SANS)
        .text_size(typography::LABEL_LARGE.size)
        .font_weight(typography::LABEL_LARGE.weight)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(icon(
            Icon::Code,
            icon_size::MEDIUM,
            if active { fg } else { theme.primary },
        ))
        .child(SharedString::from(title));
    if dirty {
        row = row.child(components::dot_badge(theme.warning));
    }
    row
}

/// Baris settings: label + switch M3 (seluruh baris bisa diklik;
/// switch di dalam hanya penunjuk visual state).
pub fn toggle_row(theme: &Theme, id: &'static str, label: &str, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .justify_between()
        .items_center()
        .px_4()
        .py_2()
        .rounded(radius::MD)
        .bg(theme.surface_container)
        .cursor_pointer()
        .hover({
            let hover = mix(
                theme.surface_container,
                theme.on_surface,
                state_layer::HOVER,
            );
            move |s| s.bg(hover)
        })
        .child(
            div()
                .font_family(font::SANS)
                .text_size(typography::BODY_LARGE.size)
                .text_color(theme.on_surface)
                .child(SharedString::from(label.to_string())),
        )
        .child(components::switch(theme, "toggle-switch-visual", on))
}

/// Panel settings: kartu elevated M3 berikon settings.
pub fn settings_panel(theme: &Theme, timeout_secs: u64) -> Div {
    components::card(theme, CardVariant::Elevated)
        .flex()
        .flex_col()
        .gap_3()
        .child(components::section_title(theme, Icon::Settings, "Settings"))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(icon(Icon::Clock, icon_size::MEDIUM, theme.primary))
                .child(
                    div()
                        .font_family(font::SANS)
                        .text_size(typography::BODY_MEDIUM.size)
                        .text_color(theme.on_surface_variant)
                        .child(SharedString::from(format!(
                            "Timeout {timeout_secs} detik (tombol -/+ untuk ubah)"
                        ))),
                ),
        )
}
