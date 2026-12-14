//! UI khas fitur cookies: baris cookie ringkas h28.

use ::ui::components;
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::theme::{font, typography};
use ::ui::Theme;
use gpui::{div, prelude::*, SharedString, Stateful};

pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::Cookie, label)
}

/// Satu baris cookie h28: ikon, domain/path redup,
/// nama=nilai mono truncate (ellipsis; tooltip utuh dipasang
/// pemanggil), flag Secure/HttpOnly sebagai chip netral
/// terpisah (bukan badge merah error).
#[allow(clippy::too_many_arguments)]
pub fn cookie_row(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    domain: &str,
    path: &str,
    name: &str,
    value: &str,
    secure: bool,
    http_only: bool,
) -> Stateful<gpui::Div> {
    let mut row = div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .h(gpui::px(28.))
        .w_full()
        .min_w_0()
        .px_2()
        .rounded(gpui::px(theme.tokens().radius_nav.min(6.)))
        .hover(|style| style.bg(theme.row_selected_bg))
        .child(icon(Icon::Cookie, icon_size::SMALL, theme.primary))
        .child(
            div()
                .flex_none()
                .max_w(gpui::px(110.))
                .truncate()
                .text_size(theme.text(typography::LABEL_SMALL))
                .line_height(theme.line(typography::LABEL_SMALL))
                .text_color(theme.text_muted)
                .child(SharedString::from(format!("{domain}{path}"))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(font::MONO)
                .text_size(theme.text(typography::BODY_SMALL))
                .line_height(theme.line(typography::BODY_SMALL))
                .text_color(theme.on_surface)
                .child(SharedString::from(format!("{name}={value}"))),
        );
    if secure {
        row = row.child(components::badge_neutral(theme, "Secure"));
    }
    if http_only {
        row = row.child(components::badge_neutral(theme, "HttpOnly"));
    }
    row
}
