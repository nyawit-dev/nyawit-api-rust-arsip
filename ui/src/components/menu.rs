//! Panel menu dan item menu.

use gpui::{div, prelude::*, px, AnyElement, App, BoxShadow, Point, SharedString, Window};

use super::base::{base_builder, interactive, transparent, Base, Cursor};
use crate::theme::Theme;

/// Item menu 28px: centang, glyph, label, shortcut, dan panah submenu.
#[derive(IntoElement)]
pub struct MenuItem {
    base: Base,
    label: SharedString,
    glyph: Option<SharedString>,
    shortcut: Option<SharedString>,
    checked: bool,
    danger: bool,
    submenu: bool,
}

impl MenuItem {
    /// Item baru ber-id `id` dengan label `label`.
    #[must_use]
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            base: Base::new(id),
            label: label.into(),
            glyph: None,
            shortcut: None,
            checked: false,
            danger: false,
            submenu: false,
        }
    }

    /// Glyph ikon di kiri label.
    #[must_use]
    pub fn glyph(mut self, glyph: impl Into<SharedString>) -> Self {
        self.glyph = Some(glyph.into());
        self
    }

    /// Teks shortcut redup di kanan, mis. "Ctrl+S".
    #[must_use]
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Tampilkan centang aksen di kiri (item aktif).
    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Warnai sebagai aksi destruktif.
    #[must_use]
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    /// Tampilkan panah submenu di kanan.
    #[must_use]
    pub fn submenu(mut self, submenu: bool) -> Self {
        self.submenu = submenu;
        self
    }

    base_builder!();
}

impl RenderOnce for MenuItem {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let selected = self.base.selected;
        let fg = if self.danger {
            c.danger
        } else if selected {
            c.text
        } else {
            c.text_secondary
        };
        let el = div()
            .id(self.base.id.clone())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(theme.spacing.lg))
            .h(px(theme.metrics.menu_item_height))
            .px(px(theme.spacing.xl))
            .mx(px(theme.spacing.sm))
            .rounded(px(theme.radius.md))
            .bg(if selected {
                c.selected_bg
            } else {
                transparent(c.surface)
            })
            .border_1()
            .border_color(transparent(c.border))
            .text_size(px(theme.type_scale.small))
            .font_family(theme.ui_font.clone())
            .text_color(fg)
            .child(
                div()
                    .flex_none()
                    .w(px(theme.spacing.xxl))
                    .text_color(c.accent)
                    .child(if self.checked { "✓" } else { "" }),
            )
            .when_some(self.glyph, |el, glyph| {
                el.child(div().flex_none().text_color(c.text_muted).child(glyph))
            })
            .child(div().flex_1().truncate().child(self.label))
            .when_some(self.shortcut, |el, shortcut| {
                el.child(
                    div()
                        .flex_none()
                        .text_size(px(theme.type_scale.micro))
                        .text_color(c.text_muted)
                        .child(shortcut),
                )
            })
            .when(self.submenu, |el| {
                el.child(div().flex_none().text_color(c.text_muted).child("›"))
            });
        interactive(
            self.base,
            el,
            Cursor::Pointer,
            if self.danger {
                c.danger_bg
            } else {
                c.surface_hover
            },
            c.surface_active,
        )
    }
}

/// Panel menu terangkat yang menampung [`MenuItem`] dan pemisah.
/// Posisi panel (absolut, jangkar) diatur host; komponen ini menggambar
/// permukaan, garis tepi, radius, dan bayangannya.
#[derive(IntoElement)]
pub struct Menu {
    base: Base,
    items: Vec<AnyElement>,
    min_width: f32,
}

impl Menu {
    /// Panel menu kosong ber-id `id`.
    #[must_use]
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            base: Base::new(id),
            items: Vec::new(),
            min_width: 220.0,
        }
    }

    /// Tambahkan satu item/pemisah ke panel.
    #[must_use]
    pub fn item(mut self, item: impl IntoElement) -> Self {
        self.items.push(item.into_any_element());
        self
    }

    /// Lebar minimum panel dalam px.
    #[must_use]
    pub fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = min_width;
        self
    }

    /// Tema panel; item di dalamnya membawa temanya sendiri.
    #[must_use]
    pub fn theme(mut self, theme: Theme) -> Self {
        self.base.theme = theme;
        self
    }
}

impl RenderOnce for Menu {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        div()
            .id(self.base.id.clone())
            .flex()
            .flex_col()
            .min_w(px(self.min_width))
            .py(px(theme.spacing.sm))
            .rounded(px(theme.radius.lg))
            .bg(c.surface_raised)
            .border_1()
            .border_color(c.border_strong)
            .shadow(vec![BoxShadow {
                color: c.shadow,
                offset: Point {
                    x: px(0.0),
                    y: px(theme.spacing.sm),
                },
                blur_radius: px(theme.spacing.xxxl),
                spread_radius: px(0.0),
                inset: false,
            }])
            .children(self.items)
    }
}
