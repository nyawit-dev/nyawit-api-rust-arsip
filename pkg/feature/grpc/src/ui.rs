//! UI khas fitur grpc: judul, baris method drawer, panel hasil kartu.

use ::ui::components::{self, CardVariant};
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{font, mix, state_layer, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, SharedString, Stateful};

pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::Bolt, label)
}

/// Satu method dalam daftar: ikon code + nama + chevron,
/// terpilih = secondary-container.
pub fn method_row(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    spec: &str,
    selected: bool,
) -> Stateful<gpui::Div> {
    let (bg, fg) = if selected {
        (theme.secondary_container, theme.on_secondary_container)
    } else {
        (theme.surface_container_low, theme.on_surface)
    };
    let hover = mix(bg, fg, state_layer::HOVER);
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
        .font_family(font::MONO)
        .text_size(theme.text(typography::BODY_MEDIUM))
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(icon(
            Icon::Code,
            icon_size::MEDIUM,
            if selected { fg } else { theme.primary },
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::from(spec.to_string())),
        )
        .child(icon(
            Icon::ChevronRight,
            icon_size::SMALL,
            theme.on_surface_variant,
        ))
}

/// Panel hasil panggilan: kartu outlined mono mengisi ruang;
/// hasil panjang scroll di dalam kartu, bukan meluber.
pub fn result_panel(theme: &Theme, text: &str) -> gpui::Div {
    div().flex_1().min_w_0().w_full().child(
        components::card(theme, CardVariant::Outlined)
            .id("grpc-result")
            .w_full()
            .max_h(gpui::px(360.))
            .overflow_scroll()
            .whitespace_nowrap()
            .font_family(font::MONO)
            .text_sm()
            .text_color(theme.on_surface)
            .child(SharedString::from(text.to_string())),
    )
}
