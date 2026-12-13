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
        .h(gpui::px(32.))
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
    row.child(SharedString::from(method.to_string()))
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
                .font_family(font::MONO)
                .text_size(theme.text(typography::BODY_SMALL))
                .text_color(color)
                .child(SharedString::from(text)),
        )
}
