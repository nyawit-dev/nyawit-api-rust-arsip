//! Empty state, pemisah, dan baris key-value.

use gpui::{div, prelude::*, px, AnyElement, App, FontWeight, SharedString, Window};

use super::base::{base_builder, interactive, transparent, Base, Cursor, Tone};
use crate::theme::Theme;

/// Keadaan kosong: glyph besar redup, judul, penjelasan, dan aksi
/// opsional (mis. tombol "Buat request pertama").
#[derive(IntoElement)]
pub struct EmptyState {
    base: Base,
    glyph: SharedString,
    title: SharedString,
    description: Option<SharedString>,
    action: Option<AnyElement>,
}

impl EmptyState {
    /// Empty state baru ber-id `id`, glyph `glyph`, dan judul `title`.
    pub fn new(
        id: impl Into<SharedString>,
        glyph: impl Into<SharedString>,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            base: Base::new(id),
            glyph: glyph.into(),
            title: title.into(),
            description: None,
            action: None,
        }
    }

    /// Teks penjelasan redup di bawah judul.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Elemen aksi di bawah penjelasan, biasanya satu tombol.
    #[must_use]
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    base_builder!();
}

impl RenderOnce for EmptyState {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let el = div()
            .id(self.base.id.clone())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(theme.spacing.lg))
            .flex_1()
            .px(px(theme.spacing.xxxl))
            .py(px(theme.spacing.xxxl))
            .bg(transparent(c.panel_bg))
            .border_1()
            .border_color(transparent(c.border))
            .font_family(theme.ui_font.clone())
            .child(
                div()
                    .text_size(px(theme.type_scale.heading * 2.0))
                    .text_color(c.text_disabled)
                    .child(self.glyph),
            )
            .child(
                div()
                    .text_size(px(theme.type_scale.title))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.text_secondary)
                    .child(self.title),
            )
            .when_some(self.description, |el, description| {
                el.child(
                    div()
                        .text_size(px(theme.type_scale.body))
                        .text_color(c.text_muted)
                        .child(description),
                )
            })
            .when_some(self.action, |el, action| {
                el.child(div().pt(px(theme.spacing.lg)).child(action))
            });
        interactive(
            self.base,
            el,
            Cursor::Default,
            transparent(c.panel_bg),
            transparent(c.panel_bg),
        )
    }
}

/// Arah garis pemisah.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DividerOrientation {
    /// Garis mendatar selebar induk.
    #[default]
    Horizontal,
    /// Garis tegak setinggi induk.
    Vertical,
}

/// Garis pemisah halus, opsional berlabel di tengah (pemisah seksi).
#[derive(IntoElement)]
pub struct Divider {
    theme: Theme,
    orientation: DividerOrientation,
    label: Option<SharedString>,
}

impl Divider {
    /// Pemisah mendatar tanpa label, tema Hutan Malam.
    #[must_use]
    pub fn new() -> Self {
        Self {
            theme: Theme::hutan_malam(),
            orientation: DividerOrientation::Horizontal,
            label: None,
        }
    }

    /// Pemisah tegak untuk toolbar dan status bar.
    #[must_use]
    pub fn vertical() -> Self {
        Self {
            orientation: DividerOrientation::Vertical,
            ..Self::new()
        }
    }

    /// Label kecil di tengah garis mendatar.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Pakai tema token lain selain Hutan Malam bawaan.
    #[must_use]
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }
}

impl Default for Divider {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Divider {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.theme.clone();
        let c = theme.colors;
        match self.orientation {
            DividerOrientation::Vertical => div()
                .flex_none()
                .w(px(theme.metrics.border_width))
                .h_full()
                .mx(px(theme.spacing.sm))
                .bg(c.border_subtle)
                .into_any_element(),
            DividerOrientation::Horizontal => div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.lg))
                .w_full()
                .my(px(theme.spacing.sm))
                .child(
                    div()
                        .flex_1()
                        .h(px(theme.metrics.border_width))
                        .bg(c.border_subtle),
                )
                .when_some(self.label, |el, label| {
                    el.child(
                        div()
                            .text_size(px(theme.type_scale.micro))
                            .font_family(theme.ui_font.clone())
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_muted)
                            .child(label),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h(px(theme.metrics.border_width))
                            .bg(c.border_subtle),
                    )
                })
                .into_any_element(),
        }
    }
}

/// Baris key-value 24px untuk panel detail dan environment: kunci redup
/// berlebar tetap, nilai monospace yang bisa diwarnai nada (mis. amber
/// untuk variabel), dan tombol salin opsional di kanan.
#[derive(IntoElement)]
pub struct KvRow {
    base: Base,
    key: SharedString,
    value: SharedString,
    key_width: f32,
    value_tone: Tone,
    mono_value: bool,
}

impl KvRow {
    /// Baris baru ber-id `id` dengan kunci `key` dan nilai `value`.
    pub fn new(
        id: impl Into<SharedString>,
        key: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        Self {
            base: Base::new(id),
            key: key.into(),
            value: value.into(),
            key_width: 140.0,
            value_tone: Tone::Neutral,
            mono_value: true,
        }
    }

    /// Lebar kolom kunci dalam px.
    #[must_use]
    pub fn key_width(mut self, key_width: f32) -> Self {
        self.key_width = key_width;
        self
    }

    /// Nada warna nilai; `Tone::Variable` untuk nilai variabel amber.
    #[must_use]
    pub fn value_tone(mut self, tone: Tone) -> Self {
        self.value_tone = tone;
        self
    }

    /// Gunakan huruf monospace untuk nilai (bawaan) atau huruf UI.
    #[must_use]
    pub fn mono_value(mut self, mono: bool) -> Self {
        self.mono_value = mono;
        self
    }

    base_builder!();
}

impl RenderOnce for KvRow {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let value_color = if self.value_tone == Tone::Neutral {
            c.text
        } else {
            self.value_tone.foreground(&theme)
        };
        let value_font = if self.mono_value {
            theme.mono_font.clone()
        } else {
            theme.ui_font.clone()
        };
        let el = div()
            .id(self.base.id.clone())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(theme.spacing.xxl))
            .h(px(theme.metrics.kv_row_height))
            .px(px(theme.spacing.lg))
            .rounded(px(theme.radius.md))
            .bg(if self.base.selected {
                c.selected_bg
            } else {
                transparent(c.surface)
            })
            .border_1()
            .border_color(transparent(c.border))
            .text_size(px(theme.type_scale.small))
            .font_family(theme.ui_font.clone())
            .child(
                div()
                    .flex_none()
                    .w(px(self.key_width))
                    .truncate()
                    .text_color(c.text_muted)
                    .child(self.key),
            )
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .font_family(value_font)
                    .text_color(value_color)
                    .child(self.value),
            );
        interactive(
            self.base,
            el,
            Cursor::Text,
            c.surface_hover,
            c.surface_active,
        )
    }
}
