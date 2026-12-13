//! Primitif generik bersama — HANYA yang dipakai semua fitur:
//! tombol, text field, panel. Komponen khas fitur (tree collection,
//! dropdown method, tab editor, viewer response, status bar) tinggal
//! di `ui` module feature masing-masing, bukan di sini.
//!
//! Pola: komponen mengembalikan `Stateful<Div>` ber-id; pemanggil
//! memasang handler (`on_mouse_down(cx.listener(...))`) sendiri,
//! jadi komponen tidak tahu logika aplikasi.

use gpui::{div, prelude::*, px, Div, SharedString, Stateful};

use crate::theme::{font, radius, Theme};

/// Tombol utama (aksen cyan, teks obsidian).
pub fn primary_button(
    theme: &Theme,
    id: &'static str,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_4()
        .py_2()
        .rounded(radius::MD)
        .bg(theme.accent_dim)
        .text_color(theme.bg)
        .font_family(font::SANS)
        .cursor_pointer()
        .hover(|s| s.bg(theme.accent))
        .child(label.into())
}

/// Tombol sekunder (surface + border 1px).
pub fn ghost_button(
    theme: &Theme,
    id: &'static str,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_3()
        .py_2()
        .rounded(radius::MD)
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .text_color(theme.text)
        .font_family(font::SANS)
        .cursor_pointer()
        .hover(|s| s.border_color(theme.divider))
        .child(label.into())
}

/// Field input teks custom: label kecil + kotak mono, border cyan
/// saat aktif. Pengetikan ditangani view pemilik state.
pub fn text_field(
    theme: &Theme,
    id: &'static str,
    label: &str,
    value: &str,
    active: bool,
    mono: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_sm()
                .text_color(theme.text_muted)
                .font_family(font::SANS)
                .child(SharedString::from(label.to_string())),
        )
        .child(
            div()
                .min_h(px(34.))
                .px_3()
                .py_2()
                .rounded(radius::MD)
                .border_1()
                .border_color(if active {
                    theme.accent_dim
                } else {
                    theme.border
                })
                .bg(theme.mantle)
                .text_color(theme.text)
                .font_family(if mono { font::MONO } else { font::SANS })
                .child(SharedString::from(if value.is_empty() {
                    " ".to_string()
                } else {
                    value.to_string()
                })),
        )
}

/// Panel ber-border 1px (pengganti shadow berat, sesuai DESIGN.md).
pub fn panel(theme: &Theme) -> Div {
    div()
        .rounded(radius::MD)
        .border_1()
        .border_color(theme.border)
        .bg(theme.mantle)
        .p_3()
}
