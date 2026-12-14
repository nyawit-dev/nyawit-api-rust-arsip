//! Komponen sebagai struct ("class") ala Voyager/Compose:
//! props disimpan di struct, dibangun dengan builder, lalu
//! `render(theme)` menghasilkan elemen GPUI. Ini membungkus
//! fungsi komponen lama di `components.rs` (yang tetap jadi
//! mesin dispatch style) agar pemanggil baru menulis
//! `Button::new("id", "Label").icon(..).disabled(..).render(&theme)`
//! bukan daftar argumen posisional panjang.
//!
//! Belajar: di Kotlin/Voyager komponen = class dengan properti;
//! di Rust padanannya struct + trait `Component` + builder
//! method yang mengembalikan `Self`.

use gpui::{prelude::*, Context, Div, ElementId, SharedString, Stateful};

use crate::components::TextField;

use crate::components::{self, ButtonVariant};
use crate::icons::Icon;
use crate::Theme;

/// Kontrak komponen: props di struct, render murni dari tema.
/// Handler klik tetap dipasang pemanggil pada hasil render
/// (`on_mouse_down`), komponen tidak tahu logika aplikasi.
pub trait Component {
    type Output;
    fn render(&self, theme: &Theme) -> Self::Output;
}

/// Tombol berikon dengan state disabled + `tab_index`.
pub struct Button {
    id: ElementId,
    label: SharedString,
    variant: ButtonVariant,
    icon: Option<Icon>,
    disabled: bool,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: ButtonVariant::Tonal,
            icon: None,
            disabled: false,
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Component for Button {
    type Output = Stateful<Div>;

    fn render(&self, theme: &Theme) -> Self::Output {
        let element = components::button(
            theme,
            self.id.clone(),
            self.variant,
            self.icon,
            self.label.clone(),
        );
        if self.disabled {
            // Disabled: redup, tidak masuk urutan Tab, kursor
            // bukan pointer. Handler pemanggil wajib memeriksa
            // kondisi yang sama (GPUI tidak memblokir klik).
            element.opacity(0.45).tab_index(-1)
        } else {
            element.tab_index(0)
        }
    }
}

/// Item navigation rail (ikon + label kecil + indikator aktif).
pub struct NavRailItem {
    id: ElementId,
    icon: Icon,
    label: SharedString,
    active: bool,
}

impl NavRailItem {
    pub fn new(id: impl Into<ElementId>, icon: Icon, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            active: false,
        }
    }

    #[must_use]
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
}

impl Component for NavRailItem {
    type Output = Stateful<Div>;

    fn render(&self, theme: &Theme) -> Self::Output {
        components::with_tooltip(
            components::navigation_rail_item(
                theme,
                self.id.clone(),
                self.icon,
                self.label.clone(),
                self.active,
            ),
            theme,
            self.label.clone(),
        )
        .tab_index(0)
    }
}

/// Chip filter (terpilih ditandai check oleh style aktif).
pub struct Chip {
    id: ElementId,
    label: SharedString,
    selected: bool,
    disabled: bool,
}

impl Chip {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            selected: false,
            disabled: false,
        }
    }

    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Component for Chip {
    type Output = Stateful<Div>;

    fn render(&self, theme: &Theme) -> Self::Output {
        let element =
            components::filter_chip(theme, self.id.clone(), self.label.clone(), self.selected);
        if self.disabled {
            element.opacity(0.45).tab_index(-1)
        } else {
            element.tab_index(0)
        }
    }
}

/// Judul seksi berikon.
pub struct SectionTitle {
    icon: Icon,
    label: String,
}

impl SectionTitle {
    pub fn new(icon: Icon, label: impl Into<String>) -> Self {
        Self {
            icon,
            label: label.into(),
        }
    }
}

impl Component for SectionTitle {
    type Output = Div;

    fn render(&self, theme: &Theme) -> Self::Output {
        components::section_title(theme, self.icon, &self.label)
    }
}

/// Keadaan kosong bersama (ikon + judul + detail).
pub struct EmptyState {
    icon: Icon,
    title: String,
    detail: String,
}

impl EmptyState {
    pub fn new(icon: Icon, title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            icon,
            title: title.into(),
            detail: detail.into(),
        }
    }
}

impl Component for EmptyState {
    type Output = Div;

    fn render(&self, theme: &Theme) -> Self::Output {
        components::empty_state(theme, self.icon, &self.title, &self.detail)
    }
}

/// View feature yang menerima tema live dari shell: satu
/// implementasi `apply_theme` bersama, feature hanya menunjuk
/// slot temanya (pengganti salinan `set_theme` di 11 feature).
pub trait ThemedView {
    fn theme_mut(&mut self) -> &mut Theme;

    fn apply_theme(&mut self, theme: Theme, cx: &mut Context<Self>)
    where
        Self: Sized + 'static,
    {
        *self.theme_mut() = theme;
        cx.notify();
    }
}

/// Text field bersama sebagai struct builder (props + render).
pub struct Field<'a> {
    id: ElementId,
    label: &'a str,
    value: &'a str,
    active: bool,
    leading: Option<Icon>,
    multiline: bool,
    disabled: bool,
    cursor: Option<crate::TextCursor>,
}

impl<'a> Field<'a> {
    pub fn new(id: impl Into<ElementId>, label: &'a str, value: &'a str, active: bool) -> Self {
        Self {
            id: id.into(),
            label,
            value,
            active,
            leading: None,
            multiline: false,
            disabled: false,
            cursor: None,
        }
    }

    #[must_use]
    pub fn leading(mut self, icon: Icon) -> Self {
        self.leading = Some(icon);
        self
    }

    #[must_use]
    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    /// Seleksi + bar kursor field aktif (highlight sungguhan).
    #[must_use]
    pub fn cursor(mut self, cursor: crate::TextCursor) -> Self {
        self.cursor = Some(cursor);
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Component for Field<'_> {
    type Output = Stateful<Div>;

    fn render(&self, theme: &Theme) -> Self::Output {
        let mut spec = TextField::new(self.label, self.value, self.active);
        spec.leading = self.leading;
        spec.multiline = self.multiline;
        if let Some(cursor) = &self.cursor {
            spec.set_cursor(cursor);
        }
        let element = components::outlined_text_field(theme, self.id.clone(), &spec);
        if self.disabled {
            element.opacity(0.45).tab_index(-1)
        } else {
            element.tab_index(0)
        }
    }
}
