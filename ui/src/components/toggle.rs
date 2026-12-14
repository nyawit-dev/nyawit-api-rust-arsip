//! Switch dan checkbox.

use gpui::{div, prelude::*, px, App, SharedString, Window};

use super::base::{base_builder, interactive, transparent, Base, Cursor};

/// Switch nyala/mati dengan label opsional. Keadaan `checked` adalah
/// keadaan terpilihnya; builder `.selected(true)` juga menyalakannya.
#[derive(IntoElement)]
pub struct Switch {
    base: Base,
    label: Option<SharedString>,
    checked: bool,
}

impl Switch {
    /// Switch baru ber-id `id`, mula-mula mati.
    #[must_use]
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            base: Base::new(id),
            label: None,
            checked: false,
        }
    }

    /// Label teks di kanan rel.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Keadaan nyala/mati.
    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    base_builder!();
}

impl RenderOnce for Switch {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let m = theme.metrics;
        let on = self.checked || self.base.selected;
        let knob = m.switch_height - theme.spacing.sm;
        let track = div()
            .flex()
            .flex_row()
            .items_center()
            .flex_none()
            .w(px(m.switch_width))
            .h(px(m.switch_height))
            .px(px(theme.spacing.xxs))
            .rounded(px(theme.radius.pill))
            .bg(if on { c.accent } else { c.surface_active })
            .border_1()
            .border_color(if on { c.accent } else { c.border_strong })
            .when(on, gpui::Styled::justify_end)
            .child(
                div()
                    .flex_none()
                    .size(px(knob))
                    .rounded(px(theme.radius.pill))
                    .bg(if on { c.on_accent } else { c.text_secondary }),
            );
        let el = div()
            .id(self.base.id.clone())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(theme.spacing.lg))
            .h(px(m.button_height))
            .px(px(theme.spacing.sm))
            .rounded(px(theme.radius.md))
            .bg(transparent(c.surface))
            .border_1()
            .border_color(transparent(c.border))
            .text_size(px(theme.type_scale.body))
            .font_family(theme.ui_font.clone())
            .text_color(c.text)
            .child(track)
            .when_some(self.label, gpui::ParentElement::child);
        interactive(
            self.base,
            el,
            Cursor::Pointer,
            c.surface_hover,
            c.surface_active,
        )
    }
}

/// Checkbox dengan label opsional dan keadaan setengah (indeterminate).
#[derive(IntoElement)]
pub struct Checkbox {
    base: Base,
    label: Option<SharedString>,
    checked: bool,
    indeterminate: bool,
}

impl Checkbox {
    /// Checkbox baru ber-id `id`, mula-mula tidak tercentang.
    #[must_use]
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            base: Base::new(id),
            label: None,
            checked: false,
            indeterminate: false,
        }
    }

    /// Label teks di kanan kotak.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Keadaan tercentang; `.selected(true)` juga mencentangnya.
    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Keadaan setengah terpilih (sebagian anak tercentang).
    #[must_use]
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    base_builder!();
}

impl RenderOnce for Checkbox {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let on = self.checked || self.base.selected || self.indeterminate;
        let mark = if self.indeterminate {
            "–"
        } else if on {
            "✓"
        } else {
            ""
        };
        let box_el = div()
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .size(px(theme.metrics.checkbox_size))
            .rounded(px(theme.radius.sm))
            .bg(if on { c.accent } else { c.app_bg })
            .border_1()
            .border_color(if on { c.accent } else { c.border_strong })
            .text_size(px(theme.type_scale.micro))
            .text_color(c.on_accent)
            .child(mark);
        let el = div()
            .id(self.base.id.clone())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(theme.spacing.lg))
            .h(px(theme.metrics.button_height))
            .px(px(theme.spacing.sm))
            .rounded(px(theme.radius.md))
            .bg(transparent(c.surface))
            .border_1()
            .border_color(transparent(c.border))
            .text_size(px(theme.type_scale.body))
            .font_family(theme.ui_font.clone())
            .text_color(c.text)
            .child(box_el)
            .when_some(self.label, gpui::ParentElement::child);
        interactive(
            self.base,
            el,
            Cursor::Pointer,
            c.surface_hover,
            c.surface_active,
        )
    }
}
