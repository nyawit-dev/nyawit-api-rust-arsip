//! UI khas shell app: status bar, tab request, baris switch
//! pengaturan. Bentuk/font mengikuti token
//! style aktif (kontrak `ThemeStyle` pkg/ui).
//!
//! Semua elemen responsif: lebar fleksibel (`flex_1` +
//! `min_w_0`), teks panjang terpotong ellipsis.

use ::ui::components;
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::style::{bordered_top, ShadowKind};
use ::ui::theme::{mix, state_layer, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, px, Div, ElementId, SharedString, Stateful};

/// Status bar bawah h24 font 12: pesan kiri fleksibel, info
/// tengah menyusut lebih dulu, nama environment tidak pernah
/// ikut terpotong (bagian terpenting di kanan).
pub fn status_bar(
    theme: &Theme,
    left: impl Into<SharedString>,
    right: impl Into<SharedString>,
    env: impl Into<SharedString>,
) -> Div {
    bordered_top(
        div()
            .flex()
            .items_center()
            .gap_3()
            .w_full()
            .min_w_0()
            .flex_none()
            .h(px(24.))
            .overflow_hidden()
            .px_3()
            .bg(theme.surface_container_low),
        theme.tokens().border_width.max(1.),
        theme.outline_variant,
    )
    .font_family(theme.tokens().label_font())
    .text_size(theme.text(typography::BODY_SMALL))
    .line_height(theme.line(typography::BODY_SMALL))
    .text_color(theme.on_surface_variant)
    .child(div().flex_1().min_w_0().truncate().child(left.into()))
    .child(
        div()
            .flex_shrink(1.)
            .min_w_0()
            .max_w(px(240.))
            .truncate()
            .text_right()
            .child(right.into()),
    )
    .child(
        div()
            .flex_none()
            .max_w(px(200.))
            .truncate()
            .text_color(theme.on_surface)
            .child(env.into()),
    )
}

/// Satu tab request h32 rasa folder-tab: tab aktif menyatu
/// dengan panel di bawahnya (latar = latar panel, sudut atas
/// membulat, tanpa garis bawah), badge method berwarna di
/// kiri, titik dirty, dan slot tombol tutup yang selalu
/// dipesan agar lebar tab tidak berubah-ubah.
pub fn request_tab(
    theme: &Theme,
    id: impl Into<ElementId>,
    title: &str,
    method_label: &str,
    active: bool,
    dirty: bool,
    close_button: Option<Stateful<Div>>,
) -> Stateful<Div> {
    let (bg, fg) = if active {
        (theme.bg, theme.on_surface)
    } else {
        (theme.surface_container_low, theme.on_surface_variant)
    };
    let hover = mix(bg, fg, state_layer::HOVER);
    let pressed = mix(bg, fg, state_layer::PRESSED);
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_1()
        .flex_none()
        .min_w(px(80.))
        .max_w(px(200.))
        .h(px(32.))
        .pl_2()
        .pr_1()
        .rounded_t(px(theme.tokens().radius_card.max(4.)))
        .bg(bg)
        .text_color(fg)
        .font_family(theme.tokens().label_font())
        .text_size(theme.text(typography::BODY_MEDIUM))
        .line_height(theme.line(typography::BODY_MEDIUM))
        .cursor_pointer()
        .tab_index(0)
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .focus(move |s| s.bg(hover))
        .child(
            div()
                .flex_none()
                .child(components::dot_badge(theme.method_color(method_label))),
        )
        .child(components::method_label_compact(theme, method_label))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::from(theme.tokens().transform_label(title))),
        );
    if theme.tokens().border_width >= 3. {
        row = row.border_3().border_color(theme.outline);
    } else {
        row = row
            .border_1()
            .border_color(theme.outline_variant)
            .border_b_0();
    }
    if active && theme.tokens().shadow == ShadowKind::Neumorphic {
        row = ::ui::style::apply_shadow(row, &theme.tokens(), theme, 1);
    }
    if dirty {
        row = row.child(
            div()
                .flex_none()
                .child(components::dot_badge(theme.warning)),
        );
    }
    // Slot tutup selalu dipesan (22px), ada tombolnya atau tidak.
    row = match close_button {
        Some(close) => row.child(close),
        None => row.child(div().flex_none().size(px(22.))),
    };
    row
}

/// Tombol tutup kompak di dalam tab request.
pub fn request_tab_close_button(
    theme: &Theme,
    id: impl Into<ElementId>,
    active: bool,
) -> Stateful<Div> {
    let base = if active {
        theme.bg
    } else {
        theme.surface_container_low
    };
    let fg = theme.on_surface_variant;
    let hover = mix(base, fg, state_layer::HOVER + 0.06);
    let pressed = mix(base, fg, state_layer::PRESSED + 0.06);
    components::with_tooltip(
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .size(px(22.))
            .rounded(px(theme.tokens().radius_chip.min(999.)))
            .cursor_pointer()
            .tab_index(0)
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed))
            .focus(move |s| s.bg(hover))
            .child(icon(Icon::Close, icon_size::SMALL, fg)),
        theme,
        "Tutup tab (Ctrl+W)",
    )
}

/// Baris pengaturan: label fleksibel + switch style aktif
/// (baris bisa diklik; switch di dalam hanya penunjuk visual
/// dengan id unik per baris).
pub fn toggle_row(
    theme: &Theme,
    id: &'static str,
    label: impl Into<String>,
    on: bool,
) -> Stateful<Div> {
    let label = label.into();
    let hover = mix(
        theme.surface_container,
        theme.on_surface,
        state_layer::HOVER,
    );
    let pressed = mix(
        theme.surface_container,
        theme.on_surface,
        state_layer::PRESSED,
    );
    div()
        .id(id)
        .flex()
        .justify_between()
        .items_center()
        .gap_3()
        .w_full()
        .min_w_0()
        .min_h(px(32.))
        .px_3()
        .py_1()
        .rounded(px(theme.tokens().radius_card))
        .bg(theme.surface_container)
        .cursor_pointer()
        .tab_index(0)
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .focus(move |s| s.bg(hover))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(theme.tokens().label_font())
                .text_size(theme.text(typography::BODY_MEDIUM))
                .line_height(theme.line(typography::BODY_MEDIUM))
                .text_color(theme.on_surface)
                .child(SharedString::from(theme.tokens().transform_label(&label))),
        )
        .child(
            div()
                .flex_none()
                .child(components::switch(theme, format!("{id}-switch"), on)),
        )
}
