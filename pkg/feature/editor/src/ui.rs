//! UI khas fitur editor: tab style aktif berikon + chip method.

use ::ui::components;
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{font, mix, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, SharedString, Stateful};

fn tab_icon(label: &str) -> Icon {
    match label {
        "Params" => Icon::Layers,
        "Headers" => Icon::Terminal,
        "Auth" => Icon::Key,
        "Body" => Icon::Code,
        _ => Icon::Globe,
    }
}

/// Tab editor style aktif (ikon per tab). Label bebas
/// (field GraphQL) memakai ikon code sebagai chip tab.
pub fn editor_tab(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    label: &str,
    selected: bool,
) -> Stateful<gpui::Div> {
    let known = matches!(
        label,
        "Params" | "Headers" | "Auth" | "Body" | "GraphQL Docs"
    );
    if known {
        components::m3_tab(
            theme,
            id,
            Some(tab_icon(label)),
            label.to_string(),
            selected,
        )
    } else {
        components::filter_chip(theme, id, label.to_string(), selected)
    }
}

/// Satu opsi dropdown method sebagai chip berwarna method,
/// terpilih ditandai ikon check.
pub fn method_option(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    method: &str,
    selected: bool,
) -> Stateful<gpui::Div> {
    let color = theme.method_color(method);
    let bg = mix(
        theme.surface_container_low,
        color,
        if selected { 0.28 } else { 0.12 },
    );
    let hover = mix(bg, color, ::ui::theme::state_layer::HOVER);
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .min_h(gpui::px(36.))
        .px_3()
        .rounded(gpui::px(theme.tokens().radius_chip))
        .bg(bg)
        .border_1()
        .border_color(color)
        .text_color(color)
        .font_family(font::MONO)
        .text_size(theme.text(typography::LABEL_LARGE))
        .cursor_pointer()
        .hover(move |s| s.bg(hover));
    if selected {
        row = row.child(icon(Icon::Check, icon_size::SMALL, color));
    }
    row.child(
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .child(SharedString::from(method.to_string())),
    )
}

/// Permukaan menu dropdown overlay (deferred+anchored oleh
/// pemanggil): panel melayang di atas layout, tidak pernah
/// menggeser konten di bawahnya. Daftar panjang scroll
/// vertikal di dalam menu; lebar dibatasi agar tetap muat
/// di jendela sempit.
pub fn menu_surface(theme: &Theme, id: impl Into<gpui::ElementId>) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .gap_1()
        .p_1()
        .min_w(gpui::px(180.))
        .max_w(gpui::px(340.))
        .max_h(gpui::px(380.))
        .overflow_y_scroll()
        .occlude()
        .rounded(gpui::px(theme.tokens().radius_card))
        .bg(theme.surface_container)
        .border_1()
        .border_color(theme.outline_variant)
        .shadow_lg()
}

/// Satu baris pilihan menu dropdown: check untuk yang aktif,
/// label memotong (truncate) bila menu sempit, hover state
/// layer + kursor pointer.
pub fn menu_item(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    label: &str,
    selected: bool,
) -> Stateful<gpui::Div> {
    let bg = if selected {
        theme.secondary_container
    } else {
        theme.surface_container
    };
    let fg = if selected {
        theme.on_secondary_container
    } else {
        theme.on_surface
    };
    let hover = mix(bg, fg, ::ui::theme::state_layer::HOVER);
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .min_h(gpui::px(36.))
        .px_3()
        .py_1()
        .rounded(gpui::px(theme.tokens().radius_chip))
        .bg(bg)
        .text_color(fg)
        .font_family(theme.tokens().label_font())
        .text_size(theme.text(typography::LABEL_LARGE))
        .cursor_pointer()
        .hover(move |s| s.bg(hover));
    if selected {
        row = row.child(icon(Icon::Check, icon_size::SMALL, fg));
    } else {
        row = row.child(div().w(gpui::px(16.)).flex_shrink_0());
    }
    row.child(
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .child(SharedString::from(label.to_string())),
    )
}

/// Indikator validasi JSON body berikon check/close.
pub fn json_indicator(theme: &Theme, status: &Result<(), String>) -> gpui::Div {
    let (text, color, icon_kind) = match status {
        Ok(()) => ("JSON valid".to_string(), theme.success, Icon::Check),
        Err(message) => (
            format!("JSON tidak valid: {message}"),
            theme.error,
            Icon::Close,
        ),
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(icon(icon_kind, icon_size::MEDIUM, color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(font::MONO)
                .text_size(theme.text(typography::BODY_SMALL))
                .text_color(color)
                .child(SharedString::from(text)),
        )
}
