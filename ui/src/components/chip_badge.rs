//! Chip pilihan dan badge penanda.

use gpui::{div, prelude::*, px, App, ClickEvent, FontWeight, SharedString, Window};

use super::base::{base_builder, interactive, Base, ClickHandler, Cursor, FocusRing, Tone};

/// Chip pill yang bisa dipilih dan/atau dihapus (filter, environment,
/// tag). Keadaan terpilih memakai latar aksen lembut.
#[derive(IntoElement)]
pub struct Chip {
    base: Base,
    label: SharedString,
    glyph: Option<SharedString>,
    tone: Tone,
    on_remove: Option<ClickHandler>,
}

impl Chip {
    /// Chip baru ber-id `id` dengan label `label`.
    #[must_use]
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let mut chip = Self {
            base: Base::new(id),
            label: label.into(),
            glyph: None,
            tone: Tone::Neutral,
            on_remove: None,
        };
        // Chip terpilih sudah berpenanda latar aksen; cincin fokus
        // penuh akan menetap sebagai kotak neon sesudah klik.
        chip.base.focus_ring = FocusRing::Subtle;
        chip
    }

    /// Tambahkan glyph ikon di kiri label.
    #[must_use]
    pub fn glyph(mut self, glyph: impl Into<SharedString>) -> Self {
        self.glyph = Some(glyph.into());
        self
    }

    /// Atur nada warna chip.
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Tampilkan tombol × dan pasang penangan penghapusannya.
    #[must_use]
    pub fn on_remove(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_remove = Some(Box::new(handler));
        self
    }

    base_builder!();
}

impl RenderOnce for Chip {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let (bg, fg, border) = if self.base.selected {
            (c.accent_bg, c.accent, c.border_strong)
        } else {
            (
                self.tone.background(&theme),
                self.tone.foreground(&theme),
                c.border,
            )
        };
        let remove = self.on_remove.map(|handler| {
            div()
                .id(SharedString::from(format!("{}-remove", self.base.id)))
                .flex_none()
                .px(px(theme.spacing.xxs))
                .rounded(px(theme.radius.pill))
                .text_color(c.text_muted)
                .hover(|s| s.bg(c.surface_hover).text_color(c.text))
                .on_click(move |event, window, cx| handler(event, window, cx))
                .child("×")
        });
        let el = div()
            .id(self.base.id.clone())
            .flex()
            .flex_row()
            .items_center()
            // Shrink-wrap: chip tidak meregang memenuhi induk flex_col
            // (mis. chip seksi dialog) maupun flex_row.
            .self_start()
            .flex_none()
            .max_w_full()
            .gap(px(theme.spacing.sm))
            .h(px(theme.metrics.chip_height))
            .px(px(theme.spacing.lg))
            .rounded(px(theme.radius.pill))
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_size(px(theme.type_scale.small))
            .font_family(theme.ui_font.clone())
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .when_some(self.glyph, |el, glyph| {
                el.child(div().flex_none().child(glyph))
            })
            .child(div().min_w_0().truncate().child(self.label))
            .when_some(remove, gpui::ParentElement::child);
        interactive(
            self.base,
            el,
            Cursor::Pointer,
            c.surface_hover,
            c.surface_active,
        )
    }
}

/// Badge kecil penanda status atau jumlah. Tidak interaktif secara
/// semantik, tetapi tetap menerima keadaan bersama agar bisa diberi
/// tooltip dan klik bila host membutuhkannya.
#[derive(IntoElement)]
pub struct Badge {
    base: Base,
    label: SharedString,
    tone: Tone,
    dot: bool,
}

impl Badge {
    /// Badge baru ber-id `id` dengan label `label`.
    #[must_use]
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let mut badge = Self {
            base: Base::new(id),
            label: label.into(),
            tone: Tone::Neutral,
            dot: false,
        };
        // Badge penanda, bukan kontrol: keluar dari urutan Tab dan
        // tanpa cincin fokus, kecuali host mengaktifkannya lagi lewat
        // `.tab_index(0).focus_ring(FocusRing::Accent)`.
        badge.base.tab_index = -1;
        badge.base.focus_ring = FocusRing::None;
        badge
    }

    /// Badge jumlah dari angka `count`; di atas 99 ditampilkan "99+".
    #[must_use]
    pub fn count(id: impl Into<SharedString>, count: usize) -> Self {
        let label = if count > 99 {
            "99+".to_string()
        } else {
            count.to_string()
        };
        Self::new(id, label)
    }

    /// Atur nada warna badge.
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Tampilkan titik status di kiri label.
    #[must_use]
    pub fn dot(mut self, dot: bool) -> Self {
        self.dot = dot;
        self
    }

    base_builder!();
}

impl RenderOnce for Badge {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let fg = if self.base.selected {
            c.accent
        } else {
            self.tone.foreground(&theme)
        };
        let bg = if self.base.selected {
            c.accent_bg
        } else {
            self.tone.background(&theme)
        };
        let el = div()
            .id(self.base.id.clone())
            .flex()
            .flex_row()
            .items_center()
            // Shrink-wrap: badge tidak meregang selebar panel saat
            // diletakkan langsung di induk flex_col.
            .self_start()
            .flex_none()
            .max_w_full()
            .gap(px(theme.spacing.sm))
            .h(px(theme.spacing.xxxl))
            .px(px(theme.spacing.md))
            .rounded(px(theme.radius.pill))
            .bg(bg)
            .border_1()
            .border_color(bg)
            .text_size(px(theme.type_scale.micro))
            .font_family(theme.ui_font.clone())
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(fg)
            .when(self.dot, |el| {
                el.child(
                    div()
                        .flex_none()
                        .size(px(theme.spacing.md))
                        .rounded(px(theme.radius.pill))
                        .bg(fg),
                )
            })
            .child(div().min_w_0().truncate().child(self.label));
        interactive(self.base, el, Cursor::Default, bg, bg)
    }
}
