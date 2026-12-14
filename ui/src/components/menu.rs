//! Panel menu dan item menu.

use gpui::{
    anchored, deferred, div, point, prelude::*, px, Anchor, AnyElement, App, Bounds, BoxShadow,
    Pixels, Point, SharedString, Window,
};

use super::base::{base_builder, interactive, transparent, Base, Cursor, FocusRing};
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
        let mut item = Self {
            base: Base::new(id),
            label: label.into(),
            glyph: None,
            shortcut: None,
            checked: false,
            danger: false,
            submenu: false,
        };
        item.base.focus_ring = FocusRing::Subtle;
        item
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
            .flex_none()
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
            .child(div().flex_1().min_w_0().truncate().child(self.label))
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

/// Cara panel [`Menu`] dijangkarkan ke pemicunya. Koordinat adalah
/// koordinat jendela (seperti `ClickEvent::position` dan bounds elemen
/// pemicu yang dicatat host), bukan koordinat induk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuAnchor {
    /// Sudut kiri-atas menu tepat di titik ini, mis. posisi klik mouse
    /// untuk menu konteks. Menu bergeser/berbalik sudut bila menabrak
    /// tepi jendela.
    AtPoint(Point<Pixels>),
    /// Menu di bawah elemen pemicu, tepi kiri sejajar. Berbalik ke atas
    /// pemicu bila tidak muat di bawah.
    Below(Bounds<Pixels>),
    /// Menu di bawah elemen pemicu, tepi kanan sejajar; untuk pemicu di
    /// sisi kanan (mis. chip environment). Berbalik ke atas bila perlu.
    BelowRight(Bounds<Pixels>),
    /// Menu di atas elemen pemicu, tepi kiri sejajar.
    Above(Bounds<Pixels>),
    /// Menu di kanan elemen pemicu, tepi atas sejajar; untuk submenu.
    /// Berbalik ke kiri pemicu bila tidak muat di kanan.
    RightOf(Bounds<Pixels>),
}

impl MenuAnchor {
    /// Sudut menu dan sudut target yang dipertemukan, untuk
    /// `gpui::anchored().anchor(..).attach(..)`.
    fn corners(self) -> Option<(Anchor, Anchor, Bounds<Pixels>)> {
        match self {
            Self::AtPoint(_) => None,
            Self::Below(bounds) => Some((Anchor::TopLeft, Anchor::BottomLeft, bounds)),
            Self::BelowRight(bounds) => Some((Anchor::TopRight, Anchor::BottomRight, bounds)),
            Self::Above(bounds) => Some((Anchor::BottomLeft, Anchor::TopLeft, bounds)),
            Self::RightOf(bounds) => Some((Anchor::TopLeft, Anchor::TopRight, bounds)),
        }
    }

    /// Offset bawaan dari pemicu (celah kecil), sebelum offset khusus
    /// host diterapkan. Tanda offset ikut berbalik saat menu berbalik
    /// sisi, ditangani `gpui::anchored`.
    fn default_offset(self, gap: f32) -> Point<Pixels> {
        match self {
            Self::AtPoint(_) => point(px(0.0), px(0.0)),
            Self::Below(_) | Self::BelowRight(_) => point(px(0.0), px(gap)),
            Self::Above(_) => point(px(0.0), px(-gap)),
            Self::RightOf(_) => point(px(gap), px(0.0)),
        }
    }
}

/// Panel menu terangkat yang menampung [`MenuItem`] dan pemisah.
///
/// Tanpa jangkar, panel digambar di tempatnya dalam tata letak (host
/// mengatur posisi absolut sendiri). Dengan `.anchored_below(bounds)`,
/// `.anchored_at(point)`, dan sejenisnya, panel digambar sebagai
/// overlay `deferred + anchored`: menempel pada pemicu, berbalik sisi
/// bila menabrak tepi jendela, dan tidak lagi selalu muncul di pojok
/// kiri atas. Host cukup mencatat bounds/posisi klik pemicu saat menu
/// dibuka, lalu mengopernya ke builder jangkar.
#[derive(IntoElement)]
pub struct Menu {
    base: Base,
    items: Vec<AnyElement>,
    min_width: f32,
    max_height: f32,
    anchor: Option<MenuAnchor>,
    anchor_offset: Option<Point<Pixels>>,
}

impl Menu {
    /// Panel menu kosong ber-id `id`.
    #[must_use]
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            base: Base::new(id),
            items: Vec::new(),
            min_width: 220.0,
            max_height: 420.0,
            anchor: None,
            anchor_offset: None,
        }
    }

    /// Tambahkan satu item/pemisah ke panel.
    #[must_use]
    pub fn item(mut self, item: impl IntoElement) -> Self {
        self.items.push(item.into_any_element());
        self
    }

    /// Tambahkan banyak item sekaligus dari vec yang sudah dibangun host.
    #[must_use]
    pub fn items(mut self, items: Vec<AnyElement>) -> Self {
        self.items.extend(items);
        self
    }

    /// Lebar minimum panel dalam px.
    #[must_use]
    pub fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = min_width;
        self
    }

    /// Tinggi maksimum panel dalam px; item selebihnya di-scroll vertikal.
    #[must_use]
    pub fn max_height(mut self, max_height: f32) -> Self {
        self.max_height = max_height;
        self
    }

    /// Jangkar menu dengan [`MenuAnchor`] eksplisit.
    #[must_use]
    pub fn anchor(mut self, anchor: MenuAnchor) -> Self {
        self.anchor = Some(anchor);
        self
    }

    /// Menu konteks di titik klik (koordinat jendela).
    #[must_use]
    pub fn anchored_at(self, position: Point<Pixels>) -> Self {
        self.anchor(MenuAnchor::AtPoint(position))
    }

    /// Menu dropdown di bawah bounds pemicu, tepi kiri sejajar.
    #[must_use]
    pub fn anchored_below(self, trigger: Bounds<Pixels>) -> Self {
        self.anchor(MenuAnchor::Below(trigger))
    }

    /// Menu dropdown di bawah bounds pemicu, tepi kanan sejajar.
    #[must_use]
    pub fn anchored_below_right(self, trigger: Bounds<Pixels>) -> Self {
        self.anchor(MenuAnchor::BelowRight(trigger))
    }

    /// Menu di atas bounds pemicu, tepi kiri sejajar.
    #[must_use]
    pub fn anchored_above(self, trigger: Bounds<Pixels>) -> Self {
        self.anchor(MenuAnchor::Above(trigger))
    }

    /// Submenu di kanan bounds item pemicu, tepi atas sejajar.
    #[must_use]
    pub fn anchored_right_of(self, trigger: Bounds<Pixels>) -> Self {
        self.anchor(MenuAnchor::RightOf(trigger))
    }

    /// Ganti offset bawaan dari pemicu dengan offset khusus ini.
    #[must_use]
    pub fn anchor_offset(mut self, offset: Point<Pixels>) -> Self {
        self.anchor_offset = Some(offset);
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
        let panel = div()
            .id(self.base.id.clone())
            .flex()
            .flex_col()
            .min_w(px(self.min_width))
            .max_h(px(self.max_height))
            .overflow_y_scroll()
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
            .children(self.items);
        let Some(anchor) = self.anchor else {
            return panel.into_any_element();
        };
        let offset = self
            .anchor_offset
            .unwrap_or_else(|| anchor.default_offset(theme.spacing.sm));
        let anchored = if let MenuAnchor::AtPoint(position) = anchor {
            anchored()
                .anchor(Anchor::TopLeft)
                .position(position)
                .offset(offset)
        } else {
            let (menu_corner, trigger_corner, trigger) =
                anchor.corners().expect("jangkar bounds punya sudut");
            anchored()
                .anchor(menu_corner)
                .attach(trigger, trigger_corner)
                .offset(offset)
        };
        // Deferred: panel digambar sesudah saudara-saudaranya sehingga
        // selalu di atas konten, di mana pun host memasangnya.
        deferred(anchored.child(panel))
            .with_priority(1)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{size, Bounds};

    fn trigger() -> Bounds<Pixels> {
        Bounds::new(point(px(100.0), px(50.0)), size(px(80.0), px(28.0)))
    }

    #[test]
    fn sudut_jangkar_menu_sesuai_sisi() {
        assert_eq!(
            MenuAnchor::Below(trigger()).corners(),
            Some((Anchor::TopLeft, Anchor::BottomLeft, trigger()))
        );
        assert_eq!(
            MenuAnchor::BelowRight(trigger()).corners(),
            Some((Anchor::TopRight, Anchor::BottomRight, trigger()))
        );
        assert_eq!(
            MenuAnchor::RightOf(trigger()).corners(),
            Some((Anchor::TopLeft, Anchor::TopRight, trigger()))
        );
        assert_eq!(MenuAnchor::AtPoint(point(px(1.0), px(2.0))).corners(), None);
    }

    #[test]
    fn offset_bawaan_jangkar_menjauhi_pemicu() {
        assert_eq!(
            MenuAnchor::Below(trigger()).default_offset(4.0),
            point(px(0.0), px(4.0))
        );
        assert_eq!(
            MenuAnchor::Above(trigger()).default_offset(4.0),
            point(px(0.0), px(-4.0))
        );
        assert_eq!(
            MenuAnchor::RightOf(trigger()).default_offset(4.0),
            point(px(4.0), px(0.0))
        );
    }
}
