//! UI khas fitur environments: baris environment h32 drawer
//! style aktif (nama + scope redup + badge jumlah variabel;
//! aksi edit/hapus ditambahkan pemanggil, tampil saat hover).

use ::ui::components;
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{mix, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, Rgba, SharedString, Stateful};

pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::Globe, label)
}

/// Baris environment h32; aktif = latar flat + ikon check,
/// tidak aktif = ikon globe. `count` = jumlah variabel
/// (badge kanan, sebelum aksi hover pemanggil).
pub fn environment_row(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    name: String,
    scope: Option<&str>,
    count: Option<usize>,
    active: bool,
) -> Stateful<gpui::Div> {
    let transparent = Rgba {
        r: 0.,
        g: 0.,
        b: 0.,
        a: 0.,
    };
    let bg = if active {
        theme.row_selected_bg
    } else {
        transparent
    };
    let hover = if active {
        mix(bg, theme.on_surface, ::ui::theme::state_layer::HOVER)
    } else {
        theme.row_selected_bg
    };
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .h(gpui::px(32.))
        .w_full()
        .min_w_0()
        .px_2()
        .rounded(gpui::px(theme.tokens().radius_nav.min(6.)))
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(icon(
            if active { Icon::Check } else { Icon::Globe },
            icon_size::SMALL,
            if active {
                theme.on_surface
            } else {
                theme.on_surface_variant
            },
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(theme.tokens().label_font())
                .text_size(theme.text(typography::BODY_SMALL))
                .line_height(theme.line(typography::BODY_SMALL))
                .text_color(theme.on_surface)
                .child(SharedString::from(name)),
        );
    if let Some(scope) = scope {
        row = row.child(
            div()
                .flex_none()
                .text_size(theme.text(typography::LABEL_SMALL))
                .line_height(theme.line(typography::LABEL_SMALL))
                .text_color(theme.text_muted)
                .child(SharedString::from(scope.to_string())),
        );
    }
    if let Some(count) = count {
        row = row.child(components::badge_neutral(theme, count.to_string()));
    }
    row
}
