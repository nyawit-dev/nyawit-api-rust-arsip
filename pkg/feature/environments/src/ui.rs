//! UI khas fitur environments: baris environment drawer style aktif.

use ::ui::components;
use ::ui::Icon;
use ::ui::Theme;
use gpui::{prelude::*, SharedString, Stateful};

pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::Globe, label)
}

/// Baris environment; aktif = drawer item terpilih + ikon check,
/// tidak aktif = ikon globe.
pub fn environment_row(
    theme: &Theme,
    id: impl Into<gpui::ElementId>,
    name: String,
    active: bool,
) -> Stateful<gpui::Div> {
    components::navigation_drawer_item(
        theme,
        id,
        if active { Icon::Check } else { Icon::Globe },
        SharedString::from(name),
        active,
    )
    .h(gpui::px(44.))
    .w_full()
    .min_w_0()
    .overflow_hidden()
}
