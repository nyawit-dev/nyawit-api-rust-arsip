//! UI khas fitur response: judul berikon + viewer kartu style aktif.

use ::ui::components::{self, CardVariant};
use ::ui::theme::font;
use ::ui::{Icon, Theme};
use domain::highlight::TokenKind;
use gpui::{div, prelude::*, rgb, SharedString};

pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::Layers, label)
}

/// Viewer response: kartu outlined mono yang mengisi ruang
/// tersisa; isi panjang scroll horizontal+vertikal di dalam
/// kartu (bukan meluber), tinggi dibatasi agar panel lain
/// tetap terlihat di jendela pendek.
pub fn response_viewer(theme: &Theme, id: &'static str, text: SharedString) -> gpui::Div {
    div().flex_1().min_w_0().w_full().child(
        components::card(theme, CardVariant::Outlined)
            .id(id)
            .w_full()
            .max_h(gpui::px(420.))
            .overflow_scroll()
            .whitespace_nowrap()
            .font_family(font::MONO)
            .text_sm()
            .text_color(theme.on_surface)
            .child(text),
    )
}

/// Satu token JSON berwarna sesuai jenisnya.
pub fn token_span(theme: &Theme, text: String, kind: TokenKind) -> gpui::Div {
    let color = match kind {
        TokenKind::Key => theme.primary,
        TokenKind::String => theme.success,
        TokenKind::Number => theme.warning,
        TokenKind::Keyword => rgb(0xa8_55_f7),
        TokenKind::Punctuation => theme.on_surface_variant,
        TokenKind::Plain => theme.on_surface,
    };
    div()
        .flex_shrink_0()
        .whitespace_nowrap()
        .font_family(font::MONO)
        .text_sm()
        .text_color(color)
        .child(SharedString::from(text))
}
