//! UI khas fitur websocket: judul, chip state, baris log berikon arah.

use ::ui::components;
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{font, mix, typography};
use ::ui::Theme;
use domain::websocket::{WsDirection, WsLogEntry, WsState};
use gpui::{div, prelude::*, SharedString};

pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::Plug, label)
}

/// Chip state koneksi: titik status + label berwarna.
pub fn state_badge(theme: &Theme, state: &WsState) -> gpui::Div {
    let color = match state {
        WsState::Connected => theme.success,
        WsState::Connecting | WsState::Closing => theme.warning,
        WsState::Error { .. } => theme.error,
        _ => theme.on_surface_variant,
    };
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .max_w(gpui::px(280.))
        .h(gpui::px(theme.tokens().density.chip_h))
        .px_2()
        .rounded(gpui::px(theme.tokens().radius_chip))
        .bg(mix(theme.surface_container_low, color, 0.16))
        .border_1()
        .border_color(color)
        .font_family(font::MONO)
        .text_size(theme.text(typography::LABEL_LARGE))
        .text_color(color)
        .child(components::dot_badge(color))
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(SharedString::from(state.label())),
        )
}

/// Satu baris log pesan: ikon arah (kirim/terima/sistem) + teks.
pub fn log_row(theme: &Theme, entry: &WsLogEntry) -> gpui::Div {
    let (color, icon_kind) = match entry.direction {
        WsDirection::Sent => (theme.primary, Icon::Send),
        WsDirection::Received => (theme.success, Icon::Download),
        WsDirection::System => (theme.on_surface_variant, Icon::Clock),
    };
    div()
        .flex()
        .items_center()
        .gap_1()
        .w_full()
        .min_w_0()
        .min_h(gpui::px(theme.tokens().density.tree_row_h))
        .px_2()
        .rounded(gpui::px(theme.tokens().radius_chip))
        .bg(theme.surface_container_low)
        .child(icon(icon_kind, icon_size::SMALL, color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(font::MONO)
                .text_size(theme.text(typography::BODY_SMALL))
                .text_color(color)
                .child(SharedString::from(entry.render())),
        )
}
