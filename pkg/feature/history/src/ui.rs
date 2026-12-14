//! UI khas fitur history: baris riwayat ringkas h32.

use ::ui::components;
use ::ui::theme::{mix, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, Rgba, SharedString, Stateful};

pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, ::ui::Icon::History, label)
}

/// Baris riwayat h32: method teks polos, nama/URL truncate,
/// waktu + durasi redup, status berwarna teks (0 = netral
/// "—", bukan peringatan kuning). Terpilih hanya bila
/// benar-benar dipilih pengguna (keyboard/klik).
#[allow(clippy::too_many_arguments)]
pub fn history_row(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    method: &str,
    label: String,
    meta: String,
    status: u16,
    selected: bool,
) -> Stateful<gpui::Div> {
    let (status_text, status_color) = match status {
        0 => ("—".to_string(), theme.text_muted),
        200..=299 => (status.to_string(), theme.success),
        400..=599 => (status.to_string(), theme.error),
        _ => (status.to_string(), theme.warning),
    };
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
        theme.row_selected_bg
    };
    div()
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
        .hover(move |style| style.bg(hover))
        .child(components::method_label(theme, method))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(theme.tokens().label_font())
                .text_size(theme.text(typography::BODY_SMALL))
                .line_height(theme.line(typography::BODY_SMALL))
                .text_color(theme.on_surface)
                .child(SharedString::from(label)),
        )
        .child(
            div()
                .flex_none()
                .text_size(theme.text(typography::LABEL_SMALL))
                .line_height(theme.line(typography::LABEL_SMALL))
                .text_color(theme.text_muted)
                .child(SharedString::from(meta)),
        )
        .child(
            div()
                .flex_none()
                .min_w(gpui::px(28.))
                .text_size(theme.text(typography::LABEL_SMALL))
                .line_height(theme.line(typography::LABEL_SMALL))
                .font_weight(typography::WEIGHT_EMPHASIS)
                .text_color(status_color)
                .child(SharedString::from(status_text)),
        )
}
