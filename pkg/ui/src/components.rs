//! Komponen bersama — HANYA yang dipakai semua fitur. Sejak
//! sistem style (v0.10.0) fungsi di sini TIDAK menggambar
//! Material 3 langsung: semuanya men-dispatch ke kontrak
//! `ThemeStyle` style aktif (`theme.style()`), jadi button/chip/
//! card/tab/nav/field/panel berubah bahasa komponen mengikuti
//! style terpilih. Komponen kecil tanpa varian struktural
//! (switch/checkbox/badge) memakai token style
//! aktif (radius/border/shadow/tipografi label).
//!
//! Pola: komponen interaktif mengembalikan `Stateful<Div>` ber-id;
//! pemanggil memasang handler sendiri, jadi komponen tidak tahu
//! logika aplikasi.
//!
//! Kontrak aktivasi (Ronde 7): button/chip/icon-button/menu-item/
//! switch/checkbox/select/tab WAJIB memakai `on_click`, bukan
//! `on_mouse_down`. Renderer tidak bisa memasang `on_key_down`
//! sendiri karena aksi milik pemanggil, tetapi GPUI memetakan
//! Enter/Space pada elemen terfokus (`tab_index` 0 dari
//! `focusable()`) menjadi `ClickEvent::Keyboard` untuk handler
//! `on_click` — jadi satu handler melayani mouse + keyboard.
//! `on_mouse_down` hanya untuk field teks (fokus/kursor), drag,
//! dan baris yang butuh posisi mouse. Helper `on_activate` di
//! bawah adalah bentuk bakunya.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    anchored, deferred, div, ease_out_quint, point, prelude::*, px, Anchor, Animation,
    AnimationElement, AnimationExt, Bounds, Deferred, Div, ElementId, Pixels, Point, Rgba,
    SharedString, Stateful, Window,
};

use crate::icons::{icon, icon_size, Icon};
use crate::style::{apply_shadow, bordered, focusable, NavPlacement};
use crate::theme::{font, mix, motion, space, state_layer, typography, Theme};

/// Ukuran kontrol desktop rapat: Md baku (button 28 /
/// icon-button 24 / chip 24), Sm (24/22/20), Xs (20/20/20)
/// untuk toolbar padat. Tinggi persis dari token `Density`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ControlSize {
    Xs,
    Sm,
    #[default]
    Md,
}

/// Pasang handler aktivasi baku pada kontrol terfokus:
/// klik mouse DAN Enter/Space (dipetakan GPUI ke
/// `ClickEvent::Keyboard`). Semua button/chip/icon-button
/// memakai ini atau `.on_click(cx.listener(...))` langsung;
/// jangan `on_mouse_down` (mouse-only).
pub fn on_activate<V: 'static>(
    element: Stateful<Div>,
    cx: &mut gpui::Context<V>,
    handler: impl Fn(&mut V, &gpui::ClickEvent, &mut Window, &mut gpui::Context<V>) + 'static,
) -> Stateful<Div> {
    element.on_click(cx.listener(handler))
}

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
    button_sized(theme, id, variant, icon_kind, text, ControlSize::Md, false)
}

/// Tombol dengan ukuran + disabled eksplisit. Disabled =
/// redup, tanpa hover/active/cursor-pointer, keluar urutan
/// Tab; handler pemanggil tetap wajib memeriksa kondisi yang
/// sama (GPUI tidak memblokir klik).
#[allow(clippy::too_many_arguments)]
pub fn button_sized(
    theme: &Theme,
    id: impl Into<ElementId>,
    variant: ButtonVariant,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
    size: ControlSize,
    disabled: bool,
) -> Stateful<Div> {
    theme.style().button_sized(
        theme,
        id.into(),
        variant,
        icon_kind,
        text.into(),
        size,
        disabled,
    )
}

/// Tombol ukuran baku dengan state disabled.
pub fn button_disabled(
    theme: &Theme,
    id: impl Into<ElementId>,
    variant: ButtonVariant,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
    disabled: bool,
) -> Stateful<Div> {
    button_sized(
        theme,
        id,
        variant,
        icon_kind,
        text,
        ControlSize::Md,
        disabled,
    )
}

/// Varian icon button (semantik bersama semua style).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconButtonVariant {
    Standard,
    Filled,
    Tonal,
    Outlined,
}

/// Icon button style aktif 24x24 ikon 14 radius 4 transparan;
/// `selected` untuk toggle.
pub fn icon_button_variant(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    variant: IconButtonVariant,
    selected: bool,
) -> Stateful<Div> {
    icon_button_sized(
        theme,
        id,
        icon_kind,
        variant,
        selected,
        ControlSize::Md,
        false,
    )
}

/// Icon button dengan ukuran (24/22/20) + disabled eksplisit.
#[allow(clippy::too_many_arguments)]
pub fn icon_button_sized(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    variant: IconButtonVariant,
    selected: bool,
    size: ControlSize,
    disabled: bool,
) -> Stateful<Div> {
    theme.style().icon_button_sized(
        theme,
        id.into(),
        icon_kind,
        variant,
        selected,
        size,
        disabled,
    )
}

/// Icon button standar dengan state disabled.
pub fn icon_button_disabled(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    disabled: bool,
) -> Stateful<Div> {
    icon_button_sized(
        theme,
        id,
        icon_kind,
        IconButtonVariant::Standard,
        false,
        ControlSize::Md,
        disabled,
    )
}

/// Icon button standar (paling umum: tutup, hapus, tambah).
pub fn icon_button(theme: &Theme, id: impl Into<ElementId>, icon_kind: Icon) -> Stateful<Div> {
    icon_button_variant(theme, id, icon_kind, IconButtonVariant::Standard, false)
}

/// Tombol aksi utama (Kirim/Hubungkan/Panggil) style aktif:
/// tinggi 32, primary-container, ikon 16 + label 12.
pub fn extended_fab(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    extended_fab_disabled(theme, id, icon_kind, text, false)
}

/// Extended FAB dengan state disabled (mis. saat mengirim).
pub fn extended_fab_disabled(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
    disabled: bool,
) -> Stateful<Div> {
    theme
        .style()
        .fab_disabled(theme, id.into(), icon_kind, text.into(), disabled)
}

/// Filter chip style aktif h24: terpilih flat surface0 +
/// ikon check 12.
pub fn filter_chip(
    theme: &Theme,
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    filter_chip_disabled(theme, id, text, selected, false)
}

/// Filter chip dengan state disabled.
pub fn filter_chip_disabled(
    theme: &Theme,
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    selected: bool,
    disabled: bool,
) -> Stateful<Div> {
    theme.style().chip_sized(
        theme,
        id.into(),
        None,
        text.into(),
        selected,
        ControlSize::Md,
        disabled,
    )
}

/// Assist chip style aktif: ikon + label, tanpa state terpilih.
pub fn assist_chip(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    assist_chip_disabled(theme, id, icon_kind, text, false)
}

/// Assist chip dengan state disabled.
pub fn assist_chip_disabled(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
    disabled: bool,
) -> Stateful<Div> {
    theme.style().chip_sized(
        theme,
        id.into(),
        Some(icon_kind),
        text.into(),
        false,
        ControlSize::Md,
        disabled,
    )
}

/// Chip dengan ukuran + disabled eksplisit.
#[allow(clippy::too_many_arguments)]
pub fn chip_sized(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
    selected: bool,
    size: ControlSize,
    disabled: bool,
) -> Stateful<Div> {
    theme.style().chip_sized(
        theme,
        id.into(),
        icon_kind,
        text.into(),
        selected,
        size,
        disabled,
    )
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
#[allow(clippy::struct_excessive_bools)] // spec presentasional
pub struct TextField<'a> {
    pub label: &'a str,
    pub value: &'a str,
    pub active: bool,
    pub mono: bool,
    pub supporting: Option<&'a str>,
    pub leading: Option<Icon>,
    pub error: bool,
    /// Baris tunggal rapat (h24; baku h30) tanpa
    /// label/supporting; label jadi placeholder saat nilai
    /// kosong (URL bar, pencarian).
    pub compact: bool,
    /// Disabled: redup, tanpa kursor teks/Tab, kursor teks dan
    /// seleksi tidak digambar. Handler pemanggil wajib
    /// memeriksa kondisi yang sama.
    pub disabled: bool,
    /// Placeholder eksplisit saat nilai kosong (warna
    /// `theme.placeholder`, #aaa @ 60% di default). Tanpa ini
    /// field compact memakai label sebagai placeholder.
    pub placeholder: Option<&'a str>,
    /// Multiline mengisi panel (`flex_1`, tanpa cap tinggi)
    /// alih-alih kotak tetap min116/max260.
    pub fill: bool,
    /// Area teks multibaris (Body/Script/Headers/Vars): tidak
    /// memotong baris dengan ellipsis dan menyediakan scroll vertikal.
    pub multiline: bool,
    /// Nama variabel yang dikenal (tab Vars/env/global): bila
    /// `Some`, `{{variabel}}` di nilai field ter-highlight
    /// hijau (ter-resolve) / merah (belum terdefinisi).
    pub known_vars: Option<&'a [String]>,
    /// Rentang seleksi byte di `value` (field aktif): digambar
    /// sebagai highlight latar aksen, per baris untuk multibaris.
    pub selection: Option<Range<usize>>,
    /// Posisi kursor byte di `value` (field aktif): digambar
    /// sebagai bar kursor di atas teks (bukan penanda `▏`).
    pub caret: Option<usize>,
    /// Sel bounds area teks: renderer mencatat bounds persis
    /// area nilai tiap frame agar pemanggil bisa memetakan
    /// titik mouse ke offset char (klik/seret seleksi).
    pub text_bounds: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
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
            compact: false,
            disabled: false,
            placeholder: None,
            fill: false,
            multiline: false,
            known_vars: None,
            selection: None,
            caret: None,
            text_bounds: None,
        }
    }

    /// Pasang seleksi + kursor dari model edit teks (field aktif).
    pub fn set_cursor(&mut self, cursor: &crate::textedit::TextCursor) {
        self.selection = cursor.selection().map(|(start, end)| start..end);
        self.caret = Some(cursor.caret);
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
    m3_tab_disabled(theme, id, icon_kind, text, selected, false)
}

/// Tab/sub-tab dengan state disabled. Default style =
/// filled chip rapat h28 (aktif flat surface0, teks 12/400).
pub fn m3_tab_disabled(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
    selected: bool,
    disabled: bool,
) -> Stateful<Div> {
    theme
        .style()
        .tab_disabled(theme, id.into(), icon_kind, text.into(), selected, disabled)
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
    navigation_drawer_item_disabled(theme, id, icon_kind, text, active, false)
}

/// Item drawer (baris h32) dengan state disabled.
pub fn navigation_drawer_item_disabled(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    text: impl Into<SharedString>,
    active: bool,
    disabled: bool,
) -> Stateful<Div> {
    theme.style().nav_item_disabled(
        theme,
        id.into(),
        NavPlacement::Drawer,
        icon_kind,
        text.into(),
        active,
        disabled,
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

/// Switch rapat 36x20 thumb 12 radius penuh (kotak hanya di
/// style bersudut keras), thumb sama besar di kedua state
/// (tanpa lompatan layout), tanpa ikon check.
pub fn switch(theme: &Theme, id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    switch_disabled(theme, id, on, false)
}

/// Switch dengan state disabled.
pub fn switch_disabled(
    theme: &Theme,
    id: impl Into<ElementId>,
    on: bool,
    disabled: bool,
) -> Stateful<Div> {
    let tokens = theme.tokens();
    let density = tokens.density;
    let track = if on {
        theme.primary
    } else {
        theme.surface_container_highest
    };
    let thumb_color = if on {
        theme.on_primary
    } else {
        theme.on_surface_variant
    };
    let radius = if tokens.radius_chip == 0. { 0. } else { 999. };
    let thumb = div()
        .flex_none()
        .size(px(density.switch_thumb))
        .rounded(px(radius))
        .bg(thumb_color);
    let hover = mix(track, theme.on_surface, state_layer::HOVER);
    let pressed = mix(track, theme.on_surface, state_layer::PRESSED);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .flex_none()
        .w(px(density.switch_w))
        .h(px(density.switch_h))
        .px(px(3.))
        .rounded(px(radius))
        .bg(track)
        .child(thumb);
    if !disabled {
        element = element
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed));
    }
    element = focusable(element, theme, track, theme.on_surface, disabled);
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
    } else if on {
        element = bordered(
            element,
            1.,
            gpui::Rgba {
                r: 0.,
                g: 0.,
                b: 0.,
                a: 0.,
            },
        );
    }
    element
}

/// Checkbox 14px radius 2 border #555 (default);
/// tercentang = primary + ikon check 11.
pub fn checkbox(theme: &Theme, id: impl Into<ElementId>, checked: bool) -> Stateful<Div> {
    checkbox_disabled(theme, id, checked, false)
}

/// Checkbox dengan state disabled.
pub fn checkbox_disabled(
    theme: &Theme,
    id: impl Into<ElementId>,
    checked: bool,
    disabled: bool,
) -> Stateful<Div> {
    let tokens = theme.tokens();
    let radius = if tokens.radius_field == 0. { 0. } else { 2. };
    let base_bg = if checked {
        theme.primary
    } else {
        gpui::Rgba {
            r: 0.,
            g: 0.,
            b: 0.,
            a: 0.,
        }
    };
    let hover = if checked {
        mix(theme.primary, theme.on_primary, state_layer::HOVER)
    } else {
        theme.row_hover_bg
    };
    let pressed = mix(base_bg, theme.primary, state_layer::PRESSED);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .size(px(tokens.density.checkbox))
        .rounded(px(radius))
        .bg(base_bg);
    if !disabled {
        element = element
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed));
    }
    element = focusable(element, theme, base_bg, theme.primary, disabled);
    if checked {
        let checked = element.child(icon(Icon::Check, px(11.), theme.on_primary));
        if tokens.border_width >= 3. {
            bordered(checked, 3., theme.outline)
        } else {
            bordered(
                checked,
                1.,
                gpui::Rgba {
                    r: 0.,
                    g: 0.,
                    b: 0.,
                    a: 0.,
                },
            )
        }
    } else {
        bordered(element, tokens.border_width.max(1.), theme.outline)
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

/// Badge kecil (error) untuk hitungan/status: h16, font 11.
pub fn badge(theme: &Theme, text: impl Into<SharedString>) -> Div {
    badge_tone(theme, text, theme.error, theme.on_error)
}

/// Badge netral (flag Secure/HttpOnly, hitungan biasa):
/// surface0 + teks sekunder, bukan merah error.
pub fn badge_neutral(theme: &Theme, text: impl Into<SharedString>) -> Div {
    badge_tone(theme, text, theme.row_selected_bg, theme.text_secondary)
}

fn badge_tone(theme: &Theme, text: impl Into<SharedString>, bg: Rgba, fg: Rgba) -> Div {
    let tokens = theme.tokens();
    let text: SharedString = text.into();
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .min_w(px(16.))
        .h(px(tokens.density.badge_h))
        .px(space::XS)
        .rounded(px(tokens.radius_chip.min(4.)))
        .bg(bg)
        .child(small_label(theme, &text, fg))
}

/// Label method HTTP teks polos ala Bruno: lebar 52, font
/// 11/600 uppercase, warna pastel method, tanpa latar chip —
/// baris tree tidak lagi mewarisi tinggi chip.
pub fn method_label(theme: &Theme, method: &str) -> Div {
    div()
        .flex_none()
        .w(px(52.))
        .truncate()
        .text_size(theme.text(typography::LABEL_SMALL))
        .line_height(theme.line(typography::LABEL_SMALL))
        .font_weight(typography::WEIGHT_EMPHASIS)
        .font_family(theme.tokens().label_font())
        .text_color(theme.method_color(method))
        .child(SharedString::from(method.to_uppercase()))
}

/// Label method ringkas (9px mono) untuk baris sangat padat.
pub fn method_label_compact(theme: &Theme, method: &str) -> Div {
    div()
        .flex_none()
        .truncate()
        .px(space::XS)
        .text_size(px(9. * theme.scale))
        .line_height(px(12. * theme.scale))
        .font_weight(typography::WEIGHT_EMPHASIS)
        .font_family(font::MONO)
        .text_color(theme.method_color(method))
        .child(SharedString::from(method.to_uppercase()))
}

/// Teks body token (13/400) satu panggilan — pengganti
/// `text_sm()` tailwind yang mengabaikan zoom/font settings.
pub fn body_text(theme: &Theme, text: impl Into<SharedString>, color: Rgba) -> Div {
    div()
        .text_size(theme.text(typography::BODY_MEDIUM))
        .line_height(theme.line(typography::BODY_MEDIUM))
        .font_family(theme.tokens().label_font())
        .text_color(color)
        .child(text.into())
}

/// Teks label token (12/500) satu panggilan.
pub fn label_text(theme: &Theme, text: impl Into<SharedString>, color: Rgba) -> Div {
    div()
        .text_size(theme.text(typography::LABEL_LARGE))
        .line_height(theme.line(typography::LABEL_LARGE))
        .font_weight(typography::WEIGHT_LABEL)
        .font_family(theme.tokens().label_font())
        .text_color(color)
        .child(text.into())
}

/// Titik badge (indikator dirty/aktif tanpa angka).
pub fn dot_badge(color: Rgba) -> Div {
    div().size(px(8.)).rounded(px(999.)).bg(color)
}

/// Judul seksi bersama: ikon primary + label title-small style.
pub fn section_title(theme: &Theme, icon_kind: Icon, text: &str) -> Div {
    let tokens = theme.tokens();
    div()
        .flex()
        .items_center()
        .gap(space::SM)
        .child(icon(icon_kind, icon_size::MEDIUM, theme.primary))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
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
        .justify_center()
        .flex_1()
        .min_h_0()
        .w_full()
        .gap(space::SM)
        .px(space::LG)
        .py(space::LG)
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
                .max_w(px(420.))
                .text_center()
                .text_size(theme.text(typography::BODY_SMALL))
                .line_height(theme.line(typography::BODY_SMALL))
                .text_color(theme.on_surface_variant)
                .child(SharedString::from(detail.to_string())),
        )
}

/// Keadaan kosong ringkas untuk drawer/panel sempit: tidak
/// meregang, padding kecil.
pub fn empty_state_compact(theme: &Theme, icon_kind: Icon, title: &str, detail: &str) -> Div {
    let tokens = theme.tokens();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(space::XS)
        .w_full()
        .px(space::MD)
        .py(space::SM)
        .rounded(px(tokens.radius_card))
        .bg(theme.surface_container_low)
        .child(icon(icon_kind, icon_size::MEDIUM, theme.on_surface_variant))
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
                .text_center()
                .text_size(theme.text(typography::BODY_SMALL))
                .line_height(theme.line(typography::BODY_SMALL))
                .text_color(theme.on_surface_variant)
                .child(SharedString::from(detail.to_string())),
        )
}

/// Keadaan memuat bersama: tiga titik berdenyut bergantian
/// (animasi GPUI `with_animation`, fase digeser per titik) +
/// label. Menghormati reduce-motion bawaan GPUI.
pub fn loading_state(theme: &Theme, label: &str) -> Div {
    let dot = |id: &'static str, color: Rgba, phase: f32| {
        dot_badge(color).with_animation(
            id,
            Animation::new(Duration::from_millis(motion::PULSE_MS)).repeat_synced(),
            move |element, value| {
                let wave = ((value + phase) % 1.0 * std::f32::consts::TAU).sin();
                element.opacity(0.55 + 0.45 * wave)
            },
        )
    };
    div()
        .flex()
        .items_center()
        .gap(space::SM)
        .px(space::MD)
        .py(space::SM)
        .child(dot("loading-dot-1", theme.primary, 0.0))
        .child(dot("loading-dot-2", theme.secondary, 0.33))
        .child(dot("loading-dot-3", theme.tertiary, 0.66))
        .child(
            div()
                .text_size(theme.text(typography::BODY_MEDIUM))
                .line_height(theme.line(typography::BODY_MEDIUM))
                .text_color(theme.on_surface_variant)
                .child(SharedString::from(label.to_string())),
        )
}

/// Banner error bersama dengan aksi coba lagi opsional;
/// pemanggil memasang handler klik pada seluruh banner bila
/// `retry` ada (banner lalu masuk urutan Tab + focus ring).
pub fn error_banner(
    theme: &Theme,
    id: impl Into<ElementId>,
    message: &str,
    retry: bool,
) -> Stateful<Div> {
    let tokens = theme.tokens();
    let bg = theme.error_container;
    let hover = mix(theme.bg, theme.error, 0.22);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .gap(space::SM)
        .px(space::MD)
        .py(space::SM)
        .rounded(px(tokens.radius_card))
        .bg(bg)
        .child(icon(
            Icon::Alert,
            icon_size::MEDIUM,
            theme.on_error_container,
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_size(theme.text(typography::BODY_SMALL))
                .line_height(theme.line(typography::BODY_SMALL))
                .text_color(theme.on_error_container)
                .child(SharedString::from(message.to_string())),
        );
    if retry {
        element = element
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(small_label(theme, "Coba lagi", theme.on_error_container));
        element = focusable(element, theme, bg, theme.error, false);
        element = bordered(
            element,
            1.,
            gpui::Rgba {
                r: 0.,
                g: 0.,
                b: 0.,
                a: 0.,
            },
        );
    }
    element
}

/// Pegangan splitter panel (drag oleh shell): garis terlihat
/// 1px di tengah area tangkap 8px, hover menebalkan warna
/// (bukan blok 8px), kursor resize.
pub fn splitter(theme: &Theme, id: impl Into<ElementId>, vertical: bool) -> Stateful<Div> {
    let line = theme.outline_variant;
    let hover = theme.border;
    let inner = if vertical {
        div()
            .w(px(1.))
            .h_full()
            .bg(line)
            .group_hover("nyawit-splitter", move |s| s.bg(hover))
    } else {
        div()
            .h(px(1.))
            .w_full()
            .bg(line)
            .group_hover("nyawit-splitter", move |s| s.bg(hover))
    };
    let element = div()
        .id(id)
        .group("nyawit-splitter")
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .child(inner);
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
        // Tooltip gelap rapat ala Bruno: mantle + border #333,
        // pad 4/8, font 11. Style terang memakai inverse.
        let is_light = (self.theme.bg.r + self.theme.bg.g + self.theme.bg.b) > 1.5;
        let (bg, fg, border) = if is_light {
            (
                self.theme.inverse_surface,
                self.theme.inverse_on_surface,
                self.theme.inverse_surface,
            )
        } else {
            (
                self.theme.mantle,
                self.theme.text,
                self.theme.outline_variant,
            )
        };
        bordered(
            div()
                .max_w(px(320.))
                .px(space::SM)
                .py(space::XS)
                .rounded(px(tokens.radius_chip.min(4.)))
                .bg(bg)
                .text_size(self.theme.text(typography::LABEL_SMALL))
                .line_height(self.theme.line(typography::LABEL_SMALL))
                .font_family(tokens.label_font())
                .text_color(fg)
                .child(self.text.clone()),
            1.,
            border,
        )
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

/// Icon button + tooltip dengan ukuran + disabled eksplisit.
pub fn icon_button_tooltip_sized(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Icon,
    tooltip: impl Into<SharedString>,
    size: ControlSize,
    disabled: bool,
) -> Stateful<Div> {
    with_tooltip(
        icon_button_sized(
            theme,
            id,
            icon_kind,
            IconButtonVariant::Standard,
            false,
            size,
            disabled,
        ),
        theme,
        tooltip,
    )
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

/// Kontainer scroll yang MENGISI sisa pane (`flex_1` + `min_h_0`),
/// tanpa cap tinggi tetap: log/daftar panjang memakai seluruh
/// tinggi jendela, bukan berhenti di angka px. Induk wajib
/// kolom flex setinggi pane (`h_full`/`min_h_0`).
pub fn scroll_fill(id: impl Into<ElementId>, child: Div) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .min_h_0()
        .w_full()
        .min_w_0()
        .overflow_y_scroll()
        .child(child)
}

// ---------------------------------------------------------------------
// Overlay dropdown/popover: menu TIDAK BOLEH menggeser layout.
// ---------------------------------------------------------------------
//
// Cara kerja (GPUI 0.3): `deferred(...)` menunda paint anaknya ke
// lapisan overlay sesudah semua leluhur, dan `anchored()` memberi
// posisi absolut yang menghindari tepi jendela (snap margin 8px,
// atau pindah sisi bila tidak muat). Karena posisinya absolut,
// membuka/menutup menu tidak pernah me-reflow konten di bawahnya.
//
// Pola pakai dropdown (bounds trigger ditangkap saat prepaint,
// disimpan di state view, lalu menu ditempelkan ke bounds itu):
//
// ```ignore
// // di state view: menu_bounds: Option<Bounds<Pixels>>, menu_open: bool
// div()
//     .on_children_prepainted(cx.listener(|view, bounds, _, _| {
//         view.menu_bounds = bounds.first().copied();
//     }))
//     .child(select_trigger(theme, "env", "Environment", value, open)
//         .on_mouse_down(MouseButton::Left, cx.listener(|view, _, _, cx| {
//             view.menu_open = !view.menu_open;
//             cx.notify();
//         })))
//     .when(open, |el| el.child(overlay_menu(
//         view.menu_bounds.unwrap_or_default(),
//         OverlayPlacement::BelowStart,
//         menu_panel(theme).child(menu_item(theme, "item-1", Some(Icon::Globe), "Production", true)),
//     )))
// ```
//
// Untuk menu konteks pakai `overlay_menu_at(posisi_mouse, ...)`.
// Klik-di-luar untuk menutup tetap tanggung jawab pemanggil
// (mis. `on_mouse_down_out` pada panel), sama seperti handler lain.

/// Penempatan menu relatif terhadap elemen pemicu (trigger).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OverlayPlacement {
    /// Di bawah trigger, tepi kiri sejajar (dropdown baku).
    BelowStart,
    /// Di bawah trigger, tepi kanan sejajar (menu toolbar kanan).
    BelowEnd,
    /// Di bawah trigger, tengah sejajar.
    BelowCenter,
    /// Di atas trigger, tepi kiri sejajar.
    AboveStart,
    /// Di atas trigger, tepi kanan sejajar.
    AboveEnd,
    /// Di kanan trigger, tepi atas sejajar (submenu).
    RightStart,
    /// Di kiri trigger, tepi atas sejajar (submenu terbalik).
    LeftStart,
}

impl OverlayPlacement {
    /// (sudut trigger, sudut menu, offset baku) untuk penempatan ini.
    /// Jarak baku 6px dari trigger.
    pub fn corners(self) -> (Anchor, Anchor, Point<Pixels>) {
        match self {
            OverlayPlacement::BelowStart => {
                (Anchor::BottomLeft, Anchor::TopLeft, point(px(0.), px(6.)))
            }
            OverlayPlacement::BelowEnd => {
                (Anchor::BottomRight, Anchor::TopRight, point(px(0.), px(6.)))
            }
            OverlayPlacement::BelowCenter => (
                Anchor::BottomCenter,
                Anchor::TopCenter,
                point(px(0.), px(6.)),
            ),
            OverlayPlacement::AboveStart => {
                (Anchor::TopLeft, Anchor::BottomLeft, point(px(0.), px(-6.)))
            }
            OverlayPlacement::AboveEnd => (
                Anchor::TopRight,
                Anchor::BottomRight,
                point(px(0.), px(-6.)),
            ),
            OverlayPlacement::RightStart => {
                (Anchor::TopRight, Anchor::TopLeft, point(px(6.), px(0.)))
            }
            OverlayPlacement::LeftStart => {
                (Anchor::TopLeft, Anchor::TopRight, point(px(-6.), px(0.)))
            }
        }
    }
}

/// Menu overlay ditempelkan ke bounds trigger. Render di lapisan
/// `deferred` (prioritas 1, di atas konten biasa), posisi absolut
/// via `anchored().attach(...)`: bila tidak muat di sisi yang
/// diminta, GPUI memindahkannya ke sisi berlawanan trigger
/// (dropdown di dasar jendela membuka ke atas), lalu menggesernya
/// masuk jendela dengan margin 8px. Layout tidak pernah bergeser.
pub fn overlay_menu(
    target: Bounds<Pixels>,
    placement: OverlayPlacement,
    content: impl IntoElement,
) -> Deferred {
    let (corner, anchor, offset) = placement.corners();
    overlay_menu_with_offset(target, corner, anchor, offset, content)
}

/// Seperti `overlay_menu`, tetapi sudut + offset ditentukan bebas
/// oleh pemanggil (mis. jarak lebih besar atau sejajar khusus).
pub fn overlay_menu_with_offset(
    target: Bounds<Pixels>,
    corner: Anchor,
    anchor: Anchor,
    offset: Point<Pixels>,
    content: impl IntoElement,
) -> Deferred {
    deferred(
        anchored()
            .attach(target, corner)
            .anchor(anchor)
            .offset(offset)
            .snap_to_window_with_margin(px(8.))
            .child(content),
    )
    .with_priority(1)
}

/// Menu overlay pada titik bebas (menu konteks dari posisi mouse).
/// `anchor` adalah sudut menu yang menempel pada titik itu;
/// menu berpindah sudut bila akan keluar jendela.
pub fn overlay_menu_at(
    position: Point<Pixels>,
    anchor: Anchor,
    content: impl IntoElement,
) -> Deferred {
    deferred(
        anchored()
            .position(position)
            .anchor(anchor)
            .snap_to_window_with_margin(px(8.))
            .child(content),
    )
    .with_priority(1)
}

/// Menu overlay di tempat (tanpa bounds trigger): taruh sebagai
/// anak `div().relative()` yang membungkus trigger saja. Titik
/// acuan adalah sudut kiri-atas pembungkus, jadi `offset` harus
/// menyertakan tinggi trigger untuk penempatan di bawahnya
/// (mis. trigger 28px: `point(px(0.), px(34.))`, anchor
/// `Anchor::TopLeft`). Hanya sejajar-kiri yang masuk akal di sini;
/// untuk sejajar-kanan pakai `overlay_menu` dengan bounds.
pub fn overlay_in_place(
    anchor: Anchor,
    offset: Point<Pixels>,
    content: impl IntoElement,
) -> Deferred {
    deferred(
        anchored()
            .anchor(anchor)
            .offset(offset)
            .snap_to_window_with_margin(px(8.))
            .child(content),
    )
    .with_priority(1)
}

/// Permukaan panel menu/popover style aktif: pad 4, radius
/// kartu, lebar minimum 220 dan maksimum 360, tinggi maksimum
/// 420. Default style: bg mantle #222224 + border #333 +
/// TANPA shadow (dropdown flat ala Bruno); style lain
/// mempertahankan bahasa shadow-nya. `occlude` agar klik
/// tidak tembus ke konten di bawah.
pub fn menu_panel(theme: &Theme) -> Div {
    menu_panel_inner(theme, Some(220.), Some(360.), Some(420.), false)
}

/// Panel menu dengan ukuran eksplisit pemanggil: `max_w`/
/// `max_h` `None` = tanpa clamp (dialog/palette lebar tidak
/// lagi diam-diam terpotong ke 360x420).
pub fn menu_panel_sized(
    theme: &Theme,
    min_w: Option<f32>,
    max_w: Option<f32>,
    max_h: Option<f32>,
) -> Div {
    menu_panel_inner(theme, min_w, max_w, max_h, false)
}

/// Panel dialog selebar `width` persis (tanpa clamp maksimum,
/// tanpa cap tinggi), shadow level 2 — untuk palette,
/// changelog, notifikasi, dan dialog lain yang meminta lebar
/// sendiri.
pub fn dialog_panel(theme: &Theme, width: f32) -> Div {
    menu_panel_inner(theme, Some(width), None, None, true).w(px(width))
}

fn menu_panel_inner(
    theme: &Theme,
    min_w: Option<f32>,
    max_w: Option<f32>,
    max_h: Option<f32>,
    dialog: bool,
) -> Div {
    let tokens = theme.tokens();
    let is_default = tokens.palette.style_id == crate::style::StyleId::Material3;
    let mut element = div()
        .flex()
        .flex_col()
        .gap_0()
        .p(space::XS)
        .overflow_hidden()
        .rounded(px(tokens.radius_card))
        .bg(if is_default {
            theme.mantle
        } else {
            theme.surface_container_high
        })
        .occlude();
    if let Some(min_w) = min_w {
        element = element.min_w(px(min_w));
    }
    if let Some(max_w) = max_w {
        element = element.max_w(px(max_w));
    }
    if let Some(max_h) = max_h {
        element = element.max_h(px(max_h));
    }
    if dialog || !is_default {
        element = apply_shadow(element, &tokens, theme, 2);
    }
    let border = if tokens.border_width >= 3. {
        theme.outline
    } else {
        theme.outline_variant
    };
    bordered(element, tokens.border_width.max(1.), border)
}

/// Baris item menu h28 font 12 ikon 14: ikon opsional + label
/// truncate + centang bila terpilih. Terpilih = flat
/// surface0, hover = satu langkah lebih terang; `danger`
/// mewarnai teks/ikon error (aksi hapus).
pub fn menu_item(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    menu_item_tone(theme, id, icon_kind, text, selected, false, false)
}

/// Item menu dengan state disabled.
pub fn menu_item_disabled(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
    selected: bool,
    disabled: bool,
) -> Stateful<Div> {
    menu_item_tone(theme, id, icon_kind, text, selected, false, disabled)
}

/// Varian `menu_item` dengan nada bahaya untuk aksi destruktif.
pub fn menu_item_danger(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    menu_item_tone(theme, id, icon_kind, text, false, true, false)
}

fn menu_item_tone(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
    selected: bool,
    danger: bool,
    disabled: bool,
) -> Stateful<Div> {
    let tokens = theme.tokens();
    let text: SharedString = text.into();
    let fg = if danger { theme.error } else { theme.text };
    let bg = if selected {
        theme.row_selected_bg
    } else {
        gpui::Rgba {
            r: 0.,
            g: 0.,
            b: 0.,
            a: 0.,
        }
    };
    let hover = if selected {
        mix(bg, fg, state_layer::HOVER)
    } else {
        theme.row_selected_bg
    };
    let pressed = mix(theme.row_selected_bg, fg, state_layer::PRESSED);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .gap(space::SM)
        .h(px(tokens.density.menu_item_h))
        .px(px(10.))
        .rounded(px((tokens.radius_card - 2.).max(2.)))
        .bg(bg);
    if !disabled {
        element = element
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed));
    }
    element = focusable(element, theme, bg, fg, disabled);
    element = bordered(
        element,
        1.,
        gpui::Rgba {
            r: 0.,
            g: 0.,
            b: 0.,
            a: 0.,
        },
    );
    if let Some(icon_kind) = icon_kind {
        element = element.child(icon(
            icon_kind,
            icon_size::SMALL,
            if danger { fg } else { theme.on_surface_variant },
        ));
    }
    element = element.child(
        div()
            .flex_1()
            .min_w(px(0.))
            .truncate()
            .text_size(theme.text(typography::BODY_SMALL))
            .line_height(theme.line(typography::BODY_SMALL))
            .font_family(tokens.label_font())
            .text_color(fg)
            .child(SharedString::from(tokens.transform_label(&text))),
    );
    if selected {
        element = element.child(icon(Icon::Check, icon_size::SMALL, fg));
    }
    element
}

/// Garis pemisah antar-grup item menu (margin vertikal 4px).
pub fn menu_separator(theme: &Theme) -> Div {
    div().py(space::XS).child(divider(theme))
}

/// Pemicu dropdown/select rapat h30: label kecil + nilai
/// 12px sebaris + chevron 14 (berbalik saat terbuka), px8,
/// radius field, border #444; terbuka = border primary 1px
/// (lebar tidak tumbuh). Pasangan baku `overlay_menu`.
pub fn select_trigger(
    theme: &Theme,
    id: impl Into<ElementId>,
    label: &str,
    value: impl Into<SharedString>,
    open: bool,
) -> Stateful<Div> {
    select_trigger_disabled(theme, id, label, value, open, false)
}

/// Select trigger dengan state disabled.
pub fn select_trigger_disabled(
    theme: &Theme,
    id: impl Into<ElementId>,
    label: &str,
    value: impl Into<SharedString>,
    open: bool,
    disabled: bool,
) -> Stateful<Div> {
    let tokens = theme.tokens();
    let value: SharedString = value.into();
    let bg = gpui::Rgba {
        r: 0.,
        g: 0.,
        b: 0.,
        a: 0.,
    };
    let hover = theme.row_hover_bg;
    let pressed = mix(theme.row_hover_bg, theme.on_surface, state_layer::PRESSED);
    let border_color = if open { theme.primary } else { theme.border };
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .gap(space::SM)
        .h(px(tokens.density.field_h))
        .px(space::SM)
        .rounded(px(tokens.radius_field))
        .bg(bg)
        .child(small_label(theme, label, theme.on_surface_variant))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(theme.text(typography::BODY_SMALL))
                .line_height(theme.line(typography::BODY_SMALL))
                .font_family(tokens.label_font())
                .text_color(theme.on_surface)
                .child(value),
        )
        .child(icon(
            if open {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            },
            icon_size::SMALL,
            if open {
                theme.primary
            } else {
                theme.on_surface_variant
            },
        ));
    if !disabled {
        element = element
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed));
    }
    element = focusable(element, theme, bg, theme.on_surface, disabled);
    bordered(element, tokens.border_width.max(1.), border_color)
}

/// Stepper rapat: tombol kurang/lebih 24px + nilai tengah
/// min-w 48 font 12, satu grup border radius field h30.
/// Handler dipasang di sini karena pemanggil tidak bisa
/// menempelkan dua handler ke anak elemen yang sudah jadi;
/// `cx.listener(...)` cocok dengan tanda tangan ini.
pub fn stepper(
    theme: &Theme,
    id: impl Into<ElementId>,
    value: impl Into<SharedString>,
    on_decrement: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_increment: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Div {
    stepper_with_state(theme, id, value, false, false, on_decrement, on_increment)
}

/// Stepper dengan state disabled per sisi (mis. di batas
/// min/maks nilai).
#[allow(clippy::too_many_arguments)]
pub fn stepper_with_state(
    theme: &Theme,
    id: impl Into<ElementId>,
    value: impl Into<SharedString>,
    decrement_disabled: bool,
    increment_disabled: bool,
    on_decrement: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_increment: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Div {
    let tokens = theme.tokens();
    let id: ElementId = id.into();
    let decrement = icon_button_sized(
        theme,
        (id.clone(), "dec"),
        Icon::ChevronLeft,
        IconButtonVariant::Standard,
        false,
        ControlSize::Md,
        decrement_disabled,
    )
    .on_click(on_decrement);
    let increment = icon_button_sized(
        theme,
        (id, "inc"),
        Icon::ChevronRight,
        IconButtonVariant::Standard,
        false,
        ControlSize::Md,
        increment_disabled,
    )
    .on_click(on_increment);
    bordered(
        div()
            .flex()
            .items_center()
            .gap_0()
            .h(px(tokens.density.field_h))
            .px(space::XS)
            .rounded(px(tokens.radius_field))
            .child(decrement)
            .child(
                div()
                    .min_w(px(48.))
                    .text_center()
                    .truncate()
                    .text_size(theme.text(typography::BODY_SMALL))
                    .line_height(theme.line(typography::BODY_SMALL))
                    .font_family(tokens.label_font())
                    .text_color(theme.on_surface)
                    .child(value.into()),
            )
            .child(increment),
        tokens.border_width.max(1.),
        theme.border,
    )
}

/// Animasi masuk panel overlay/kartu: memudar + meluncur naik
/// 6px selama 160ms ease-out. `id` harus stabil selama panel
/// terbuka agar animasi tidak mengulang tiap render; animasi
/// berjalan sekali saat elemen pertama muncul.
pub fn fade_slide_in(id: impl Into<ElementId>, element: Div) -> AnimationElement<Div> {
    element.with_animation(
        id,
        Animation::new(Duration::from_millis(motion::ENTER_MS)).with_easing(ease_out_quint()),
        // Geser lewat `top` relatif (bukan margin) agar ukuran
        // terukur anchored tidak berubah selama animasi.
        |element, value| {
            let value = value.clamp(0.0, 1.0);
            element
                .relative()
                .top(px(6. * (1.0 - value)))
                .opacity(value)
        },
    )
}

// ---------------------------------------------------------------------
// Responsif: breakpoint lebar jendela.
// ---------------------------------------------------------------------

/// Kelas lebar jendela untuk layout responsif. Batas mengikuti
/// kebutuhan aplikasi API client: di bawah 900px sidebar +
/// editor + response tidak muat berdampingan (Compact), di
/// bawah 1280px panel response menyempit (Medium), selebihnya
/// leluasa (Expanded).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Breakpoint {
    Compact,
    Medium,
    Expanded,
}

impl Breakpoint {
    pub const COMPACT_MAX: f32 = 900.;
    pub const MEDIUM_MAX: f32 = 1280.;

    pub fn from_width(width: Pixels) -> Self {
        let width = f32::from(width);
        if width < Self::COMPACT_MAX {
            Breakpoint::Compact
        } else if width < Self::MEDIUM_MAX {
            Breakpoint::Medium
        } else {
            Breakpoint::Expanded
        }
    }

    /// Breakpoint jendela saat ini (panggil di `render`).
    pub fn from_window(window: &Window) -> Self {
        Self::from_width(window.viewport_size().width)
    }

    pub fn is_compact(self) -> bool {
        self == Breakpoint::Compact
    }

    pub fn is_expanded(self) -> bool {
        self == Breakpoint::Expanded
    }

    /// Benar bila kelas ini sekurang-kurangnya `other`
    /// (Compact < Medium < Expanded).
    pub fn at_least(self, other: Breakpoint) -> bool {
        self >= other
    }

    /// Pilih nilai per kelas: `bp.pick(rail, drawer_sempit, drawer)`.
    pub fn pick<T>(self, compact: T, medium: T, expanded: T) -> T {
        match self {
            Breakpoint::Compact => compact,
            Breakpoint::Medium => medium,
            Breakpoint::Expanded => expanded,
        }
    }

    /// Gutter/padding tepi konten per kelas (ritme 4px).
    pub fn gutter(self) -> Pixels {
        px(self.pick(12., 16., 24.))
    }

    /// Lebar sidebar yang disarankan: rail ikon di Compact,
    /// drawer sempit di Medium, drawer penuh di Expanded.
    pub fn sidebar_width(self) -> Pixels {
        px(self.pick(72., 240., 300.))
    }

    /// Jumlah kolom grid kartu yang muat per kelas.
    pub fn columns(self) -> usize {
        self.pick(1, 2, 3)
    }
}

// ---------------------------------------------------------------------
// Truncate: label satu baris yang tidak pernah mendorong layout.
// ---------------------------------------------------------------------

/// Label satu baris terpotong ellipsis yang menyusut mengikuti
/// ruang flex (`flex_1` + `min_w(0)` + truncate). Taruh di dalam
/// baris flex; teks panjang tidak akan menggeser sibling-nya.
pub fn truncated_label(
    theme: &Theme,
    text: impl Into<SharedString>,
    style: crate::theme::TypeStyle,
    color: Rgba,
) -> Div {
    div()
        .flex_1()
        .min_w(px(0.))
        .truncate()
        .text_size(theme.text(style))
        .line_height(theme.line(style))
        .font_weight(style.weight)
        .text_color(color)
        .child(text.into())
}

/// Potong teks ke `max_chars` karakter (bukan byte) dengan
/// ellipsis satu karakter. Untuk label non-GPUI (judul jendela,
/// log, status bar) yang tidak punya truncate bawaan.
pub fn ellipsis(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_none() {
        head
    } else if max_chars == 1 {
        "…".to_string()
    } else {
        let kept: String = head.chars().take(max_chars - 1).collect();
        format!("{kept}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::StyleId;
    use gpui::{px, Anchor};

    #[test]
    fn breakpoint_boundaries() {
        assert_eq!(Breakpoint::from_width(px(800.)), Breakpoint::Compact);
        assert_eq!(Breakpoint::from_width(px(899.)), Breakpoint::Compact);
        assert_eq!(Breakpoint::from_width(px(900.)), Breakpoint::Medium);
        assert_eq!(Breakpoint::from_width(px(1279.)), Breakpoint::Medium);
        assert_eq!(Breakpoint::from_width(px(1280.)), Breakpoint::Expanded);
        assert!(Breakpoint::Expanded.at_least(Breakpoint::Medium));
        assert!(!Breakpoint::Compact.at_least(Breakpoint::Medium));
        assert_eq!(Breakpoint::Compact.pick("rail", "sempit", "penuh"), "rail");
        assert!(Breakpoint::Compact.gutter() < Breakpoint::Expanded.gutter());
        assert!(Breakpoint::Compact.sidebar_width() < Breakpoint::Expanded.sidebar_width());
    }

    #[test]
    fn overlay_placement_corners() {
        let (corner, anchor, offset) = OverlayPlacement::BelowStart.corners();
        assert_eq!(corner, Anchor::BottomLeft);
        assert_eq!(anchor, Anchor::TopLeft);
        assert_eq!(offset.y, px(6.));
        let (corner, anchor, _) = OverlayPlacement::BelowEnd.corners();
        assert_eq!(corner, Anchor::BottomRight);
        assert_eq!(anchor, Anchor::TopRight);
        let (_, _, offset) = OverlayPlacement::AboveStart.corners();
        assert_eq!(offset.y, px(-6.));
    }

    #[test]
    fn semua_komponen_terbangun_di_semua_style() {
        for id in StyleId::ALL {
            let theme = Theme::for_style(id);
            for disabled in [false, true] {
                let _ = button_sized(
                    &theme,
                    "b",
                    ButtonVariant::Filled,
                    Some(Icon::Send),
                    "Kirim",
                    ControlSize::Sm,
                    disabled,
                );
                let _ = icon_button_disabled(&theme, "i", Icon::Close, disabled);
                let _ = extended_fab_disabled(&theme, "f", Icon::Send, "Kirim", disabled);
                let _ = filter_chip_disabled(&theme, "c", "Filter", true, disabled);
                let _ = m3_tab_disabled(&theme, "t", Some(Icon::Code), "Params", true, disabled);
                let _ = navigation_drawer_item_disabled(
                    &theme,
                    "n",
                    Icon::Folder,
                    "Koleksi",
                    true,
                    disabled,
                );
                let _ = switch_disabled(&theme, "s", true, disabled);
                let _ = checkbox_disabled(&theme, "k", true, disabled);
                let _ = menu_item_disabled(&theme, "m", Some(Icon::Copy), "Salin", true, disabled);
                let _ = select_trigger_disabled(&theme, "sel", "Env", "Prod", true, disabled);
                let mut spec = TextField::new("Nama", "", false);
                spec.disabled = disabled;
                spec.placeholder = Some("cth. Production");
                let _ = outlined_text_field(&theme, "field", &spec);
            }
            let _ = menu_panel(&theme);
            let _ = menu_panel_sized(&theme, Some(220.), None, None);
            let _ = dialog_panel(&theme, 640.);
            let _ = method_label(&theme, "PATCH");
            let _ = badge_neutral(&theme, "Secure");
            let _ = stepper(&theme, "step", "30s", |_, _, _| {}, |_, _, _| {});
            assert_eq!(theme.tokens().density.button_h, 28.);
            assert_eq!(theme.tokens().density.icon_button, 24.);
            assert_eq!(theme.tokens().density.field_h, 30.);
            assert_eq!(theme.tokens().density.menu_item_h, 28.);
        }
    }

    #[test]
    fn ellipsis_truncates_by_char() {
        assert_eq!(ellipsis("halo", 10), "halo");
        assert_eq!(ellipsis("halo dunia", 5), "halo…");
        assert_eq!(ellipsis("halo", 1), "…");
        assert_eq!(ellipsis("halo", 0), "");
        assert_eq!(ellipsis("sawit🌴hutan", 6), "sawit…");
    }
}
