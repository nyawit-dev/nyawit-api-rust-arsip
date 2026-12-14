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

use std::time::Duration;

use gpui::{
    anchored, deferred, div, ease_out_quint, point, prelude::*, px, Anchor, Animation,
    AnimationElement, AnimationExt, Bounds, Deferred, Div, ElementId, Pixels, Point, Rgba,
    SharedString, Stateful, Window,
};

use crate::icons::{icon, icon_size, Icon};
use crate::style::{apply_shadow, bordered, NavPlacement};
use crate::theme::{mix, state_layer, typography, Theme};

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
    let hover = mix(track, theme.on_surface, state_layer::HOVER);
    let pressed = mix(track, theme.on_surface, state_layer::PRESSED);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .flex_none()
        .w(px(52.))
        .h(px(32.))
        .px_1()
        .rounded(px(tokens.radius_chip))
        .bg(track)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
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
    let hover = mix(
        theme.surface_container_low,
        theme.primary,
        state_layer::HOVER + 0.04,
    );
    let element = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .size(px(18.))
        .rounded(px(tokens.radius_field.min(6.)))
        .cursor_pointer()
        .hover(move |s| s.bg(hover));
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
                .flex_1()
                .min_w(px(0.))
                .truncate()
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
                .max_w(px(420.))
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
            Animation::new(Duration::from_millis(900)).repeat_synced(),
            move |element, value| {
                let wave = ((value + phase) % 1.0 * std::f32::consts::TAU).sin();
                element.opacity(0.55 + 0.45 * wave)
            },
        )
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_4()
        .py_3()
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
                .min_w(px(0.))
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
    let hover = mix(theme.outline_variant, theme.primary, 0.45);
    let element = div()
        .id(id)
        .flex_none()
        .bg(theme.outline_variant)
        .hover(move |s| s.bg(hover));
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
/// (mis. trigger 40px: `point(px(0.), px(46.))`, anchor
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

/// Permukaan panel menu/popover style aktif: radius kartu,
/// surface-container-high, shadow level 2, border mengikuti
/// bahasa style, padding rapat 4px, lebar minimum 220px dan
/// tinggi maksimum 420px (isi di dalamnya yang scroll bila
/// perlu). `occlude` agar klik tidak tembus ke konten di bawah.
pub fn menu_panel(theme: &Theme) -> Div {
    let tokens = theme.tokens();
    let mut element = div()
        .flex()
        .flex_col()
        .gap_1()
        .p_1()
        .min_w(px(220.))
        .max_w(px(360.))
        .max_h(px(420.))
        .overflow_hidden()
        .rounded(px(tokens.radius_card))
        .bg(theme.surface_container_high)
        .occlude();
    element = apply_shadow(element, &tokens, theme, 2);
    let border = if tokens.border_width >= 3. {
        theme.outline
    } else {
        theme.outline_variant
    };
    bordered(element, tokens.border_width.max(1.), border)
}

/// Baris item menu: ikon opsional + label truncate + centang
/// pelepah bila terpilih. Hover/pressed memakai state layer M3;
/// `danger` mewarnai teks/ikon error (aksi hapus).
pub fn menu_item(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    menu_item_tone(theme, id, icon_kind, text, selected, false)
}

/// Varian `menu_item` dengan nada bahaya untuk aksi destruktif.
pub fn menu_item_danger(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    menu_item_tone(theme, id, icon_kind, text, false, true)
}

fn menu_item_tone(
    theme: &Theme,
    id: impl Into<ElementId>,
    icon_kind: Option<Icon>,
    text: impl Into<SharedString>,
    selected: bool,
    danger: bool,
) -> Stateful<Div> {
    let tokens = theme.tokens();
    let text: SharedString = text.into();
    let fg = if danger {
        theme.error
    } else if selected {
        theme.on_secondary_container
    } else {
        theme.on_surface
    };
    let bg = if selected {
        theme.secondary_container
    } else {
        theme.surface_container_high
    };
    let hover = mix(bg, fg, state_layer::HOVER);
    let pressed = mix(bg, fg, state_layer::PRESSED + 0.04);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .gap_3()
        .h(px(40.))
        .px_3()
        .rounded(px((tokens.radius_card - 4.).max(2.)))
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .focus(move |s| s.bg(mix(bg, fg, state_layer::FOCUS)));
    if let Some(icon_kind) = icon_kind {
        element = element.child(icon(
            icon_kind,
            icon_size::MEDIUM,
            if danger { fg } else { theme.on_surface_variant },
        ));
    }
    element = element.child(
        div()
            .flex_1()
            .min_w(px(0.))
            .truncate()
            .text_size(theme.text(typography::BODY_MEDIUM))
            .line_height(theme.line(typography::BODY_MEDIUM))
            .font_family(tokens.label_font())
            .text_color(fg)
            .child(SharedString::from(tokens.transform_label(&text))),
    );
    if selected {
        element = element.child(icon(Icon::Check, icon_size::MEDIUM, fg));
    }
    element
}

/// Garis pemisah antar-grup item menu (margin vertikal 4px).
pub fn menu_separator(theme: &Theme) -> Div {
    div().py_1().child(divider(theme))
}

/// Pemicu dropdown/select style aktif: label kecil di atas nilai
/// terpilih + chevron pelepah (berbalik saat terbuka). Pasangan
/// baku `overlay_menu`: klik membuka menu overlay, bukan
/// memperluas layout. Tinggi 56px menyamai text field.
pub fn select_trigger(
    theme: &Theme,
    id: impl Into<ElementId>,
    label: &str,
    value: impl Into<SharedString>,
    open: bool,
) -> Stateful<Div> {
    let tokens = theme.tokens();
    let value: SharedString = value.into();
    let bg = theme.surface_container_low;
    let hover = mix(bg, theme.on_surface, state_layer::HOVER);
    let pressed = mix(bg, theme.on_surface, state_layer::PRESSED);
    let border_color = if open {
        theme.primary
    } else {
        theme.outline_variant
    };
    let element = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .min_h(px(56.))
        .px_4()
        .py_2()
        .rounded(px(tokens.radius_field.max(6.)))
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap_1()
                .child(small_label(theme, label, theme.on_surface_variant))
                .child(
                    div()
                        .truncate()
                        .text_size(theme.text(typography::BODY_LARGE))
                        .line_height(theme.line(typography::BODY_LARGE))
                        .font_family(tokens.label_font())
                        .text_color(theme.on_surface)
                        .child(value),
                ),
        )
        .child(icon(
            if open {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            },
            icon_size::MEDIUM,
            if open {
                theme.primary
            } else {
                theme.on_surface_variant
            },
        ));
    bordered(
        element,
        if open {
            tokens.border_width.max(2.)
        } else {
            tokens.border_width.max(1.)
        },
        border_color,
    )
}

/// Animasi masuk panel overlay/kartu: memudar + meluncur naik
/// 6px selama 160ms ease-out. `id` harus stabil selama panel
/// terbuka agar animasi tidak mengulang tiap render; animasi
/// berjalan sekali saat elemen pertama muncul.
pub fn fade_slide_in(id: impl Into<ElementId>, element: Div) -> AnimationElement<Div> {
    element.with_animation(
        id,
        Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()),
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
    use super::{ellipsis, Breakpoint, OverlayPlacement};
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
    fn ellipsis_truncates_by_char() {
        assert_eq!(ellipsis("halo", 10), "halo");
        assert_eq!(ellipsis("halo dunia", 5), "halo…");
        assert_eq!(ellipsis("halo", 1), "…");
        assert_eq!(ellipsis("halo", 0), "");
        assert_eq!(ellipsis("sawit🌴hutan", 6), "sawit…");
    }
}
