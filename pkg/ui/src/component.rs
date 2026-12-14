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

use gpui::{ClickEvent, Context, Div, ElementId, SharedString, Stateful, Window};

use crate::components::TextField;

use crate::components::{self, ButtonVariant, ControlSize, IconButtonVariant};
use crate::icons::Icon;
use crate::Theme;

/// Kontrak komponen: props di struct, render murni dari tema.
/// Handler aktivasi dipasang pemanggil pada hasil render lewat
/// `on_click`/`render_activate` (mouse + Enter/Space saat
/// terfokus, dipetakan GPUI), bukan `on_mouse_down`.
pub trait Component {
    type Output;
    fn render(&self, theme: &Theme) -> Self::Output;
}

/// Komponen interaktif yang bisa diaktivasi mouse + keyboard:
/// `render_activate` memasang handler lewat `on_click` GPUI,
/// yang menerima klik mouse dan Enter/Space saat elemen
/// terfokus (`tab_index` dari renderer). Ini jalur baku untuk
/// Button/IconButton/Chip/NavRailItem.
pub trait ActivatableComponent: Component<Output = Stateful<Div>> {
    fn render_activate<V: 'static>(
        &self,
        theme: &Theme,
        cx: &mut Context<V>,
        handler: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
    ) -> Stateful<Div> {
        components::on_activate(self.render(theme), cx, handler)
    }
}

impl ActivatableComponent for Button {}
impl ActivatableComponent for IconButton {}
impl ActivatableComponent for NavRailItem {}
impl ActivatableComponent for Chip {}

/// Tombol berikon dengan state disabled + `tab_index`.
pub struct Button {
    id: ElementId,
    label: SharedString,
    variant: ButtonVariant,
    icon: Option<Icon>,
    size: ControlSize,
    disabled: bool,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: ButtonVariant::Tonal,
            icon: None,
            size: ControlSize::Md,
            disabled: false,
        }
    }

    #[must_use]
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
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
        // Disabled ditegakkan renderer: tanpa hover/active/
        // cursor-pointer, keluar urutan Tab. Handler pemanggil
        // tetap wajib memeriksa kondisi yang sama (GPUI tidak
        // memblokir klik).
        components::button_sized(
            theme,
            self.id.clone(),
            self.variant,
            self.icon,
            self.label.clone(),
            self.size,
            self.disabled,
        )
    }
}

/// Icon button 24x24 dengan tooltip wajib + disabled/size.
/// Tooltip adalah argumen konstruktor, bukan opsional, agar
/// tombol ikon-saja tidak pernah tanpa label aksesibel.
pub struct IconButton {
    id: ElementId,
    icon: Icon,
    tooltip: SharedString,
    variant: IconButtonVariant,
    selected: bool,
    size: ControlSize,
    disabled: bool,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: Icon, tooltip: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            tooltip: tooltip.into(),
            variant: IconButtonVariant::Standard,
            selected: false,
            size: ControlSize::Md,
            disabled: false,
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: IconButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    #[must_use]
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Component for IconButton {
    type Output = Stateful<Div>;

    fn render(&self, theme: &Theme) -> Self::Output {
        components::with_tooltip(
            components::icon_button_sized(
                theme,
                self.id.clone(),
                self.icon,
                self.variant,
                self.selected,
                self.size,
                self.disabled,
            ),
            theme,
            self.tooltip.clone(),
        )
    }
}

/// Item navigation rail (ikon + label kecil + indikator aktif).
pub struct NavRailItem {
    id: ElementId,
    icon: Icon,
    label: SharedString,
    active: bool,
    disabled: bool,
}

impl NavRailItem {
    pub fn new(id: impl Into<ElementId>, icon: Icon, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            active: false,
            disabled: false,
        }
    }

    #[must_use]
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Component for NavRailItem {
    type Output = Stateful<Div>;

    fn render(&self, theme: &Theme) -> Self::Output {
        components::with_tooltip(
            theme.style().nav_item_disabled(
                theme,
                self.id.clone(),
                crate::style::NavPlacement::Rail,
                self.icon,
                self.label.clone(),
                self.active,
                self.disabled,
            ),
            theme,
            self.label.clone(),
        )
    }
}

/// Chip filter (terpilih ditandai check oleh style aktif).
pub struct Chip {
    id: ElementId,
    label: SharedString,
    selected: bool,
    size: ControlSize,
    disabled: bool,
}

impl Chip {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            selected: false,
            size: ControlSize::Md,
            disabled: false,
        }
    }

    #[must_use]
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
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
        components::chip_sized(
            theme,
            self.id.clone(),
            None,
            self.label.clone(),
            self.selected,
            self.size,
            self.disabled,
        )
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
    compact: bool,
}

impl EmptyState {
    pub fn new(icon: Icon, title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            icon,
            title: title.into(),
            detail: detail.into(),
            compact: false,
        }
    }

    /// Varian ringkas untuk drawer/panel sempit.
    #[must_use]
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }
}

impl Component for EmptyState {
    type Output = Div;

    fn render(&self, theme: &Theme) -> Self::Output {
        if self.compact {
            components::empty_state_compact(theme, self.icon, &self.title, &self.detail)
        } else {
            components::empty_state(theme, self.icon, &self.title, &self.detail)
        }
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
#[allow(clippy::struct_excessive_bools)] // props presentasional
pub struct Field<'a> {
    id: ElementId,
    label: &'a str,
    value: &'a str,
    active: bool,
    leading: Option<Icon>,
    multiline: bool,
    compact: bool,
    fill: bool,
    placeholder: Option<&'a str>,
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
            compact: false,
            fill: false,
            placeholder: None,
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
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    #[must_use]
    pub fn fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }

    #[must_use]
    pub fn placeholder(mut self, placeholder: &'a str) -> Self {
        self.placeholder = Some(placeholder);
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
        spec.compact = self.compact;
        spec.fill = self.fill;
        spec.placeholder = self.placeholder;
        spec.disabled = self.disabled;
        if let Some(cursor) = &self.cursor {
            spec.set_cursor(cursor);
        }
        components::outlined_text_field(theme, self.id.clone(), &spec)
    }
}
