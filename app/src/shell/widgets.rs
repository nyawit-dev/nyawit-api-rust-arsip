//! UI khas shell app: status bar, tab request, baris switch
//! settings, panel settings. Bentuk/font mengikuti token style
//! aktif (kontrak `ThemeStyle` pkg/ui), bukan M3 langsung.
//!
//! Semua elemen di sini responsif: lebar fleksibel (`flex_1` +
//! `min_w_0`), teks panjang terpotong ellipsis, dan tidak ada
//! lebar tetap yang bisa meluber di jendela sempit (1024px).

use ::ui::components::{self, CardVariant};
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::style::{apply_shadow, bordered, bordered_top, ShadowKind};
use ::ui::theme::{mix, state_layer, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, px, Div, ElementId, SharedString, Stateful};

/// Status bar bawah: kiri fleksibel terpotong ellipsis, kanan
/// menyusut lebih dulu; tidak pernah mendorong layout jendela.
pub fn status_bar(
    theme: &Theme,
    left: impl Into<SharedString>,
    right: impl Into<SharedString>,
) -> Div {
    bordered_top(
        div()
            .flex()
            .justify_between()
            .items_center()
            .gap_3()
            .w_full()
            .min_w_0()
            .flex_none()
            .h(px(28.))
            .overflow_hidden()
            .px_4()
            .bg(theme.surface_container_low),
        theme.tokens().border_width.max(1.),
        theme.outline_variant,
    )
    .font_family(theme.tokens().label_font())
    .text_size(theme.text(typography::LABEL_MEDIUM))
    .text_color(theme.on_surface_variant)
    .child(
        div()
            .flex()
            .items_center()
            .gap_2()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex_none()
                    .child(icon(Icon::Bolt, icon_size::SMALL, theme.primary)),
            )
            .child(div().flex_1().min_w_0().truncate().child(left.into())),
    )
    .child(
        div()
            .flex_shrink(1.)
            .min_w_0()
            .max_w(gpui::px(360.))
            .truncate()
            .text_right()
            .child(right.into()),
    )
}

/// Satu tab request style aktif: ikon, judul terpotong ellipsis
/// (maks 220px), titik dirty, dan tombol tutup kompak di dalam pill.
pub fn request_tab(
    theme: &Theme,
    id: impl Into<ElementId>,
    title: &str,
    active: bool,
    dirty: bool,
    close_button: Option<Stateful<Div>>,
) -> Stateful<Div> {
    let (bg, fg) = if active {
        (theme.secondary_container, theme.on_secondary_container)
    } else {
        (theme.surface_container_low, theme.on_surface_variant)
    };
    let hover = mix(bg, fg, state_layer::HOVER);
    let pressed = mix(bg, fg, state_layer::PRESSED);
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .flex_none()
        .min_w_0()
        .max_w(px(240.))
        .h(px(36.))
        .pl_3()
        .pr(if close_button.is_some() {
            px(6.)
        } else {
            px(12.)
        })
        .rounded(px(theme.tokens().radius_nav))
        .bg(bg)
        .text_color(fg)
        .font_family(theme.tokens().label_font())
        .text_size(theme.text(typography::LABEL_LARGE))
        .font_weight(theme.tokens().label_weight)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .child(div().flex_none().child(icon(
            Icon::Code,
            icon_size::MEDIUM,
            if active { fg } else { theme.primary },
        )))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::from(theme.tokens().transform_label(title))),
        );
    if theme.tokens().border_width >= 3. {
        row = bordered(row, 3., theme.outline);
        if active {
            row = apply_shadow(row, &theme.tokens(), theme, 1);
        }
    } else if !active {
        row = bordered(row, 1., theme.outline_variant);
    }
    if active && theme.tokens().shadow == ShadowKind::Neumorphic {
        row = apply_shadow(row, &theme.tokens(), theme, 1);
    }
    if dirty {
        row = row.child(
            div()
                .flex_none()
                .child(components::dot_badge(theme.warning)),
        );
    }
    if let Some(close) = close_button {
        row = row.child(close);
    }
    row
}

/// Tombol tutup kompak di dalam pill tab request.
pub fn request_tab_close_button(
    theme: &Theme,
    id: impl Into<ElementId>,
    active: bool,
) -> Stateful<Div> {
    let base = if active {
        theme.secondary_container
    } else {
        theme.surface_container_low
    };
    let fg = if active {
        theme.on_secondary_container
    } else {
        theme.on_surface_variant
    };
    let hover = mix(base, fg, state_layer::HOVER + 0.06);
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
            .hover(move |s| s.bg(hover))
            .child(icon(Icon::Close, icon_size::SMALL, fg)),
        theme,
        "Tutup tab (Ctrl+W)",
    )
}

/// Baris settings: label fleksibel (boleh membungkus) + switch
/// style aktif yang tidak ikut menyusut (baris bisa diklik;
/// switch di dalam hanya penunjuk visual state).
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
        .px_4()
        .py_2()
        .rounded(gpui::px(theme.tokens().radius_card))
        .bg(theme.surface_container)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(theme.tokens().label_font())
                .text_size(theme.text(typography::BODY_LARGE))
                .text_color(theme.on_surface)
                .child(SharedString::from(theme.tokens().transform_label(&label))),
        )
        .child(
            div()
                .flex_none()
                .child(components::switch(theme, "toggle-switch-visual", on)),
        )
}

/// Panel settings: kartu elevated style aktif berikon settings,
/// selebar kontainer overlay-nya.
pub fn settings_panel(theme: &Theme, timeout_secs: u64) -> Div {
    components::card(theme, CardVariant::Elevated)
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .min_w_0()
        .child(components::section_title(theme, Icon::Settings, "Settings"))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(icon(Icon::Clock, icon_size::MEDIUM, theme.primary))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_family(theme.tokens().label_font())
                        .text_size(theme.text(typography::BODY_MEDIUM))
                        .text_color(theme.on_surface_variant)
                        .child(SharedString::from(format!(
                            "Timeout {timeout_secs} detik (tombol -/+ untuk ubah)"
                        ))),
                ),
        )
}
