//! UI khas fitur websocket: judul seksi, badge state, baris log.

use ::ui::theme::{font, radius};
use ::ui::Theme;
use domain::websocket::{WsDirection, WsLogEntry, WsState};
use gpui::{div, prelude::*, Div, SharedString};

pub fn section_title(theme: &Theme, label: &str) -> Div {
    div()
        .text_sm()
        .text_color(theme.text_muted)
        .font_family(font::SANS)
        .child(SharedString::from(label.to_uppercase()))
}

/// Badge state koneksi berwarna.
pub fn state_badge(theme: &Theme, state: &WsState) -> Div {
    let color = match state {
        WsState::Connected => theme.success,
        WsState::Connecting | WsState::Closing => theme.warning,
        WsState::Error { .. } => theme.danger,
        _ => theme.text_muted,
    };
    div()
        .px_2()
        .py_1()
        .rounded(radius::SM)
        .bg(theme.surface)
        .border_1()
        .border_color(color)
        .text_sm()
        .font_family(font::MONO)
        .text_color(color)
        .child(SharedString::from(state.label()))
}

/// Satu baris log pesan, warna menurut arah.
pub fn log_row(theme: &Theme, entry: &WsLogEntry) -> Div {
    let color = match entry.direction {
        WsDirection::Sent => theme.accent,
        WsDirection::Received => theme.success,
        WsDirection::System => theme.text_muted,
    };
    div()
        .px_2()
        .py_1()
        .rounded(radius::SM)
        .bg(theme.mantle)
        .text_sm()
        .font_family(font::MONO)
        .text_color(color)
        .child(SharedString::from(entry.render()))
}
