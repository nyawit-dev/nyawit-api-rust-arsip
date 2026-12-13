//! Komponen Material 3 generik bersama — HANYA yang dipakai semua
//! fitur: tombol berikon, chip, kartu, text field, tab, switch,
//! checkbox, navigasi rail/drawer, badge, snackbar, dialog.
//! Komponen khas fitur (tree collection, dropdown method, viewer
//! response) tinggal di `ui` module feature masing-masing, tetapi
//! dibangun dari primitif di sini.
//!
//! Pola: komponen interaktif mengembalikan `Stateful<Div>` ber-id;
//! pemanggil memasang handler (`on_mouse_down(cx.listener(...))`)
//! sendiri, jadi komponen tidak tahu logika aplikasi. State layer
//! hover/pressed/focus mengikuti opasitas M3 (0.08/0.12/0.12);
//! GPUI tidak menyediakan ripple, jadi pressed memakai campuran
//! warna lebih kuat sebagai umpan balik tekan.

use gpui::{div, prelude::*, px, Div, ElementId, Rgba, SharedString, Stateful};

use crate::icons::{icon, icon_size, Icon};
use crate::theme::{font, mix, radius, state_layer, typography, Theme, TypeStyle};

fn transparent() -> Rgba {
    Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    }
}

fn text_style(element: Div, style: TypeStyle) -> Div {
    element
        .text_size(style.size)
        .line_height(style.line_height)
        .font_weight(style.weight)
        .font_family(font::SANS)
}

fn label(text: impl Into<SharedString>, style: TypeStyle, color: Rgba) -> Div {
    text_style(div(), style)
        .text_color(color)
        .child(text.into())
}

/// Varian tombol Material 3.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Filled,
    Tonal,
    Elevated,
    Outlined,
    Text,
}

fn button_colors(theme: &Theme, variant: ButtonVariant) -> (Rgba, Rgba, Option<Rgba>) {
    match variant {
        ButtonVariant::Filled => (theme.primary, theme.on_primary, None),
        ButtonVariant::Tonal => (
            theme.secondary_container,
            theme.on_secondary_container,
            None,
        ),
        ButtonVariant::Elevated => (theme.surface_container_low, theme.primary, None),
        ButtonVariant::Outlined => (theme.bg, theme.primary, Some(theme.outline)),
        ButtonVariant::Text => (theme.bg, theme.primary, None),
    }
}

/// Tombol M3: radius penuh, tinggi 40, ikon opsional + label.
/// Semua tombol di aplikasi wajib berikon (masukan pengguna);
/// `icon: None` hanya untuk kompatibilitas pemanggil lama.
pub fn button(
    theme: &Theme,
    id: impl Into<ElementId>,
    variant: ButtonVariant,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    let (bg, fg, border) = button_colors(theme, variant);
    let hover = mix(bg, fg, state_layer::HOVER);
    let pressed = mix(bg, fg, state_layer::PRESSED + 0.04);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .h(px(40.))
        .px_4()
        .rounded(radius::FULL)
        .bg(bg)
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .focus(move |s| s.bg(mix(bg, fg, state_layer::FOCUS)));
    if let Some(border) = border {
        element = element.border_1().border_color(border);
    }
    if variant == ButtonVariant::Elevated {
        element = element.shadow_sm();
    }
    if let Some(icon_kind) = icon_kind {
        element = element.child(icon(icon_kind, icon_size::MEDIUM, fg));
    }
    element.child(label(text, typography::LABEL_LARGE, fg))
}

/// Tombol utama lama = filled M3 (tanpa ikon; migrasi ke `button`).
pub fn primary_button(
    theme: &Theme,
    id: &'static str,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    button(theme, id, ButtonVariant::Filled, None, text)
}

/// Tombol sekunder lama = outlined M3 (tanpa ikon; migrasi ke `button`).
pub fn ghost_button(
    theme: &Theme,
    id: &'static str,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    button(theme, id, ButtonVariant::Outlined, None, text)
}

/// Varian icon button M3.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconButtonVariant {
    Standard,
    Filled,
    Tonal,
    Outlined,
}

/// Icon button M3 40x40 radius penuh; `selected` untuk toggle
/// (terpilih = container terisi + ikon on-container).
pub fn icon_button_variant(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    variant: IconButtonVariant,
    selected: bool,
) -> Stateful<Div> {
    let (bg, fg, border) = match (variant, selected) {
        (IconButtonVariant::Filled, true) => (theme.primary, theme.on_primary, None),
        (IconButtonVariant::Filled, false) => {
            (theme.surface_container_highest, theme.primary, None)
        }
        (IconButtonVariant::Tonal | IconButtonVariant::Standard, true) => (
            theme.secondary_container,
            theme.on_secondary_container,
            None,
        ),
        (IconButtonVariant::Tonal, false) => (
            theme.surface_container_highest,
            theme.on_surface_variant,
            None,
        ),
        (IconButtonVariant::Outlined, true) => {
            (theme.inverse_surface, theme.inverse_on_surface, None)
        }
        (IconButtonVariant::Outlined, false) => {
            (theme.bg, theme.on_surface_variant, Some(theme.outline))
        }
        (IconButtonVariant::Standard, false) => (theme.bg, theme.on_surface_variant, None),
    };
    let hover = mix(bg, fg, state_layer::HOVER);
    let pressed = mix(bg, fg, state_layer::PRESSED + 0.04);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(40.))
        .rounded(radius::FULL)
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed));
    if let Some(border) = border {
        element = element.border_1().border_color(border);
    }
    element.child(icon(icon_kind, icon_size::LARGE, fg))
}

/// Icon button standar (paling umum: tutup, hapus, tambah).
pub fn icon_button(theme: &Theme, id: impl Into<ElementId>, icon_kind: Icon) -> Stateful<Div> {
    icon_button_variant(theme, id, icon_kind, IconButtonVariant::Standard, false)
}

/// Extended FAB M3 (tombol Kirim): tinggi 56, radius large,
/// primary-container, ikon 24 + label, bayangan elevasi.
pub fn extended_fab(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    let bg = theme.primary_container;
    let fg = theme.on_primary_container;
    let hover = mix(bg, fg, state_layer::HOVER);
    let pressed = mix(bg, fg, state_layer::PRESSED + 0.04);
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .h(px(56.))
        .px_5()
        .rounded(radius::LG)
        .bg(bg)
        .shadow_md()
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .child(icon(icon_kind, icon_size::LARGE, fg))
        .child(label(text, typography::LABEL_LARGE, fg))
}

/// Filter chip M3: terpilih = secondary-container + ikon check.
pub fn filter_chip(
    theme: &Theme,
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    chip(theme, id, None, text, selected)
}

/// Assist chip M3: ikon + label, tidak punya state terpilih.
pub fn assist_chip(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    chip(theme, id, Some(icon_kind), text, false)
}

fn chip(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    let (bg, fg) = if selected {
        (theme.secondary_container, theme.on_secondary_container)
    } else {
        (theme.surface_container_low, theme.on_surface_variant)
    };
    let hover = mix(bg, fg, state_layer::HOVER);
    let pressed = mix(bg, fg, state_layer::PRESSED + 0.04);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .gap_1()
        .h(px(32.))
        .px_3()
        .rounded(radius::SM)
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed));
    if !selected {
        element = element.border_1().border_color(theme.outline_variant);
    }
    if selected {
        element = element.child(icon(Icon::Check, icon_size::SMALL, fg));
    } else if let Some(icon_kind) = icon_kind {
        element = element.child(icon(icon_kind, icon_size::SMALL, fg));
    }
    element.child(label(text, typography::LABEL_LARGE, fg))
}

/// Varian kartu Material 3.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CardVariant {
    Elevated,
    Filled,
    Outlined,
}

/// Kartu M3: radius medium, permukaan bertingkat per varian.
pub fn card(theme: &Theme, variant: CardVariant) -> Div {
    let base = div().rounded(radius::MD).p_4();
    match variant {
        CardVariant::Elevated => base.bg(theme.surface_container_low).shadow_sm(),
        CardVariant::Filled => base.bg(theme.surface_container_highest),
        CardVariant::Outlined => base
            .bg(theme.surface)
            .border_1()
            .border_color(theme.outline_variant),
    }
}

/// Panel lama = kartu outlined M3.
pub fn panel(theme: &Theme) -> Div {
    card(theme, CardVariant::Outlined).p_3()
}

/// Spesifikasi text field M3.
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

fn text_field_shell(
    theme: &Theme,
    id: impl Into<ElementId>,
    spec: &TextField<'_>,
    filled: bool,
) -> Stateful<Div> {
    let label_color = if spec.error {
        theme.error
    } else if spec.active {
        theme.primary
    } else {
        theme.on_surface_variant
    };
    let border_color = if spec.error {
        theme.error
    } else if spec.active {
        theme.primary
    } else {
        theme.outline
    };
    let mut field = div()
        .flex()
        .items_center()
        .gap_2()
        .min_h(px(56.))
        .px_4()
        .py_2()
        .bg(if filled {
            theme.surface_container_highest
        } else {
            theme.surface_container_low
        })
        .text_color(theme.on_surface)
        .font_family(if spec.mono { font::MONO } else { font::SANS })
        .text_size(typography::BODY_LARGE.size)
        .line_height(typography::BODY_LARGE.line_height);
    field = if filled {
        // Filled: sudut atas medium, indikator bawah 2px saat aktif.
        field
            .rounded_t(radius::XS)
            .border_b_2()
            .border_color(border_color)
    } else {
        field
            .rounded(radius::XS)
            .border_1()
            .border_color(border_color)
    };
    if let Some(leading) = spec.leading {
        field = field.child(icon(leading, icon_size::LARGE, theme.on_surface_variant));
    }
    let value = if spec.value.is_empty() {
        " ".to_string()
    } else {
        spec.value.to_string()
    };
    field = field.child(div().flex_1().child(SharedString::from(value)));
    if spec.error {
        field = field.child(icon(Icon::Close, icon_size::MEDIUM, theme.error));
    }
    let mut column = div()
        .id(id)
        .flex()
        .flex_col()
        .gap_1()
        .child(label(
            spec.label.to_string(),
            typography::LABEL_MEDIUM,
            label_color,
        ))
        .child(field);
    if let Some(supporting) = spec.supporting {
        column = column.child(
            label(
                supporting.to_string(),
                typography::BODY_SMALL,
                if spec.error {
                    theme.error
                } else {
                    theme.on_surface_variant
                },
            )
            .px_4(),
        );
    }
    column
}

/// Text field outlined M3: label + supporting text + ikon leading.
pub fn outlined_text_field(
    theme: &Theme,
    id: impl Into<ElementId>,
    spec: &TextField<'_>,
) -> Stateful<Div> {
    text_field_shell(theme, id, spec, false)
}

/// Text field filled M3: permukaan terisi + indikator bawah.
pub fn filled_text_field(
    theme: &Theme,
    id: impl Into<ElementId>,
    spec: &TextField<'_>,
) -> Stateful<Div> {
    text_field_shell(theme, id, spec, true)
}

/// Field lama = outlined M3 tanpa supporting/leading.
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

/// Tab M3 dengan indikator aktif (garis primary 3px radius penuh)
/// dan ikon opsional.
pub fn m3_tab(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    let fg = if selected {
        theme.primary
    } else {
        theme.on_surface_variant
    };
    let hover_bg = mix(theme.bg, fg, state_layer::HOVER);
    let mut row = div().flex().items_center().gap_2().px_4().pt_2();
    if let Some(icon_kind) = icon_kind {
        row = row.child(icon(icon_kind, icon_size::MEDIUM, fg));
    }
    row = row.child(label(text, typography::TITLE_SMALL, fg));
    div()
        .id(id)
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .child(row)
        .child(
            div()
                .h(px(3.))
                .w_full()
                .rounded(radius::FULL)
                .bg(if selected {
                    theme.primary
                } else {
                    transparent()
                }),
        )
}

/// Item navigation rail M3: indikator pill + ikon + label kecil.
pub fn navigation_rail_item(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    let (indicator, fg) = if active {
        (theme.secondary_container, theme.on_secondary_container)
    } else {
        (transparent(), theme.on_surface_variant)
    };
    let hover = mix(theme.surface_container_low, fg, state_layer::HOVER);
    div()
        .id(id)
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .py_1()
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(56.))
                .h(px(32.))
                .rounded(radius::FULL)
                .bg(indicator)
                .child(icon(icon_kind, icon_size::LARGE, fg)),
        )
        .child(label(text, typography::LABEL_MEDIUM, fg))
}

/// Item navigation drawer M3: baris pill penuh ikon + label,
/// aktif = secondary-container.
pub fn navigation_drawer_item(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    let (bg, fg) = if active {
        (theme.secondary_container, theme.on_secondary_container)
    } else {
        (transparent(), theme.on_surface_variant)
    };
    let hover = mix(theme.surface_container_low, fg, state_layer::HOVER);
    let pressed = mix(theme.surface_container_low, fg, state_layer::PRESSED);
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_3()
        .h(px(56.))
        .px_4()
        .rounded(radius::FULL)
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .child(icon(icon_kind, icon_size::LARGE, fg))
        .child(label(text, typography::LABEL_LARGE, fg))
}

/// Switch M3: track 52x32, thumb membesar + ikon check saat on.
pub fn switch(theme: &Theme, id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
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
        .rounded(radius::FULL)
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
        .rounded(radius::FULL)
        .bg(track)
        .cursor_pointer()
        .child(thumb);
    element = if on {
        element.justify_end()
    } else {
        element
            .justify_start()
            .border_1()
            .border_color(theme.outline)
    };
    element
}

/// Checkbox M3 18px: tercentang = primary + ikon check.
pub fn checkbox(theme: &Theme, id: impl Into<ElementId>, checked: bool) -> Stateful<Div> {
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(18.))
        .rounded(radius::XS)
        .cursor_pointer();
    element = if checked {
        element
            .bg(theme.primary)
            .child(icon(Icon::Check, px(14.), theme.on_primary))
    } else {
        element.border_1().border_color(theme.on_surface_variant)
    };
    element
}

/// Divider M3 (outline-variant, 1px, lebar penuh).
pub fn divider(theme: &Theme) -> Div {
    div().h(px(1.)).w_full().bg(theme.outline_variant)
}

/// Badge M3 kecil (error container) untuk hitungan/status.
pub fn badge(theme: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(16.))
        .h(px(16.))
        .px_1()
        .rounded(radius::FULL)
        .bg(theme.error)
        .child(label(text, typography::LABEL_SMALL, theme.on_error))
}

/// Titik badge (indikator dirty/aktif tanpa angka).
pub fn dot_badge(color: Rgba) -> Div {
    div().size(px(8.)).rounded(radius::FULL).bg(color)
}

/// Snackbar M3: inverse-surface, ikon, pesan, aksi teks opsional.
/// Seluruh permukaan bisa diklik (handler dipasang pemanggil).
pub fn snackbar(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    message: impl Into<SharedString>,
    action: Option<&str>,
) -> Stateful<Div> {
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .py_3()
        .rounded(radius::XS)
        .bg(theme.inverse_surface)
        .shadow_md()
        .cursor_pointer()
        .child(icon(icon_kind, icon_size::MEDIUM, theme.inverse_on_surface))
        .child(label(
            message,
            typography::BODY_MEDIUM,
            theme.inverse_on_surface,
        ));
    if let Some(action) = action {
        element = element.child(label(
            action.to_string(),
            typography::LABEL_LARGE,
            theme.inverse_primary,
        ));
    }
    element
}

/// Permukaan dialog M3: radius extra-large, surface-container-high,
/// judul headline-small + isi body-medium.
pub fn dialog_surface(
    theme: &Theme,
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .p_6()
        .rounded(radius::XL)
        .bg(theme.surface_container_high)
        .shadow_lg()
        .child(label(title, typography::HEADLINE_SMALL, theme.on_surface))
        .child(label(
            body,
            typography::BODY_MEDIUM,
            theme.on_surface_variant,
        ))
}

/// Judul seksi bersama: ikon primary + label title-small.
pub fn section_title(theme: &Theme, icon_kind: Icon, text: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(icon(icon_kind, icon_size::MEDIUM, theme.primary))
        .child(label(
            text.to_string(),
            typography::TITLE_SMALL,
            theme.on_surface,
        ))
}
