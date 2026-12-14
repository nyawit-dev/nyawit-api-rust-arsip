//! Tombol teks dan tombol ikon.

use gpui::{div, prelude::*, px, FontWeight, SharedString};

use super::base::{base_builder, interactive, transparent, Base, Cursor};

/// Gaya visual tombol.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// Aksi utama: aksen penuh.
    Primary,
    /// Aksi standar: permukaan tema.
    #[default]
    Secondary,
    /// Tanpa latar sampai di-hover.
    Ghost,
    /// Garis tepi aksen, latar transparan.
    Outline,
    /// Aksi destruktif.
    Danger,
}

/// Ukuran tombol mengikuti metrik densitas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    /// 24px, untuk toolbar padat.
    Small,
    /// 28px, ukuran standar.
    #[default]
    Medium,
}

/// Tombol teks Voyager-like: struct + builder, digambar sekali pakai
/// lewat `RenderOnce`. Mendukung ikon glyph di kiri, keadaan loading,
/// dan seluruh keadaan bersama (hover/active/focus/disabled/selected).
#[derive(IntoElement)]
pub struct Button {
    base: Base,
    label: SharedString,
    glyph: Option<SharedString>,
    variant: ButtonVariant,
    size: ButtonSize,
    loading: bool,
}

impl Button {
    /// Tombol baru ber-id `id` dengan label `label`.
    #[must_use]
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            base: Base::new(id),
            label: label.into(),
            glyph: None,
            variant: ButtonVariant::default(),
            size: ButtonSize::default(),
            loading: false,
        }
    }

    /// Tambahkan glyph ikon (karakter Unicode) di kiri label.
    #[must_use]
    pub fn glyph(mut self, glyph: impl Into<SharedString>) -> Self {
        self.glyph = Some(glyph.into());
        self
    }

    /// Atur gaya visual tombol.
    #[must_use]
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Atur ukuran tombol.
    #[must_use]
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Keadaan loading: glyph berputar diganti penanda dan klik dimatikan.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    base_builder!();
}

impl RenderOnce for Button {
    fn render(self, _window: &mut gpui::Window, _cx: &mut gpui::App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let m = theme.metrics;
        let height = match self.size {
            ButtonSize::Small => m.button_height_sm,
            ButtonSize::Medium => m.button_height,
        };
        let (bg, fg, border, hover, active) = match self.variant {
            ButtonVariant::Primary => (
                c.accent,
                c.on_accent,
                c.accent,
                c.accent_hover,
                c.accent_active,
            ),
            ButtonVariant::Secondary => {
                if self.base.selected {
                    (
                        c.selected_bg,
                        c.accent,
                        c.border_strong,
                        c.surface_hover,
                        c.surface_active,
                    )
                } else {
                    (
                        c.surface,
                        c.text,
                        c.border,
                        c.surface_hover,
                        c.surface_active,
                    )
                }
            }
            ButtonVariant::Ghost => (
                transparent(c.surface),
                c.text_secondary,
                transparent(c.border),
                c.surface_hover,
                c.surface_active,
            ),
            ButtonVariant::Outline => (
                transparent(c.surface),
                c.accent,
                c.border_strong,
                c.accent_bg,
                c.selected_bg,
            ),
            ButtonVariant::Danger => (c.danger_bg, c.danger, c.danger_bg, c.danger, c.danger_hover),
        };
        let mut base = self.base;
        if self.loading {
            base.disabled = true;
        }
        let glyph = if self.loading {
            Some(SharedString::from("⟳"))
        } else {
            self.glyph
        };
        let el = div()
            .id(base.id.clone())
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(px(theme.spacing.md))
            .h(px(height))
            .px(px(theme.spacing.xxl))
            .rounded(px(theme.radius.md))
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_size(px(theme.type_scale.body))
            .font_family(theme.ui_font.clone())
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .when_some(glyph, |el, glyph| el.child(div().child(glyph)))
            .child(self.label);
        interactive(base, el, Cursor::Pointer, hover, active)
    }
}

/// Tombol ikon persegi 24px. Glyph adalah karakter Unicode agar crate ini
/// tidak bergantung pada aset ikon; tooltip sangat dianjurkan karena
/// tombol ikon tidak berlabel teks.
#[derive(IntoElement)]
pub struct IconButton {
    base: Base,
    glyph: SharedString,
    danger: bool,
}

impl IconButton {
    /// Tombol ikon baru ber-id `id` dengan glyph `glyph`.
    #[must_use]
    pub fn new(id: impl Into<SharedString>, glyph: impl Into<SharedString>) -> Self {
        Self {
            base: Base::new(id),
            glyph: glyph.into(),
            danger: false,
        }
    }

    /// Warnai sebagai aksi destruktif saat hover.
    #[must_use]
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    base_builder!();
}

impl RenderOnce for IconButton {
    fn render(self, _window: &mut gpui::Window, _cx: &mut gpui::App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let (bg, fg, hover, active) = if self.base.selected {
            (c.selected_bg, c.accent, c.surface_hover, c.surface_active)
        } else if self.danger {
            (
                transparent(c.surface),
                c.text_secondary,
                c.danger_bg,
                c.danger_bg,
            )
        } else {
            (
                transparent(c.surface),
                c.text_secondary,
                c.surface_hover,
                c.surface_active,
            )
        };
        let el = div()
            .id(self.base.id.clone())
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .size(px(theme.metrics.icon_button_size))
            .rounded(px(theme.radius.md))
            .bg(bg)
            .border_1()
            .border_color(bg)
            .text_size(px(theme.type_scale.emphasis))
            .font_family(theme.ui_font.clone())
            .text_color(fg)
            .child(self.glyph);
        interactive(self.base, el, Cursor::Pointer, hover, active)
    }
}
