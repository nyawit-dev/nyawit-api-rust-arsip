//! UI khas fitur grpc: judul, baris method drawer, panel hasil kartu.

use ::ui::components::{self, CardVariant};
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{font, mix, state_layer, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, SharedString, Stateful};

pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::Bolt, label)
}

/// Satu method dalam daftar: baris pohon rapat (token
/// `tree_row_h`), terpilih = latar flat satu langkah lebih
/// terang, state hover/active/focus-visible lengkap.
pub fn method_row(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    spec: &str,
    selected: bool,
) -> Stateful<gpui::Div> {
    let fg = theme.on_surface;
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
        theme.row_hover_bg
    };
    let pressed = mix(hover, fg, state_layer::PRESSED);
    let row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_1()
        .w_full()
        .min_w_0()
        .h(gpui::px(theme.tokens().density.tree_row_h))
        .px_2()
        .rounded(gpui::px(theme.tokens().radius_nav.min(6.)))
        .border_1()
        .border_color(gpui::Rgba {
            r: 0.,
            g: 0.,
            b: 0.,
            a: 0.,
        })
        .bg(bg)
        .font_family(font::MONO)
        .text_size(theme.text(typography::BODY_SMALL))
        .line_height(theme.line(typography::BODY_SMALL))
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .child(icon(
            Icon::Code,
            icon_size::SMALL,
            if selected { fg } else { theme.primary },
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::from(spec.to_string())),
        );
    ::ui::focusable(row, theme, bg, fg, false)
}

/// Panel hasil panggilan: kartu outlined mono mengisi ruang;
/// hasil panjang scroll di dalam kartu, bukan meluber.
pub fn result_panel(theme: &Theme, text: &str) -> gpui::Div {
    div().flex_1().min_h_0().min_w_0().w_full().child(
        components::card(theme, CardVariant::Outlined)
            .id("grpc-result")
            .w_full()
            .h_full()
            .min_h_0()
            .overflow_scroll()
            .whitespace_nowrap()
            .font_family(font::MONO)
            .text_size(theme.text(typography::BODY_SMALL))
            .line_height(theme.line(typography::BODY_SMALL))
            .text_color(theme.on_surface)
            .child(SharedString::from(text.to_string())),
    )
}
