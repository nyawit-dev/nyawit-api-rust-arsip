//! UI khas fitur collections: baris pohon rapat ala Bruno +
//! judul. Dibangun dari token/kontrak style pkg/ui; radius/
//! font mengikuti style aktif.

use ::ui::components;
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{mix, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, Rgba, SharedString, Stateful};

/// Baris pohon h28: request = method teks polos berwarna
/// (tanpa ikon send, tanpa chevron, tanpa chip), collection/
/// folder = ikon folder kecil. Label truncate, suffix (tag)
/// redup terpisah, hitungan request sebagai badge kanan.
/// Terpilih = latar flat satu langkah lebih terang.
#[allow(clippy::too_many_arguments)]
pub fn tree_item(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    method: Option<&str>,
    label: impl Into<SharedString>,
    suffix: Option<String>,
    count: Option<usize>,
    selected: bool,
) -> Stateful<gpui::Div> {
    let transparent = Rgba {
        r: 0.,
        g: 0.,
        b: 0.,
        a: 0.,
    };
    let bg = if selected {
        theme.row_selected_bg
    } else {
        transparent
    };
    let hover = if selected {
        mix(bg, theme.on_surface, ::ui::theme::state_layer::HOVER)
    } else {
        theme.row_hover_bg
    };
    let pressed = mix(hover, theme.on_surface, ::ui::theme::state_layer::PRESSED);
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_1()
        .h(gpui::px(28.))
        .px_2()
        .rounded(gpui::px(theme.tokens().radius_nav.min(6.)))
        .bg(bg)
        .text_color(theme.on_surface)
        .font_family(theme.tokens().label_font())
        .text_size(theme.text(typography::BODY_SMALL))
        .line_height(theme.line(typography::BODY_SMALL))
        .border_1()
        .border_color(transparent)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed));
    match method {
        Some(method) => row = row.child(components::method_label(theme, method)),
        None => {
            row = row.child(icon(
                Icon::Folder,
                icon_size::SMALL,
                if selected {
                    theme.on_surface
                } else {
                    theme.primary
                },
            ));
        }
    }
    row = row.child(div().flex_1().min_w_0().truncate().child(label.into()));
    if let Some(suffix) = suffix {
        row = row.child(
            div()
                .flex_none()
                .max_w(gpui::px(72.))
                .truncate()
                .text_size(theme.text(typography::LABEL_SMALL))
                .line_height(theme.line(typography::LABEL_SMALL))
                .text_color(theme.text_muted)
                .child(SharedString::from(suffix)),
        );
    }
    if let Some(count) = count {
        row = row.child(components::badge_neutral(theme, count.to_string()));
    }
    ::ui::focusable(row, theme, bg, theme.on_surface, false)
}

/// Judul seksi sidebar berikon folder.
pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::Folder, label)
}
