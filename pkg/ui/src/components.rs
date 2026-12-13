//! Komponen bersama — HANYA yang dipakai semua fitur. Sejak
//! sistem style (v0.10.0) fungsi di sini TIDAK menggambar
//! Material 3 langsung: semuanya men-dispatch ke kontrak
//! `ThemeStyle` style aktif (`theme.style()`), jadi button/chip/
//! card/tab/nav/field/panel berubah bahasa komponen mengikuti
//! style terpilih. Komponen kecil tanpa varian struktural
//! (switch/checkbox/badge/snackbar/dialog) memakai token style
//! aktif (radius/border/shadow/tipografi label).
//!
//! Pola: komponen interaktif mengembalikan `Stateful<Div>` ber-id;
//! pemanggil memasang handler (`on_mouse_down(cx.listener(...))`)
//! sendiri, jadi komponen tidak tahu logika aplikasi.

use gpui::{div, prelude::*, px, Div, ElementId, Rgba, SharedString, Stateful};

use crate::icons::{icon, icon_size, Icon};
use crate::style::{apply_shadow, bordered, NavPlacement};
use crate::theme::{typography, Theme};

/// Varian tombol (semantik bersama semua style).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Filled,
    Tonal,
    Elevated,
    Outlined,
    Text,
}

/// Tombol style aktif: berikon + label. Semua tombol di aplikasi
/// wajib berikon (masukan pengguna); `icon: None` hanya untuk
/// kompatibilitas pemanggil lama.
pub fn button(
    theme: &Theme,
    id: impl Into<ElementId>,
    variant: ButtonVariant,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    theme
        .style()
        .button(theme, id.into(), variant, icon_kind, text.into())
}

/// Tombol utama lama = filled (tanpa ikon; migrasi ke `button`).
pub fn primary_button(
    theme: &Theme,
    id: &'static str,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    button(theme, id, ButtonVariant::Filled, None, text)
}

/// Tombol sekunder lama = outlined (tanpa ikon; migrasi ke `button`).
pub fn ghost_button(
    theme: &Theme,
    id: &'static str,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    button(theme, id, ButtonVariant::Outlined, None, text)
}

/// Varian icon button (semantik bersama semua style).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconButtonVariant {
    Standard,
    Filled,
    Tonal,
    Outlined,
}

/// Icon button style aktif 40x40; `selected` untuk toggle.
pub fn icon_button_variant(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    variant: IconButtonVariant,
    selected: bool,
) -> Stateful<Div> {
    theme
        .style()
        .icon_button(theme, id.into(), icon_kind, variant, selected)
}

/// Icon button standar (paling umum: tutup, hapus, tambah).
pub fn icon_button(theme: &Theme, id: impl Into<ElementId>, icon_kind: Icon) -> Stateful<Div> {
    icon_button_variant(theme, id, icon_kind, IconButtonVariant::Standard, false)
}

/// Tombol aksi utama besar (Kirim/Hubungkan/Panggil) style aktif:
/// tinggi 56, primary-container, ikon 24 + label.
pub fn extended_fab(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    theme.style().fab(theme, id.into(), icon_kind, text.into())
}

/// Filter chip style aktif: terpilih ditandai ikon check.
pub fn filter_chip(
    theme: &Theme,
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    theme
        .style()
        .chip(theme, id.into(), None, text.into(), selected)
}

/// Assist chip style aktif: ikon + label, tanpa state terpilih.
pub fn assist_chip(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    theme
        .style()
        .chip(theme, id.into(), Some(icon_kind), text.into(), false)
}

/// Varian kartu (semantik bersama semua style).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CardVariant {
    Elevated,
    Filled,
    Outlined,
}

/// Kartu style aktif.
pub fn card(theme: &Theme, variant: CardVariant) -> Div {
    theme.style().card(theme, variant)
}

/// Panel style aktif (kartu outlined padding rapat).
pub fn panel(theme: &Theme) -> Div {
    theme.style().panel(theme)
}

/// Spesifikasi text field bersama semua style.
pub struct TextField<'a> {
    pub label: &'a str,
    pub value: &'a str,
    pub active: bool,
    pub mono: bool,
    pub supporting: Option<&'a str>,
    pub leading: Option<Icon>,
    pub error: bool,
}

impl<'a> TextField<'a> {
    pub fn new(label: &'a str, value: &'a str, active: bool) -> Self {
        Self {
            label,
            value,
            active,
            mono: true,
            supporting: None,
            leading: None,
            error: false,
        }
    }
}

/// Text field style aktif (varian outlined M3 / padanannya).
pub fn outlined_text_field(
    theme: &Theme,
    id: impl Into<ElementId>,
    spec: &TextField<'_>,
) -> Stateful<Div> {
    theme.style().text_field(theme, id.into(), spec, false)
}

/// Text field style aktif (varian filled M3 / padanannya).
pub fn filled_text_field(
    theme: &Theme,
    id: impl Into<ElementId>,
    spec: &TextField<'_>,
) -> Stateful<Div> {
    theme.style().text_field(theme, id.into(), spec, true)
}

/// Field lama = outlined tanpa supporting/leading.
pub fn text_field(
    theme: &Theme,
    id: &'static str,
    field_label: &str,
    value: &str,
    active: bool,
    mono: bool,
) -> Stateful<Div> {
    let mut spec = TextField::new(field_label, value, active);
    spec.mono = mono;
    outlined_text_field(theme, id, &spec)
}

/// Tab style aktif (indikator/pill/blok/kurung siku/underline
/// tergantung style) dengan ikon opsional. Nama lama dipertahankan.
pub fn m3_tab(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    theme
        .style()
        .tab(theme, id.into(), icon_kind, text.into(), selected)
}

/// Item navigation rail style aktif: indikator + ikon + label kecil.
pub fn navigation_rail_item(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    theme.style().nav_item(
        theme,
        id.into(),
        NavPlacement::Rail,
        icon_kind,
        text.into(),
        active,
    )
}

/// Item navigation drawer style aktif: baris ikon + label.
pub fn navigation_drawer_item(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    theme.style().nav_item(
        theme,
        id.into(),
        NavPlacement::Drawer,
        icon_kind,
        text.into(),
        active,
    )
}

fn small_label(theme: &Theme, text: &str, color: Rgba) -> Div {
    let tokens = theme.tokens();
    div()
        .text_size(theme.text(typography::LABEL_SMALL))
        .line_height(theme.line(typography::LABEL_SMALL))
        .font_weight(tokens.label_weight)
        .font_family(tokens.label_font())
        .text_color(color)
        .child(SharedString::from(tokens.transform_label(text)))
}

/// Switch mengikuti token style: track 52x32, radius chip style
/// (pill di M3/glass/soft, kotak di brutalist/terminal, kecil di
/// minimal), thumb + ikon check saat on.
pub fn switch(theme: &Theme, id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let tokens = theme.tokens();
    let track = if on {
        theme.primary
    } else {
        theme.surface_container_highest
    };
    let thumb_color = if on { theme.on_primary } else { theme.outline };
    let mut thumb = div()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(tokens.radius_chip))
        .bg(thumb_color);
    thumb = if on {
        thumb
            .size(px(24.))
            .child(icon(Icon::Check, icon_size::SMALL, theme.primary))
    } else {
        thumb.size(px(16.))
    };
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .w(px(52.))
        .h(px(32.))
        .px_1()
        .rounded(px(tokens.radius_chip))
        .bg(track)
        .cursor_pointer()
        .child(thumb);
    element = if on {
        element.justify_end()
    } else {
        bordered(
            element.justify_start(),
            tokens.border_width.max(1.),
            theme.outline,
        )
    };
    if tokens.border_width >= 3. {
        element = bordered(element, 3., theme.outline);
    }
    element
}

/// Checkbox 18px mengikuti radius field style; tercentang =
/// primary + ikon check.
pub fn checkbox(theme: &Theme, id: impl Into<ElementId>, checked: bool) -> Stateful<Div> {
    let tokens = theme.tokens();
    let element = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(18.))
        .rounded(px(tokens.radius_field.min(6.)))
        .cursor_pointer();
    if checked {
        let checked = element
            .bg(theme.primary)
            .child(icon(Icon::Check, px(14.), theme.on_primary));
        if tokens.border_width >= 3. {
            bordered(checked, 3., theme.outline)
        } else {
            checked
        }
    } else {
        bordered(
            element,
            tokens.border_width.max(1.),
            theme.on_surface_variant,
        )
    }
}

/// Divider (outline-variant; tebal mengikuti border style,
/// maks 2px supaya tidak mendominasi).
pub fn divider(theme: &Theme) -> Div {
    let tokens = theme.tokens();
    div()
        .h(px(tokens.border_width.clamp(1., 2.)))
        .w_full()
        .bg(theme.outline_variant)
}

/// Badge kecil (error) untuk hitungan/status; radius chip style.
pub fn badge(theme: &Theme, text: impl Into<SharedString>) -> Div {
    let tokens = theme.tokens();
    let text: SharedString = text.into();
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(16.))
        .h(px(16.))
        .px_1()
        .rounded(px(tokens.radius_chip))
        .bg(theme.error)
        .child(small_label(theme, &text, theme.on_error))
}

/// Titik badge (indikator dirty/aktif tanpa angka).
pub fn dot_badge(color: Rgba) -> Div {
    div().size(px(8.)).rounded(px(999.)).bg(color)
}

/// Snackbar style aktif: inverse-surface, ikon, pesan, aksi teks
/// opsional. Seluruh permukaan bisa diklik (handler pemanggil).
pub fn snackbar(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    message: impl Into<SharedString>,
    action: Option<&str>,
) -> Stateful<Div> {
    let tokens = theme.tokens();
    let message: SharedString = message.into();
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .py_3()
        .rounded(px(tokens.radius_chip))
        .bg(theme.inverse_surface)
        .cursor_pointer()
        .child(icon(icon_kind, icon_size::MEDIUM, theme.inverse_on_surface))
        .child(
            div()
                .text_size(theme.text(typography::BODY_MEDIUM))
                .line_height(theme.line(typography::BODY_MEDIUM))
                .font_family(tokens.label_font())
                .text_color(theme.inverse_on_surface)
                .child(message),
        );
    element = apply_shadow(element, &tokens, theme, 2);
    if tokens.border_width >= 3. {
        element = bordered(element, 3., theme.outline);
    }
    if let Some(action) = action {
        element = element.child(small_label(theme, action, theme.inverse_primary));
    }
    element
}

/// Permukaan dialog style aktif: radius kartu, surface-container-
/// high, judul + isi mengikuti tipografi label style.
pub fn dialog_surface(
    theme: &Theme,
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
) -> Div {
    let tokens = theme.tokens();
    let title: SharedString = title.into();
    let body: SharedString = body.into();
    let element = div()
        .flex()
        .flex_col()
        .gap_4()
        .p_6()
        .rounded(px(tokens.radius_card))
        .bg(theme.surface_container_high)
        .child(
            div()
                .text_size(theme.text(typography::HEADLINE_SMALL))
                .line_height(theme.line(typography::HEADLINE_SMALL))
                .font_weight(tokens.label_weight)
                .font_family(tokens.label_font())
                .text_color(theme.on_surface)
                .child(SharedString::from(tokens.transform_label(&title))),
        )
        .child(
            div()
                .text_size(theme.text(typography::BODY_MEDIUM))
                .line_height(theme.line(typography::BODY_MEDIUM))
                .font_family(tokens.label_font())
                .text_color(theme.on_surface_variant)
                .child(body),
        );
    let element = apply_shadow(element, &tokens, theme, 2);
    if tokens.border_width >= 3. {
        bordered(element, 3., theme.outline)
    } else {
        element
    }
}

/// Judul seksi bersama: ikon primary + label title-small style.
pub fn section_title(theme: &Theme, icon_kind: Icon, text: &str) -> Div {
    let tokens = theme.tokens();
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(icon(icon_kind, icon_size::MEDIUM, theme.primary))
        .child(
            div()
                .text_size(theme.text(typography::TITLE_SMALL))
                .line_height(theme.line(typography::TITLE_SMALL))
                .font_weight(tokens.label_weight)
                .font_family(tokens.label_font())
                .text_color(theme.on_surface)
                .child(SharedString::from(tokens.transform_label(text))),
        )
}

/// Keadaan kosong bersama (putaran poles A): ikon + judul +
/// penjelasan + aksi opsional, spacing token konsisten.
pub fn empty_state(theme: &Theme, icon_kind: Icon, title: &str, detail: &str) -> Div {
    let tokens = theme.tokens();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .px_4()
        .py_6()
        .rounded(px(tokens.radius_card))
        .bg(theme.surface_container_low)
        .child(icon(icon_kind, icon_size::LARGE, theme.on_surface_variant))
        .child(
            div()
                .text_size(theme.text(typography::TITLE_SMALL))
                .line_height(theme.line(typography::TITLE_SMALL))
                .font_weight(tokens.label_weight)
                .font_family(tokens.label_font())
                .text_color(theme.on_surface)
                .child(SharedString::from(tokens.transform_label(title))),
        )
        .child(
            div()
                .text_size(theme.text(typography::BODY_SMALL))
                .line_height(theme.line(typography::BODY_SMALL))
                .text_color(theme.on_surface_variant)
                .child(SharedString::from(detail.to_string())),
        )
}

/// Keadaan memuat bersama: indikator titik berdenyut sederhana
/// (GPUI tanpa animasi spinner bawaan di sini) + label.
pub fn loading_state(theme: &Theme, label: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .py_3()
        .child(dot_badge(theme.primary))
        .child(dot_badge(theme.secondary))
        .child(dot_badge(theme.tertiary))
        .child(
            div()
                .text_size(theme.text(typography::BODY_MEDIUM))
                .line_height(theme.line(typography::BODY_MEDIUM))
                .text_color(theme.on_surface_variant)
                .child(SharedString::from(label.to_string())),
        )
}

/// Banner error bersama dengan aksi coba lagi opsional; pemanggil
/// memasang handler klik pada seluruh banner bila `retry` ada.
pub fn error_banner(
    theme: &Theme,
    id: impl Into<ElementId>,
    message: &str,
    retry: bool,
) -> Stateful<Div> {
    let tokens = theme.tokens();
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .py_3()
        .rounded(px(tokens.radius_card))
        .bg(theme.error_container)
        .child(icon(
            Icon::Close,
            icon_size::MEDIUM,
            theme.on_error_container,
        ))
        .child(
            div()
                .flex_1()
                .text_size(theme.text(typography::BODY_MEDIUM))
                .line_height(theme.line(typography::BODY_MEDIUM))
                .text_color(theme.on_error_container)
                .child(SharedString::from(message.to_string())),
        );
    if retry {
        element = element.cursor_pointer().child(small_label(
            theme,
            "Coba lagi",
            theme.on_error_container,
        ));
    }
    element
}

/// Pegangan splitter panel (drag oleh shell): garis tipis dengan
/// area tangkap 8px + kursor resize.
pub fn splitter(theme: &Theme, id: impl Into<ElementId>, vertical: bool) -> Stateful<Div> {
    let element = div().id(id).bg(theme.outline_variant);
    if vertical {
        element
            .w(px(8.))
            .h_full()
            .cursor(gpui::CursorStyle::ResizeLeftRight)
    } else {
        element
            .h(px(8.))
            .w_full()
            .cursor(gpui::CursorStyle::ResizeUpDown)
    }
}

/// View tooltip GPUI asli untuk icon button.
pub struct TooltipView {
    theme: Theme,
    text: SharedString,
}

impl gpui::Render for TooltipView {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        let tokens = self.theme.tokens();
        div()
            .px_3()
            .py_2()
            .rounded(px(tokens.radius_chip))
            .bg(self.theme.inverse_surface)
            .text_size(self.theme.text(typography::LABEL_MEDIUM))
            .line_height(self.theme.line(typography::LABEL_MEDIUM))
            .font_family(tokens.label_font())
            .text_color(self.theme.inverse_on_surface)
            .child(self.text.clone())
    }
}

/// Pasang tooltip GPUI pada elemen interaktif (icon button dll).
pub fn with_tooltip(
    element: Stateful<Div>,
    theme: &Theme,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    let theme = *theme;
    let text: SharedString = text.into();
    element.tooltip(move |_window, cx| {
        cx.new(|_| TooltipView {
            theme,
            text: text.clone(),
        })
        .into()
    })
}

/// Icon button + tooltip sekaligus (pola baku putaran poles A).
pub fn icon_button_tooltip(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    tooltip: impl Into<SharedString>,
) -> Stateful<Div> {
    with_tooltip(icon_button(theme, id, icon_kind), theme, tooltip)
}

/// Kontainer scroll vertikal untuk daftar/body panjang
/// (putaran poles A): tinggi maks + overflow scroll GPUI.
pub fn scroll_area(id: impl Into<ElementId>, max_height: f32, child: Div) -> Stateful<Div> {
    div()
        .id(id)
        .max_h(px(max_height))
        .overflow_y_scroll()
        .child(child)
}
