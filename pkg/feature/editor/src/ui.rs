//! UI khas fitur editor: tab style aktif berikon + chip method.

use ::ui::components;
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{font, mix, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, SharedString, Stateful};

fn tab_icon(label: &str) -> Icon {
    match label {
        "Params" => Icon::Layers,
        "Headers" => Icon::Terminal,
        "Auth" => Icon::Key,
        "Body" => Icon::Code,
        _ => Icon::Globe,
    }
}

/// Tab editor style aktif (ikon per tab). Label bebas
/// (field GraphQL) memakai ikon code sebagai chip tab.
pub fn editor_tab(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    label: &str,
    selected: bool,
) -> Stateful<gpui::Div> {
    let known = matches!(
        label,
        "Params" | "Headers" | "Auth" | "Body" | "GraphQL Docs"
    );
    if known {
        components::m3_tab(
            theme,
            id,
            Some(tab_icon(label)),
            label.to_string(),
            selected,
        )
    } else {
        components::filter_chip(theme, id, label.to_string(), selected)
    }
}

/// Satu opsi dropdown method sebagai chip berwarna method,
/// terpilih ditandai ikon check.
pub fn method_option(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    method: &str,
    selected: bool,
) -> Stateful<gpui::Div> {
    let color = theme.method_color(method);
    let bg = mix(
        theme.surface_container_low,
        color,
        if selected { 0.28 } else { 0.12 },
    );
    let hover = mix(bg, color, ::ui::theme::state_layer::HOVER);
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .min_h(gpui::px(36.))
        .px_3()
        .rounded(gpui::px(theme.tokens().radius_chip))
        .bg(bg)
        .border_1()
        .border_color(color)
        .text_color(color)
        .font_family(font::MONO)
        .text_size(theme.text(typography::LABEL_LARGE))
        .cursor_pointer()
        .hover(move |s| s.bg(hover));
    if selected {
        row = row.child(icon(Icon::Check, icon_size::SMALL, color));
    }
    row.child(
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .child(SharedString::from(method.to_string())),
    )
}

/// Permukaan menu dropdown overlay (deferred+anchored oleh
/// pemanggil): panel melayang di atas layout, tidak pernah
/// menggeser konten di bawahnya. Daftar panjang scroll
/// vertikal di dalam menu; lebar dibatasi agar tetap muat
/// di jendela sempit.
pub fn menu_surface(theme: &Theme, id: impl Into<gpui::ElementId>) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .gap_1()
        .p_1()
        .min_w(gpui::px(180.))
        .max_w(gpui::px(340.))
        .max_h(gpui::px(380.))
        .overflow_y_scroll()
        .occlude()
        .rounded(gpui::px(theme.tokens().radius_card))
        .bg(theme.surface_container)
        .border_1()
        .border_color(theme.outline_variant)
        .shadow_lg()
}

/// Satu baris pilihan menu dropdown: check untuk yang aktif,
/// label memotong (truncate) bila menu sempit, hover state
/// layer + kursor pointer.
pub fn menu_item(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    label: &str,
    selected: bool,
) -> Stateful<gpui::Div> {
    let bg = if selected {
        theme.secondary_container
    } else {
        theme.surface_container
    };
    let fg = if selected {
        theme.on_secondary_container
    } else {
        theme.on_surface
    };
    let hover = mix(bg, fg, ::ui::theme::state_layer::HOVER);
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .min_h(gpui::px(36.))
        .px_3()
        .py_1()
        .rounded(gpui::px(theme.tokens().radius_chip))
        .bg(bg)
        .text_color(fg)
        .font_family(theme.tokens().label_font())
        .text_size(theme.text(typography::LABEL_LARGE))
        .cursor_pointer()
        .hover(move |s| s.bg(hover));
    if selected {
        row = row.child(icon(Icon::Check, icon_size::SMALL, fg));
    } else {
        row = row.child(div().w(gpui::px(16.)).flex_shrink_0());
    }
    row.child(
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .child(SharedString::from(label.to_string())),
    )
}

/// Indikator validasi JSON body berikon check/close.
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
        .gap_2()
        .child(icon(icon_kind, icon_size::MEDIUM, color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(font::MONO)
                .text_size(theme.text(typography::BODY_SMALL))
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

fn sub_tab_icon(label: &str) -> Icon {
    match label {
        "Params" | "Docs" => Icon::Layers,
        "Body" => Icon::Code,
        "Headers" | "Script" => Icon::Terminal,
        "Auth" => Icon::Key,
        "Vars" => Icon::Edit,
        "Assert" => Icon::Check,
        "Tests" => Icon::Play,
        "Settings" => Icon::Settings,
        _ => Icon::Globe,
    }
}

/// Satu sub-tab request seragam (tab style aktif) + indikator
/// hitungan/titik di samping label.
pub fn sub_tab(
    theme: &Theme,
    id: &'static str,
    label: &str,
    selected: bool,
    indicator: TabIndicator,
) -> Stateful<gpui::Div> {
    let tokens = theme.tokens();
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_1()
        .flex_none()
        .cursor_pointer()
        .child(components::m3_tab(
            theme,
            format!("{id}-tab"),
            Some(sub_tab_icon(label)),
            label.to_string(),
            selected,
        ));
    row = match indicator {
        TabIndicator::None | TabIndicator::Count(0) => row,
        TabIndicator::Count(count) => row.child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .min_w(gpui::px(18.))
                .h(gpui::px(16.))
                .px_1()
                .rounded(gpui::px(tokens.radius_chip))
                .bg(theme.secondary_container)
                .text_size(theme.text(typography::LABEL_SMALL))
                .text_color(theme.on_secondary_container)
                .child(SharedString::from(count.to_string())),
        ),
        TabIndicator::Dot => row.child(components::dot_badge(theme.primary)),
    };
    row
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
        .rounded(gpui::px(tokens.radius_field))
        .bg(theme.surface_container_low);
    group = if tokens.border_width >= 3. {
        group.border_3().border_color(theme.outline)
    } else {
        group.border_1().border_color(border)
    };
    group
}

/// Segmen pemilih (jenis/method) di dalam grup URL bar:
/// setinggi grup, label ringkas + chevron, garis pemisah kiri
/// kecuali segmen pertama.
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
    let hover = mix(bg, fg, ::ui::theme::state_layer::HOVER);
    let mut segment = div()
        .id(id)
        .flex()
        .items_center()
        .gap_1()
        .flex_none()
        .h_full()
        .px(gpui::px(10.))
        .bg(bg)
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover));
    if first {
        segment = segment.rounded_l(gpui::px(tokens.radius_field));
    } else {
        segment = segment.border_l_1().border_color(theme.outline_variant);
    }
    segment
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
        .child(icon(Icon::ChevronDown, icon_size::SMALL, fg))
}

/// Field URL di tengah grup: mengisi sisa lebar, teks mono
/// satu baris memotong dengan ellipsis, placeholder redup.
/// Field aktif menggambar highlight seleksi + bar kursor dan
/// mencatat bounds area teks untuk hit-testing mouse.
#[allow(clippy::too_many_arguments)] // spec presentasional URL bar
pub fn url_input(
    theme: &Theme,
    id: &'static str,
    value: &str,
    placeholder: &str,
    active: bool,
    known_vars: &[String],
    cursor: Option<::ui::TextCursor>,
    text_bounds: &std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
) -> Stateful<gpui::Div> {
    let shown = if value.is_empty() {
        placeholder.to_string()
    } else {
        value.to_string()
    };
    let selection = cursor.and_then(|cursor| cursor.selection().map(|(a, b)| a..b));
    let caret_left = cursor.map(|cursor| {
        let pos = cursor.caret.min(value.len());
        let col = value[..pos].chars().count();
        let char_width =
            ::ui::mono_char_width(f32::from(typography::BODY_MEDIUM.size) * theme.scale);
        #[allow(clippy::cast_precision_loss)]
        let left = col as f32 * char_width;
        match text_bounds.get() {
            Some(bounds) => left.min((f32::from(bounds.size.width) - 2.).max(0.)),
            None => left,
        }
    });
    let bounds_cell = text_bounds.clone();
    let mut text_div = div()
        .relative()
        .flex_1()
        .min_w_0()
        .truncate()
        .whitespace_nowrap()
        .font_family(font::MONO)
        .text_size(theme.text(typography::BODY_MEDIUM))
        .line_height(theme.line(typography::BODY_MEDIUM))
        .text_color(if value.is_empty() {
            theme.on_surface_variant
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
        .child(if value.is_empty() {
            gpui::StyledText::new(shown)
        } else {
            ::ui::highlighted_text_selected(theme, shown, Some(known_vars), selection)
        });
    if let Some(left) = caret_left {
        text_div = text_div.child(
            div()
                .absolute()
                .left(gpui::px(left))
                .top(gpui::px(0.))
                .w(gpui::px(2.))
                .h(theme.line(typography::BODY_MEDIUM))
                .bg(theme.primary),
        );
    }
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
        .child(icon(
            Icon::Globe,
            icon_size::SMALL,
            if active {
                theme.primary
            } else {
                theme.on_surface_variant
            },
        ))
        .child(text_div)
}

/// Segmen Kirim di ujung kanan grup URL bar: terisi primary,
/// setinggi grup, sudut kanan mengikuti radius field style.
pub fn url_send_segment(
    theme: &Theme,
    id: &'static str,
    icon_kind: Icon,
    label: &str,
) -> Stateful<gpui::Div> {
    let tokens = theme.tokens();
    let bg = theme.primary;
    let fg = theme.on_primary;
    let hover = mix(bg, fg, ::ui::theme::state_layer::HOVER);
    let pressed = mix(bg, fg, ::ui::theme::state_layer::PRESSED + 0.04);
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .flex_none()
        .h_full()
        .px_3()
        .rounded_r(gpui::px(tokens.radius_field))
        .bg(bg)
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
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
