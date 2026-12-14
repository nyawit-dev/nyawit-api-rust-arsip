//! UI khas fitur editor: sub-tab ringkas, grup URL bar, dan
//! teks caption token. Menu/dropdown memakai komponen bersama
//! pkg/ui (`menu_panel`/`menu_item`/`select_trigger`), bukan
//! sistem menu lokal.

use std::cell::Cell;
use std::rc::Rc;

use ::ui::components;
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{font, mix, state_layer, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, SharedString, Stateful};

fn transparent() -> gpui::Rgba {
    gpui::Rgba {
        r: 0.,
        g: 0.,
        b: 0.,
        a: 0.,
    }
}

/// Caption token 11/500 (pengganti chip hint yang terlihat
/// bisa diklik dan `text_xs` yang mengabaikan zoom/font).
pub fn caption(theme: &Theme, text: impl Into<SharedString>, color: gpui::Rgba) -> gpui::Div {
    div()
        .text_size(theme.text(typography::LABEL_SMALL))
        .line_height(theme.line(typography::LABEL_SMALL))
        .font_weight(typography::WEIGHT_LABEL)
        .font_family(theme.tokens().label_font())
        .text_color(color)
        .child(text.into())
}

/// Teks kecil token 12/400 untuk isi panel/dokumentasi
/// (pengganti `text_sm`).
pub fn body_small(theme: &Theme, text: impl Into<SharedString>, color: gpui::Rgba) -> gpui::Div {
    div()
        .text_size(theme.text(typography::BODY_SMALL))
        .line_height(theme.line(typography::BODY_SMALL))
        .font_family(theme.tokens().label_font())
        .text_color(color)
        .child(text.into())
}

/// Indikator validasi JSON ringkas sebaris toolbar Body:
/// ikon 14 + pesan terpotong ellipsis, tidak mendorong editor.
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
        .gap_1()
        .flex_1()
        .min_w_0()
        .child(icon(icon_kind, icon_size::SMALL, color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(font::MONO)
                .text_size(theme.text(typography::LABEL_SMALL))
                .line_height(theme.line(typography::LABEL_SMALL))
                .text_color(color)
                .child(SharedString::from(text)),
        )
}

/// Indikator isi sub-tab request: hitungan baris aktif
/// (Params/Headers/Vars) atau titik (Script/Tests/Assert
/// terisi), ala Bruno.
#[derive(Clone, Copy)]
pub enum TabIndicator {
    None,
    Count(usize),
    Dot,
}

/// Satu sub-tab request ringkas tanpa ikon (tab style aktif
/// h28 dari pkg/ui, lengkap hover/focus/disabled/cursor) +
/// indikator hitungan/titik di dalam tab yang sama, jadi
/// handler klik pemanggil menempel pada elemen interaktifnya.
pub fn sub_tab(
    theme: &Theme,
    id: &'static str,
    label: &str,
    selected: bool,
    indicator: TabIndicator,
) -> Stateful<gpui::Div> {
    let tab = components::m3_tab(theme, id, None, label.to_string(), selected);
    match indicator {
        TabIndicator::None | TabIndicator::Count(0) => tab,
        TabIndicator::Count(count) => {
            tab.child(components::badge_neutral(theme, count.to_string()))
        }
        TabIndicator::Dot => tab.child(components::dot_badge(theme.primary)),
    }
}

/// Grup URL bar satu baris ~34px ala Bruno: pemilih jenis +
/// method + field URL + Kirim dalam satu border bersama,
/// dipisah garis vertikal tipis, tanpa pill tinggi terpisah.
/// Radius/border mengikuti token style aktif.
pub fn url_bar_group(theme: &Theme, active: bool) -> gpui::Div {
    let tokens = theme.tokens();
    let border = if active {
        theme.primary
    } else {
        theme.outline_variant
    };
    let mut group = div()
        .flex()
        .items_stretch()
        .w_full()
        .min_w_0()
        .flex_none()
        .h(gpui::px(34.))
        .overflow_hidden()
        .rounded(gpui::px(tokens.radius_field))
        .bg(theme.bg);
    group = if tokens.border_width >= 3. {
        group.border_3().border_color(theme.outline)
    } else {
        group.border_1().border_color(border)
    };
    group
}

/// Segmen pemilih (jenis/method) di dalam grup URL bar:
/// setinggi grup, label ringkas + chevron, garis pemisah kiri
/// kecuali segmen pertama. Hover/active/focus-visible (garis
/// bawah primary 2px yang lebarnya dicadangkan transparan,
/// jadi fokus tidak menggeser layout) + kursor pointer.
pub fn url_segment(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    label: &str,
    fg: gpui::Rgba,
    bg: gpui::Rgba,
    first: bool,
    mono: bool,
) -> Stateful<gpui::Div> {
    let tokens = theme.tokens();
    let hover = mix(bg, fg, state_layer::HOVER);
    let pressed = mix(bg, fg, state_layer::PRESSED);
    let focus_bg = mix(bg, fg, state_layer::FOCUS);
    let primary = theme.primary;
    let mut segment = div()
        .id(id)
        .flex()
        .items_stretch()
        .flex_none()
        .h_full()
        .bg(bg)
        .text_color(fg)
        .border_b_2()
        .border_color(transparent())
        .cursor_pointer()
        .tab_index(0)
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .focus_visible(move |s| s.bg(focus_bg).border_color(primary));
    if first {
        segment = segment.rounded_l(gpui::px(tokens.radius_field));
    } else {
        segment = segment.child(div().w(gpui::px(1.)).h_full().bg(theme.outline_variant));
    }
    segment.child(
        div()
            .flex()
            .items_center()
            .gap_1()
            .px(gpui::px(10.))
            .child(
                div()
                    .truncate()
                    .font_family(if mono {
                        font::MONO
                    } else {
                        tokens.label_font()
                    })
                    .text_size(theme.text(typography::LABEL_LARGE))
                    .line_height(theme.line(typography::LABEL_LARGE))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(SharedString::from(tokens.transform_label(label))),
            )
            .child(icon(Icon::ChevronDown, icon_size::SMALL, fg)),
    )
}

/// Offset scroll horizontal (px) agar kursor selalu terlihat:
/// diam selama kursor di dalam viewport (tidak melompat saat
/// klik di tengah), mengikuti ujung saat mengetik melewati
/// tepi kanan (margin 12px), dan kembali saat kursor melewati
/// tepi kiri. Tanpa kursor (field tidak aktif) tampil awal.
pub fn caret_scroll_offset(
    previous: f32,
    caret_x: Option<f32>,
    text_width: f32,
    viewport_width: Option<f32>,
) -> f32 {
    let Some(caret_x) = caret_x else {
        return 0.;
    };
    let Some(viewport) = viewport_width.filter(|width| *width > 0.) else {
        return previous.max(0.);
    };
    let max_offset = (text_width - viewport + 12.).max(0.);
    let mut offset = previous.clamp(0., max_offset);
    if caret_x < offset {
        offset = caret_x;
    } else if caret_x > offset + viewport - 12. {
        offset = caret_x - viewport + 12.;
    }
    offset.clamp(0., max_offset)
}

/// Field URL di tengah grup: mengisi sisa lebar, teks mono
/// satu baris yang bergeser mengikuti kursor (ujung yang
/// diketik selalu terlihat, bukan terpotong ellipsis di awal),
/// placeholder redup. Field aktif menggambar highlight
/// seleksi + bar kursor dan mencatat bounds area teks untuk
/// hit-testing mouse (pemanggil menambahkan `scroll` ke x).
#[allow(clippy::too_many_arguments)] // spec presentasional URL bar
pub fn url_input(
    theme: &Theme,
    id: &'static str,
    value: &str,
    placeholder: &str,
    _active: bool,
    known_vars: &[String],
    cursor: Option<::ui::TextCursor>,
    text_bounds: &Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    scroll: &Cell<f32>,
) -> Stateful<gpui::Div> {
    let shown = if value.is_empty() {
        placeholder.to_string()
    } else {
        value.to_string()
    };
    let selection = cursor.and_then(|cursor| cursor.selection().map(|(a, b)| a..b));
    let char_width = ::ui::mono_char_width(f32::from(typography::BODY_MEDIUM.size) * theme.scale);
    #[allow(clippy::cast_precision_loss)]
    let text_width = shown.chars().count() as f32 * char_width;
    let caret_x = cursor.map(|cursor| {
        let pos = cursor.caret.min(value.len());
        #[allow(clippy::cast_precision_loss)]
        let col = value[..pos].chars().count() as f32;
        col * char_width
    });
    let viewport = text_bounds.get().map(|bounds| f32::from(bounds.size.width));
    let offset = caret_scroll_offset(scroll.get(), caret_x, text_width, viewport);
    scroll.set(offset);
    let bounds_cell = text_bounds.clone();
    let mut text_div = div()
        .relative()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .font_family(font::MONO)
        .text_size(theme.text(typography::BODY_MEDIUM))
        .line_height(theme.line(typography::BODY_MEDIUM))
        .text_color(if value.is_empty() {
            theme.placeholder
        } else {
            theme.on_surface
        })
        .child(
            gpui::canvas(
                move |bounds, _, _| bounds_cell.set(Some(bounds)),
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .relative()
                .ml(gpui::px(-offset))
                .whitespace_nowrap()
                .child(if value.is_empty() {
                    gpui::StyledText::new(shown)
                } else {
                    ::ui::highlighted_text_selected(theme, shown, Some(known_vars), selection)
                }),
        );
    if let Some(caret_x) = caret_x {
        text_div = text_div.child(
            div()
                .absolute()
                .left(gpui::px(caret_x - offset))
                .top(gpui::px(0.))
                .w(gpui::px(2.))
                .h(theme.line(typography::BODY_MEDIUM))
                .bg(theme.primary),
        );
    }
    let hover_bg = theme.row_hover_bg;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .flex_1()
        .min_w(gpui::px(120.))
        .h_full()
        .px_2()
        .border_l_1()
        .border_color(theme.outline_variant)
        .cursor_text()
        .hover(move |s| s.bg(hover_bg))
        .child(text_div)
}

/// Segmen Kirim di ujung kanan grup URL bar: terisi primary,
/// setinggi grup, lebar minimum tetap agar label
/// Kirim/Hubungkan/Panggil tidak menggeser field URL, sudut
/// kanan mengikuti radius field style. Hover/active/
/// focus-visible + kursor pointer.
pub fn url_send_segment(
    theme: &Theme,
    id: &'static str,
    icon_kind: Icon,
    label: &str,
) -> Stateful<gpui::Div> {
    let tokens = theme.tokens();
    let bg = theme.primary;
    let fg = theme.on_primary;
    let hover = mix(bg, fg, state_layer::HOVER);
    let pressed = mix(bg, fg, state_layer::PRESSED + 0.04);
    let focus_bg = mix(bg, fg, state_layer::FOCUS);
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .flex_none()
        .min_w(gpui::px(104.))
        .h_full()
        .px_3()
        .rounded_r(gpui::px(tokens.radius_field))
        .bg(bg)
        .text_color(fg)
        .border_b_2()
        .border_color(transparent())
        .cursor_pointer()
        .tab_index(0)
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .focus_visible(move |s| s.bg(focus_bg).border_color(fg))
        .child(icon(icon_kind, icon_size::SMALL, fg))
        .child(
            div()
                .truncate()
                .font_family(tokens.label_font())
                .text_size(theme.text(typography::LABEL_LARGE))
                .line_height(theme.line(typography::LABEL_LARGE))
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(SharedString::from(tokens.transform_label(label))),
        )
}

#[cfg(test)]
mod tests {
    use super::caret_scroll_offset;

    #[test]
    fn kursor_mengikuti_ujung_ketikan() {
        // Viewport 200, teks 500, kursor di ujung: ujung terlihat
        // dengan margin kanan 12.
        assert_eq!(caret_scroll_offset(0., Some(500.), 500., Some(200.)), 312.);
        // Mengetik lagi: offset ikut maju persis sejauh ketikan.
        assert_eq!(
            caret_scroll_offset(312., Some(508.), 508., Some(200.)),
            320.
        );
    }

    #[test]
    fn kursor_di_tengah_tidak_menggeser() {
        // Kursor masih di dalam viewport: offset diam.
        assert_eq!(
            caret_scroll_offset(312., Some(400.), 500., Some(200.)),
            312.
        );
        // Kursor melewati tepi kiri: scroll kembali ke kursor.
        assert_eq!(caret_scroll_offset(312., Some(0.), 500., Some(200.)), 0.);
        assert_eq!(
            caret_scroll_offset(312., Some(250.), 500., Some(200.)),
            250.
        );
    }

    #[test]
    fn teks_pendek_dan_tidak_aktif_tampil_awal() {
        assert_eq!(caret_scroll_offset(80., Some(120.), 120., Some(200.)), 0.);
        assert_eq!(caret_scroll_offset(312., None, 500., Some(200.)), 0.);
        // Bounds belum tercatat (frame pertama): pertahankan.
        assert_eq!(caret_scroll_offset(312., Some(500.), 500., None), 312.);
    }
}
