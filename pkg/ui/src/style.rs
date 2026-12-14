//! Sistem style tema seperti launcher-tv: tema BUKAN ganti warna.
//! Tiap style punya bahasa komponen sendiri — bentuk (radius),
//! ketebalan border, jenis shadow, indikator tab, indikator
//! navigasi, bentuk text field, backdrop, dan tipografi label —
//! di balik kontrak bersama [`ThemeStyle`].
//!
//! Fitur menerima `Theme` dari shell (state aplikasi) dan merender
//! lewat `theme.style()` / fungsi `components::*` yang men-dispatch
//! ke kontrak ini; fitur tidak boleh meng-hardcode komponen
//! Material 3. Registry [`style_of`] adalah `match` exhaustive:
//! menambah style baru memaksa semua komponennya didefinisikan.
//!
//! Style: Material3 (abu netral ala Bruno, aksen cyan halus,
//! radius kecil 4-6, font dasar 13), Glass (translusen, radius
//! besar), Brutalist (sudut keras, border tebal, shadow offset,
//! uppercase), Soft (neumorphic pill), Terminal (mono, kotak,
//! scanline, hijau/amber), `MinimalLight` (terang, hairline).

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    canvas, div, prelude::*, px, rgb, Bounds, BoxShadow, CursorStyle, Div, ElementId, FontWeight,
    Pixels, Rgba, SharedString, Stateful, Styled,
};

use crate::components::{ButtonVariant, CardVariant, ControlSize, IconButtonVariant, TextField};
use crate::icons::{icon, icon_size, Icon};
use crate::textedit::{line_col, line_selection_segments, mono_char_width};
use crate::theme::{font, mix, space, state_layer, typography, Theme, TypeStyle};
use crate::variables::highlighted_text_selected;

/// Identitas style; slug sama dengan `domain::ThemeStyle` di
/// settings.yaml (pemetaan exhaustive ada di shell app, pkg/ui
/// tidak bergantung domain).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StyleId {
    Material3,
    Glass,
    Brutalist,
    Soft,
    Terminal,
    MinimalLight,
}

impl StyleId {
    pub const ALL: [StyleId; 6] = [
        StyleId::Material3,
        StyleId::Glass,
        StyleId::Brutalist,
        StyleId::Soft,
        StyleId::Terminal,
        StyleId::MinimalLight,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            StyleId::Material3 => "material3",
            StyleId::Glass => "glass",
            StyleId::Brutalist => "brutalist",
            StyleId::Soft => "soft",
            StyleId::Terminal => "terminal",
            StyleId::MinimalLight => "minimal-light",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            StyleId::Material3 => "Material 3",
            StyleId::Glass => "Glass",
            StyleId::Brutalist => "Brutalist",
            StyleId::Soft => "Soft",
            StyleId::Terminal => "Terminal",
            StyleId::MinimalLight => "Minimal Light",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            StyleId::Material3 => {
                "Abu netral ala Bruno, aksen cyan halus, radius 4-6, indikator tab"
            }
            StyleId::Glass => "Lapisan translusen di atas aurora, radius besar, border lembut",
            StyleId::Brutalist => "Sudut keras, border 3px, shadow offset, label uppercase",
            StyleId::Soft => "Neumorphic: pill, shadow lembut luar dan dalam",
            StyleId::Terminal => "Mono di mana-mana, kotak, scanline, hijau/amber di hitam",
            StyleId::MinimalLight => "Permukaan terang, border hairline, radius kecil",
        }
    }

    pub fn from_slug(text: &str) -> Option<StyleId> {
        StyleId::ALL
            .into_iter()
            .find(|style| style.slug() == text.trim().to_ascii_lowercase())
    }
}

/// Bahasa shadow satu style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShadowKind {
    /// Elevasi Material 3 (`shadow_sm`/`md`/`lg`).
    Elevation,
    /// Glow lembut berwarna primary + highlight inset atas.
    GlassGlow,
    /// Shadow keras bergeser tanpa blur (brutalist).
    OffsetHard,
    /// Dua shadow lembut berlawanan arah (neumorphic).
    Neumorphic,
    /// Tanpa shadow (terminal).
    None,
    /// Garis bawah 1px sangat tipis (minimal).
    Hairline,
}

/// Bentuk tab aktif satu style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabKind {
    /// Garis indikator primary di bawah label (M3).
    Indicator,
    /// Pill translusen terisi (glass).
    Pill,
    /// Blok kotak terisi + border tebal (brutalist).
    Block,
    /// Pill cekung dengan shadow inset (soft).
    InsetPill,
    /// Teks mono berkurung siku `[ label ]` (terminal).
    Bracket,
    /// Garis bawah tipis 2px (minimal).
    Underline,
}

/// Bentuk item navigasi aktif satu style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NavKind {
    /// Indikator pill secondary-container (M3).
    Pill,
    /// Pill translusen + border lembut (glass).
    GlassPill,
    /// Blok kotak + border tebal (brutalist).
    BlockBar,
    /// Pill cekung shadow inset (soft).
    SoftInset,
    /// Kotak + bar kiri + prompt `>` (terminal).
    PromptBar,
    /// Bar kiri tipis + latar sangat muda (minimal).
    HairlineBar,
}

/// Bentuk text field satu style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldKind {
    /// Outlined/filled Material 3.
    Outlined,
    /// Translusen radius besar border lembut (glass).
    Glass,
    /// Kotak border tebal (brutalist).
    Boxed,
    /// Cekung shadow inset tanpa border (soft).
    Inset,
    /// Kotak hijau mono, label berprefix `>` (terminal).
    TerminalBox,
    /// Hanya garis bawah hairline (minimal).
    Underline,
}

/// Latar jendela satu style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BackdropKind {
    /// Obsidian polos (M3).
    Flat,
    /// Bola aurora cyan/violet di belakang lapisan kaca (glass).
    Aurora,
    /// Kertas krem + bar aksen tebal (brutalist).
    Paper,
    /// Wash lembut dua bola pastel (soft).
    SoftWash,
    /// Garis scanline horizontal (terminal).
    Scanlines,
    /// Terang polos + hairline atas (minimal).
    LightFlat,
}

/// Penempatan item navigasi: rail sempit atau drawer lebar.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavPlacement {
    Rail,
    Drawer,
}

/// Token densitas desktop rapat (terukur dari Bruno): satu
/// geometri untuk keenam style — densitas bukan pembeda style,
/// hanya radius/border/shadow/jenis komponen yang membedakan.
/// Semua tinggi kontrol render membaca token ini, tidak ada
/// lagi 40/56/32 hard-code di renderer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Density {
    pub button_h: f32,
    pub button_sm_h: f32,
    pub button_xs_h: f32,
    pub icon_button: f32,
    pub icon_button_sm: f32,
    pub icon_button_xs: f32,
    pub chip_h: f32,
    pub chip_sm_h: f32,
    pub field_h: f32,
    pub field_compact_h: f32,
    pub menu_item_h: f32,
    pub nav_row_h: f32,
    pub tab_h: f32,
    pub fab_h: f32,
    pub switch_w: f32,
    pub switch_h: f32,
    pub switch_thumb: f32,
    pub checkbox: f32,
    pub badge_h: f32,
    pub tree_row_h: f32,
    pub table_row_h: f32,
    pub status_bar_h: f32,
    pub title_bar_h: f32,
}

impl Density {
    pub const DESKTOP: Self = Self {
        button_h: 28.,
        button_sm_h: 24.,
        button_xs_h: 20.,
        icon_button: 24.,
        icon_button_sm: 22.,
        icon_button_xs: 20.,
        chip_h: 24.,
        chip_sm_h: 20.,
        field_h: 30.,
        field_compact_h: 24.,
        menu_item_h: 28.,
        nav_row_h: 32.,
        tab_h: 28.,
        fab_h: 32.,
        switch_w: 36.,
        switch_h: 20.,
        switch_thumb: 12.,
        checkbox: 14.,
        badge_h: 16.,
        tree_row_h: 26.,
        table_row_h: 35.,
        status_bar_h: 24.,
        title_bar_h: 36.,
    };

    pub fn button_height(self, size: ControlSize) -> f32 {
        match size {
            ControlSize::Md => self.button_h,
            ControlSize::Sm => self.button_sm_h,
            ControlSize::Xs => self.button_xs_h,
        }
    }

    pub fn icon_button_size(self, size: ControlSize) -> f32 {
        match size {
            ControlSize::Md => self.icon_button,
            ControlSize::Sm => self.icon_button_sm,
            ControlSize::Xs => self.icon_button_xs,
        }
    }

    pub fn chip_height(self, size: ControlSize) -> f32 {
        match size {
            ControlSize::Md => self.chip_h,
            ControlSize::Sm | ControlSize::Xs => self.chip_sm_h,
        }
    }
}

/// Token satu style: palet warna + bahasa komponen struktural.
/// Radius/border dalam px (f32) supaya bisa diuji bedanya.
#[derive(Clone, Copy)]
pub struct StyleTokens {
    pub palette: Theme,
    pub radius_button: f32,
    pub radius_card: f32,
    pub radius_chip: f32,
    pub radius_field: f32,
    pub radius_nav: f32,
    pub radius_fab: f32,
    pub border_width: f32,
    pub shadow: ShadowKind,
    pub tab: TabKind,
    pub nav: NavKind,
    pub field: FieldKind,
    pub backdrop: BackdropKind,
    pub uppercase_labels: bool,
    pub mono_labels: bool,
    pub translucent: bool,
    pub label_weight: FontWeight,
    pub density: Density,
}

impl StyleTokens {
    pub fn label_font(&self) -> &'static str {
        if self.mono_labels {
            font::MONO
        } else {
            font::SANS
        }
    }

    pub fn transform_label(&self, text: &str) -> String {
        if self.uppercase_labels {
            text.to_uppercase()
        } else {
            text.to_string()
        }
    }
}

/// Kontrak komponen satu style tema. Setiap style menyediakan
/// SEMUA komponen ini; fitur merender lewat kontrak, bukan
/// komponen Material 3 langsung.
pub trait ThemeStyle {
    fn id(&self) -> StyleId;
    fn tokens(&self) -> StyleTokens;
    fn button(
        &self,
        theme: &Theme,
        id: ElementId,
        variant: ButtonVariant,
        icon_kind: Option<Icon>,
        text: SharedString,
    ) -> Stateful<Div>;
    fn icon_button(
        &self,
        theme: &Theme,
        id: ElementId,
        icon_kind: Icon,
        variant: IconButtonVariant,
        selected: bool,
    ) -> Stateful<Div>;
    fn fab(
        &self,
        theme: &Theme,
        id: ElementId,
        icon_kind: Icon,
        text: SharedString,
    ) -> Stateful<Div>;
    fn chip(
        &self,
        theme: &Theme,
        id: ElementId,
        icon_kind: Option<Icon>,
        text: SharedString,
        selected: bool,
    ) -> Stateful<Div>;
    fn card(&self, theme: &Theme, variant: CardVariant) -> Div;
    fn panel(&self, theme: &Theme) -> Div;
    fn text_field(
        &self,
        theme: &Theme,
        id: ElementId,
        spec: &TextField<'_>,
        filled: bool,
    ) -> Stateful<Div>;
    fn tab(
        &self,
        theme: &Theme,
        id: ElementId,
        icon_kind: Option<Icon>,
        text: SharedString,
        selected: bool,
    ) -> Stateful<Div>;
    fn nav_item(
        &self,
        theme: &Theme,
        id: ElementId,
        placement: NavPlacement,
        icon_kind: Icon,
        text: SharedString,
        active: bool,
    ) -> Stateful<Div>;
    /// Akar jendela: latar + dekorasi backdrop style ini. Shell
    /// menambahkan isi sebagai child sesudahnya.
    fn backdrop(&self, theme: &Theme) -> Div;

    // Varian ukuran + disabled. Default cukup untuk style
    // eksternal (redup + keluar urutan Tab); keenam style
    // bawaan menimpa lewat makro agar disabled benar-benar
    // tanpa hover/active/cursor-pointer.
    #[allow(clippy::too_many_arguments)]
    fn button_sized(
        &self,
        theme: &Theme,
        id: ElementId,
        variant: ButtonVariant,
        icon_kind: Option<Icon>,
        text: SharedString,
        _size: ControlSize,
        disabled: bool,
    ) -> Stateful<Div> {
        apply_disabled(self.button(theme, id, variant, icon_kind, text), disabled)
    }

    #[allow(clippy::too_many_arguments)]
    fn icon_button_sized(
        &self,
        theme: &Theme,
        id: ElementId,
        icon_kind: Icon,
        variant: IconButtonVariant,
        selected: bool,
        _size: ControlSize,
        disabled: bool,
    ) -> Stateful<Div> {
        apply_disabled(
            self.icon_button(theme, id, icon_kind, variant, selected),
            disabled,
        )
    }

    fn fab_disabled(
        &self,
        theme: &Theme,
        id: ElementId,
        icon_kind: Icon,
        text: SharedString,
        disabled: bool,
    ) -> Stateful<Div> {
        apply_disabled(self.fab(theme, id, icon_kind, text), disabled)
    }

    #[allow(clippy::too_many_arguments)]
    fn chip_sized(
        &self,
        theme: &Theme,
        id: ElementId,
        icon_kind: Option<Icon>,
        text: SharedString,
        selected: bool,
        _size: ControlSize,
        disabled: bool,
    ) -> Stateful<Div> {
        apply_disabled(self.chip(theme, id, icon_kind, text, selected), disabled)
    }

    fn tab_disabled(
        &self,
        theme: &Theme,
        id: ElementId,
        icon_kind: Option<Icon>,
        text: SharedString,
        selected: bool,
        disabled: bool,
    ) -> Stateful<Div> {
        apply_disabled(self.tab(theme, id, icon_kind, text, selected), disabled)
    }

    #[allow(clippy::too_many_arguments)]
    fn nav_item_disabled(
        &self,
        theme: &Theme,
        id: ElementId,
        placement: NavPlacement,
        icon_kind: Icon,
        text: SharedString,
        active: bool,
        disabled: bool,
    ) -> Stateful<Div> {
        apply_disabled(
            self.nav_item(theme, id, placement, icon_kind, text, active),
            disabled,
        )
    }
}

/// Visual disabled bersama: redup, keluar urutan Tab, kursor
/// panah. Renderer bawaan juga melewatkan hover/active;
/// handler klik pemanggil tetap wajib memeriksa kondisi yang
/// sama (GPUI tidak memblokir klik).
pub fn apply_disabled(element: Stateful<Div>, disabled: bool) -> Stateful<Div> {
    if disabled {
        element
            .opacity(0.45)
            .tab_index(-1)
            .cursor(CursorStyle::Arrow)
    } else {
        element
    }
}

/// Kontrak state interaktif bersama: masuk urutan Tab +
/// focus-visible ring primary 1px (hanya navigasi keyboard,
/// bukan klik mouse) + tint latar; disabled = tanpa
/// tab/cursor-pointer. Hover/active dipasang renderer hanya
/// saat tidak disabled. Border transparan 1px dicadangkan
/// renderer agar ring tidak menggeser layout.
pub fn focusable(
    element: Stateful<Div>,
    theme: &Theme,
    bg: Rgba,
    fg: Rgba,
    disabled: bool,
) -> Stateful<Div> {
    if disabled {
        return apply_disabled(element, true);
    }
    let primary = theme.primary;
    element.tab_index(0).focus_visible(move |style| {
        style
            .border_1()
            .border_color(primary)
            .bg(mix(bg, fg, state_layer::FOCUS))
    })
}

/// Registry style: match exhaustive, style baru tidak bisa lolos
/// tanpa komponen lengkap.
pub fn style_of(id: StyleId) -> &'static dyn ThemeStyle {
    match id {
        StyleId::Material3 => &Material3Style,
        StyleId::Glass => &GlassStyle,
        StyleId::Brutalist => &BrutalistStyle,
        StyleId::Soft => &SoftStyle,
        StyleId::Terminal => &TerminalStyle,
        StyleId::MinimalLight => &MinimalLightStyle,
    }
}

pub fn all_styles() -> [&'static dyn ThemeStyle; 6] {
    StyleId::ALL.map(style_of)
}

pub struct Material3Style;
pub struct GlassStyle;
pub struct BrutalistStyle;
pub struct SoftStyle;
pub struct TerminalStyle;
pub struct MinimalLightStyle;

macro_rules! impl_theme_style {
    ($struct_name:ty, $id:expr, $tokens:expr) => {
        impl ThemeStyle for $struct_name {
            fn id(&self) -> StyleId {
                $id
            }
            fn tokens(&self) -> StyleTokens {
                $tokens
            }
            fn button(
                &self,
                theme: &Theme,
                id: ElementId,
                variant: ButtonVariant,
                icon_kind: Option<Icon>,
                text: SharedString,
            ) -> Stateful<Div> {
                render_button_sized(
                    &self.tokens(),
                    theme,
                    id,
                    variant,
                    icon_kind,
                    &text,
                    ControlSize::Md,
                    false,
                )
            }
            fn icon_button(
                &self,
                theme: &Theme,
                id: ElementId,
                icon_kind: Icon,
                variant: IconButtonVariant,
                selected: bool,
            ) -> Stateful<Div> {
                render_icon_button_sized(
                    &self.tokens(),
                    theme,
                    id,
                    icon_kind,
                    variant,
                    selected,
                    ControlSize::Md,
                    false,
                )
            }
            fn fab(
                &self,
                theme: &Theme,
                id: ElementId,
                icon_kind: Icon,
                text: SharedString,
            ) -> Stateful<Div> {
                render_fab(&self.tokens(), theme, id, icon_kind, &text, false)
            }
            fn chip(
                &self,
                theme: &Theme,
                id: ElementId,
                icon_kind: Option<Icon>,
                text: SharedString,
                selected: bool,
            ) -> Stateful<Div> {
                render_chip_sized(
                    &self.tokens(),
                    theme,
                    id,
                    icon_kind,
                    &text,
                    selected,
                    ControlSize::Md,
                    false,
                )
            }
            fn card(&self, theme: &Theme, variant: CardVariant) -> Div {
                render_card(&self.tokens(), theme, variant)
            }
            fn panel(&self, theme: &Theme) -> Div {
                render_card(&self.tokens(), theme, CardVariant::Outlined).p(space::SM)
            }
            fn text_field(
                &self,
                theme: &Theme,
                id: ElementId,
                spec: &TextField<'_>,
                filled: bool,
            ) -> Stateful<Div> {
                render_text_field(&self.tokens(), theme, id, spec, filled)
            }
            fn tab(
                &self,
                theme: &Theme,
                id: ElementId,
                icon_kind: Option<Icon>,
                text: SharedString,
                selected: bool,
            ) -> Stateful<Div> {
                render_tab(&self.tokens(), theme, id, icon_kind, &text, selected, false)
            }
            fn nav_item(
                &self,
                theme: &Theme,
                id: ElementId,
                placement: NavPlacement,
                icon_kind: Icon,
                text: SharedString,
                active: bool,
            ) -> Stateful<Div> {
                render_nav_item(
                    &self.tokens(),
                    theme,
                    id,
                    placement,
                    icon_kind,
                    &text,
                    active,
                    false,
                )
            }
            fn backdrop(&self, theme: &Theme) -> Div {
                render_backdrop(&self.tokens(), theme)
            }
            #[allow(clippy::too_many_arguments)]
            fn button_sized(
                &self,
                theme: &Theme,
                id: ElementId,
                variant: ButtonVariant,
                icon_kind: Option<Icon>,
                text: SharedString,
                size: ControlSize,
                disabled: bool,
            ) -> Stateful<Div> {
                render_button_sized(
                    &self.tokens(),
                    theme,
                    id,
                    variant,
                    icon_kind,
                    &text,
                    size,
                    disabled,
                )
            }
            #[allow(clippy::too_many_arguments)]
            fn icon_button_sized(
                &self,
                theme: &Theme,
                id: ElementId,
                icon_kind: Icon,
                variant: IconButtonVariant,
                selected: bool,
                size: ControlSize,
                disabled: bool,
            ) -> Stateful<Div> {
                render_icon_button_sized(
                    &self.tokens(),
                    theme,
                    id,
                    icon_kind,
                    variant,
                    selected,
                    size,
                    disabled,
                )
            }
            fn fab_disabled(
                &self,
                theme: &Theme,
                id: ElementId,
                icon_kind: Icon,
                text: SharedString,
                disabled: bool,
            ) -> Stateful<Div> {
                render_fab(&self.tokens(), theme, id, icon_kind, &text, disabled)
            }
            #[allow(clippy::too_many_arguments)]
            fn chip_sized(
                &self,
                theme: &Theme,
                id: ElementId,
                icon_kind: Option<Icon>,
                text: SharedString,
                selected: bool,
                size: ControlSize,
                disabled: bool,
            ) -> Stateful<Div> {
                render_chip_sized(
                    &self.tokens(),
                    theme,
                    id,
                    icon_kind,
                    &text,
                    selected,
                    size,
                    disabled,
                )
            }
            fn tab_disabled(
                &self,
                theme: &Theme,
                id: ElementId,
                icon_kind: Option<Icon>,
                text: SharedString,
                selected: bool,
                disabled: bool,
            ) -> Stateful<Div> {
                render_tab(
                    &self.tokens(),
                    theme,
                    id,
                    icon_kind,
                    &text,
                    selected,
                    disabled,
                )
            }
            #[allow(clippy::too_many_arguments)]
            fn nav_item_disabled(
                &self,
                theme: &Theme,
                id: ElementId,
                placement: NavPlacement,
                icon_kind: Icon,
                text: SharedString,
                active: bool,
                disabled: bool,
            ) -> Stateful<Div> {
                render_nav_item(
                    &self.tokens(),
                    theme,
                    id,
                    placement,
                    icon_kind,
                    &text,
                    active,
                    disabled,
                )
            }
        }
    };
}

impl_theme_style!(Material3Style, StyleId::Material3, material3_tokens());
impl_theme_style!(GlassStyle, StyleId::Glass, glass_tokens());
impl_theme_style!(BrutalistStyle, StyleId::Brutalist, brutalist_tokens());
impl_theme_style!(SoftStyle, StyleId::Soft, soft_tokens());
impl_theme_style!(TerminalStyle, StyleId::Terminal, terminal_tokens());
impl_theme_style!(
    MinimalLightStyle,
    StyleId::MinimalLight,
    minimal_light_tokens()
);

fn alpha(color: Rgba, factor: f32) -> Rgba {
    color.opacity(factor)
}

fn material3_tokens() -> StyleTokens {
    StyleTokens {
        palette: Theme::neutral_gray(),
        radius_button: 6.,
        radius_card: 6.,
        radius_chip: 4.,
        radius_field: 6.,
        radius_nav: 4.,
        radius_fab: 6.,
        border_width: 1.,
        shadow: ShadowKind::Elevation,
        tab: TabKind::Indicator,
        nav: NavKind::Pill,
        field: FieldKind::Outlined,
        backdrop: BackdropKind::Flat,
        uppercase_labels: false,
        mono_labels: false,
        translucent: false,
        label_weight: FontWeight::MEDIUM,
        density: Density::DESKTOP,
    }
}

/// Turunkan token baris/teks untuk style non-default dari
/// paletnya sendiri agar tidak basi dari basis obsidian.
fn derive_row_tokens(palette: &mut Theme) {
    palette.text_secondary = palette.on_surface_variant;
    palette.text_faint = palette.text_muted;
    palette.placeholder = palette.on_surface_variant.opacity(0.6);
    palette.row_hover_bg = palette.surface_container_low;
    palette.row_selected_bg = palette.secondary_container;
}

fn glass_tokens() -> StyleTokens {
    let mut palette = Theme::obsidian();
    palette.style_id = StyleId::Glass;
    palette.bg = rgb(0x0b_10_26);
    palette.mantle = alpha(rgb(0x14_1c_3a), 0.72);
    palette.surface = alpha(rgb(0x1b_23_40), 0.62);
    palette.border = alpha(rgb(0x9d_b8_e8), 0.35);
    palette.divider = alpha(rgb(0x9d_b8_e8), 0.25);
    palette.text = rgb(0xf2_f7_ff);
    palette.text_muted = rgb(0xa9_bc_d8);
    palette.accent = rgb(0x38_e1_ff);
    palette.accent_dim = rgb(0x22_b8_cf);
    palette.primary = rgb(0x38_e1_ff);
    palette.on_primary = rgb(0x06_2a_38);
    palette.primary_container = alpha(rgb(0x0e_4a_63), 0.75);
    palette.on_primary_container = rgb(0xa5_f3_fc);
    palette.secondary = rgb(0xa5_b4_fc);
    palette.on_secondary = rgb(0x1e_1b_4b);
    palette.secondary_container = alpha(rgb(0x31_2e_81), 0.65);
    palette.on_secondary_container = rgb(0xe0_e7_ff);
    palette.tertiary = rgb(0xf0_ab_fc);
    palette.tertiary_container = alpha(rgb(0x70_1a_75), 0.6);
    palette.surface_dim = rgb(0x0b_10_26);
    palette.surface_bright = alpha(rgb(0x2a_35_5e), 0.7);
    palette.surface_container_lowest = alpha(rgb(0x0e_14_2e), 0.6);
    palette.surface_container_low = alpha(rgb(0x14_1c_3a), 0.55);
    palette.surface_container = alpha(rgb(0x1b_23_40), 0.6);
    palette.surface_container_high = alpha(rgb(0x23_2d_52), 0.65);
    palette.surface_container_highest = alpha(rgb(0x2a_35_5e), 0.7);
    palette.surface_variant = alpha(rgb(0x2a_35_5e), 0.65);
    palette.on_surface = rgb(0xf2_f7_ff);
    palette.on_surface_variant = rgb(0xc3_d2_ec);
    palette.outline = alpha(rgb(0x9d_b8_e8), 0.55);
    palette.outline_variant = alpha(rgb(0x9d_b8_e8), 0.3);
    palette.inverse_surface = rgb(0xf2_f7_ff);
    palette.inverse_on_surface = rgb(0x14_1c_3a);
    palette.inverse_primary = rgb(0x0e_74_90);
    derive_row_tokens(&mut palette);
    StyleTokens {
        palette,
        radius_button: 999.,
        radius_card: 24.,
        radius_chip: 999.,
        radius_field: 18.,
        radius_nav: 999.,
        radius_fab: 24.,
        border_width: 1.,
        shadow: ShadowKind::GlassGlow,
        tab: TabKind::Pill,
        nav: NavKind::GlassPill,
        field: FieldKind::Glass,
        backdrop: BackdropKind::Aurora,
        uppercase_labels: false,
        mono_labels: false,
        translucent: true,
        label_weight: FontWeight::MEDIUM,
        density: Density::DESKTOP,
    }
}

fn brutalist_tokens() -> StyleTokens {
    let mut palette = Theme::obsidian();
    palette.style_id = StyleId::Brutalist;
    palette.bg = rgb(0xff_f3_d6);
    palette.mantle = rgb(0xff_e9_b8);
    palette.surface = rgb(0xff_ff_ff);
    palette.border = rgb(0x11_11_11);
    palette.divider = rgb(0x11_11_11);
    palette.text = rgb(0x11_11_11);
    palette.text_muted = rgb(0x44_44_44);
    palette.accent = rgb(0xff_d4_00);
    palette.accent_dim = rgb(0xe6_be_00);
    palette.success = rgb(0x1b_9e_57);
    palette.warning = rgb(0xf5_9e_0b);
    palette.danger = rgb(0xe6_39_46);
    palette.primary = rgb(0xff_d4_00);
    palette.on_primary = rgb(0x11_11_11);
    palette.primary_container = rgb(0xff_d4_00);
    palette.on_primary_container = rgb(0x11_11_11);
    palette.secondary = rgb(0xff_6b_6b);
    palette.on_secondary = rgb(0x11_11_11);
    palette.secondary_container = rgb(0xff_b3_b3);
    palette.on_secondary_container = rgb(0x11_11_11);
    palette.tertiary = rgb(0x4d_96_ff);
    palette.on_tertiary = rgb(0xff_ff_ff);
    palette.tertiary_container = rgb(0xbf_db_fe);
    palette.on_tertiary_container = rgb(0x11_11_11);
    palette.surface_dim = rgb(0xff_f3_d6);
    palette.surface_bright = rgb(0xff_ff_ff);
    palette.surface_container_lowest = rgb(0xff_ff_ff);
    palette.surface_container_low = rgb(0xff_ff_ff);
    palette.surface_container = rgb(0xff_f3_d6);
    palette.surface_container_high = rgb(0xff_ff_ff);
    palette.surface_container_highest = rgb(0xff_e9_b8);
    palette.surface_variant = rgb(0xff_e9_b8);
    palette.on_surface = rgb(0x11_11_11);
    palette.on_surface_variant = rgb(0x33_33_33);
    palette.outline = rgb(0x11_11_11);
    palette.outline_variant = rgb(0x11_11_11);
    palette.error = rgb(0xe6_39_46);
    palette.on_error = rgb(0xff_ff_ff);
    palette.error_container = rgb(0xff_d6_db);
    palette.on_error_container = rgb(0x11_11_11);
    palette.inverse_surface = rgb(0x11_11_11);
    palette.inverse_on_surface = rgb(0xff_ff_ff);
    palette.inverse_primary = rgb(0xff_d4_00);
    derive_row_tokens(&mut palette);
    StyleTokens {
        palette,
        radius_button: 0.,
        radius_card: 0.,
        radius_chip: 0.,
        radius_field: 0.,
        radius_nav: 0.,
        radius_fab: 0.,
        border_width: 3.,
        shadow: ShadowKind::OffsetHard,
        tab: TabKind::Block,
        nav: NavKind::BlockBar,
        field: FieldKind::Boxed,
        backdrop: BackdropKind::Paper,
        uppercase_labels: true,
        mono_labels: false,
        translucent: false,
        label_weight: FontWeight::BOLD,
        density: Density::DESKTOP,
    }
}

fn soft_tokens() -> StyleTokens {
    let mut palette = Theme::obsidian();
    palette.style_id = StyleId::Soft;
    palette.bg = rgb(0xe6_e9_f2);
    palette.mantle = rgb(0xdf_e3_ef);
    palette.surface = rgb(0xe9_ec_f5);
    palette.border = rgb(0xc6_cb_dd);
    palette.divider = rgb(0xd5_d9_e8);
    palette.text = rgb(0x3a_40_58);
    palette.text_muted = rgb(0x8a_90_a8);
    palette.accent = rgb(0x7c_8c_f8);
    palette.accent_dim = rgb(0x63_74_e8);
    palette.success = rgb(0x3f_bf_8f);
    palette.warning = rgb(0xe8_a3_3d);
    palette.danger = rgb(0xe5_6b_8c);
    palette.primary = rgb(0x7c_8c_f8);
    palette.on_primary = rgb(0xff_ff_ff);
    palette.primary_container = rgb(0xd6_db_fc);
    palette.on_primary_container = rgb(0x35_40_8f);
    palette.secondary = rgb(0x9d_a8_e8);
    palette.on_secondary = rgb(0xff_ff_ff);
    palette.secondary_container = rgb(0xdd_e3_f5);
    palette.on_secondary_container = rgb(0x3a_40_58);
    palette.tertiary = rgb(0xc4_a8_e8);
    palette.on_tertiary = rgb(0xff_ff_ff);
    palette.tertiary_container = rgb(0xe8_dd_f8);
    palette.on_tertiary_container = rgb(0x4a_35_8f);
    palette.surface_dim = rgb(0xe6_e9_f2);
    palette.surface_bright = rgb(0xf0_f2_f9);
    palette.surface_container_lowest = rgb(0xdf_e3_ef);
    palette.surface_container_low = rgb(0xe6_e9_f2);
    palette.surface_container = rgb(0xe9_ec_f5);
    palette.surface_container_high = rgb(0xec_ef_f7);
    palette.surface_container_highest = rgb(0xf0_f2_f9);
    palette.surface_variant = rgb(0xdd_e3_f5);
    palette.on_surface = rgb(0x3a_40_58);
    palette.on_surface_variant = rgb(0x6a_70_8c);
    palette.outline = rgb(0xb8_be_d4);
    palette.outline_variant = rgb(0xd5_d9_e8);
    palette.error = rgb(0xe5_6b_8c);
    palette.on_error = rgb(0xff_ff_ff);
    palette.error_container = rgb(0xfa_dd_e6);
    palette.on_error_container = rgb(0x8f_2d_47);
    palette.inverse_surface = rgb(0x3a_40_58);
    palette.inverse_on_surface = rgb(0xf0_f2_f9);
    palette.inverse_primary = rgb(0xa5_b0_fc);
    derive_row_tokens(&mut palette);
    StyleTokens {
        palette,
        radius_button: 999.,
        radius_card: 28.,
        radius_chip: 999.,
        radius_field: 20.,
        radius_nav: 999.,
        radius_fab: 999.,
        border_width: 0.,
        shadow: ShadowKind::Neumorphic,
        tab: TabKind::InsetPill,
        nav: NavKind::SoftInset,
        field: FieldKind::Inset,
        backdrop: BackdropKind::SoftWash,
        uppercase_labels: false,
        mono_labels: false,
        translucent: false,
        label_weight: FontWeight::MEDIUM,
        density: Density::DESKTOP,
    }
}

fn terminal_tokens() -> StyleTokens {
    let mut palette = Theme::obsidian();
    palette.style_id = StyleId::Terminal;
    palette.bg = rgb(0x03_06_03);
    palette.mantle = rgb(0x07_10_07);
    palette.surface = rgb(0x07_10_07);
    palette.border = rgb(0x2e_7d_3f);
    palette.divider = rgb(0x17_3d_20);
    palette.text = rgb(0xb9_ff_c7);
    palette.text_muted = rgb(0x4e_7a_55);
    palette.accent = rgb(0x33_ff_66);
    palette.accent_dim = rgb(0x1f_cc_4d);
    palette.success = rgb(0x33_ff_66);
    palette.warning = rgb(0xff_b0_00);
    palette.danger = rgb(0xff_55_55);
    palette.primary = rgb(0x33_ff_66);
    palette.on_primary = rgb(0x02_12_07);
    palette.primary_container = rgb(0x0b_3d_1a);
    palette.on_primary_container = rgb(0x7d_ff_9e);
    palette.secondary = rgb(0xff_b0_00);
    palette.on_secondary = rgb(0x12_0a_00);
    palette.secondary_container = rgb(0x3d_2a_00);
    palette.on_secondary_container = rgb(0xff_cf_5c);
    palette.tertiary = rgb(0xff_b0_00);
    palette.on_tertiary = rgb(0x12_0a_00);
    palette.tertiary_container = rgb(0x3d_2a_00);
    palette.on_tertiary_container = rgb(0xff_cf_5c);
    palette.surface_dim = rgb(0x03_06_03);
    palette.surface_bright = rgb(0x0d_20_0d);
    palette.surface_container_lowest = rgb(0x02_04_02);
    palette.surface_container_low = rgb(0x07_10_07);
    palette.surface_container = rgb(0x0a_18_0a);
    palette.surface_container_high = rgb(0x0d_20_0d);
    palette.surface_container_highest = rgb(0x12_2b_12);
    palette.surface_variant = rgb(0x12_2b_12);
    palette.on_surface = rgb(0x9f_e8_ae);
    palette.on_surface_variant = rgb(0x6f_b8_7c);
    palette.outline = rgb(0x2e_7d_3f);
    palette.outline_variant = rgb(0x17_3d_20);
    palette.error = rgb(0xff_55_55);
    palette.on_error = rgb(0x12_02_02);
    palette.error_container = rgb(0x3d_0b_0b);
    palette.on_error_container = rgb(0xff_9e_9e);
    palette.inverse_surface = rgb(0x33_ff_66);
    palette.inverse_on_surface = rgb(0x02_12_07);
    palette.inverse_primary = rgb(0x02_12_07);
    derive_row_tokens(&mut palette);
    StyleTokens {
        palette,
        radius_button: 0.,
        radius_card: 0.,
        radius_chip: 0.,
        radius_field: 0.,
        radius_nav: 0.,
        radius_fab: 0.,
        border_width: 1.,
        shadow: ShadowKind::None,
        tab: TabKind::Bracket,
        nav: NavKind::PromptBar,
        field: FieldKind::TerminalBox,
        backdrop: BackdropKind::Scanlines,
        uppercase_labels: true,
        mono_labels: true,
        translucent: false,
        label_weight: FontWeight::BOLD,
        density: Density::DESKTOP,
    }
}

fn minimal_light_tokens() -> StyleTokens {
    let mut palette = Theme::obsidian();
    palette.style_id = StyleId::MinimalLight;
    palette.bg = rgb(0xff_ff_ff);
    palette.mantle = rgb(0xf8_f8_f8);
    palette.surface = rgb(0xf1_f1_f1);
    palette.border = rgb(0xcc_cc_cc);
    palette.divider = rgb(0xef_ef_ef);
    palette.text = rgb(0x34_34_34);
    palette.text_muted = rgb(0x83_83_83);
    palette.accent = rgb(0x25_63_eb);
    palette.accent_dim = rgb(0x1d_4e_d8);
    palette.success = rgb(0x16_a3_4a);
    palette.warning = rgb(0xd9_77_06);
    palette.danger = rgb(0xdc_26_26);
    palette.primary = rgb(0x25_63_eb);
    palette.on_primary = rgb(0xff_ff_ff);
    palette.primary_container = rgb(0xdb_ea_fe);
    palette.on_primary_container = rgb(0x1e_40_af);
    palette.secondary = rgb(0x4b_55_63);
    palette.on_secondary = rgb(0xff_ff_ff);
    palette.secondary_container = rgb(0xf1_f1_f1);
    palette.on_secondary_container = rgb(0x34_34_34);
    palette.tertiary = rgb(0x7c_3a_ed);
    palette.on_tertiary = rgb(0xff_ff_ff);
    palette.tertiary_container = rgb(0xed_e9_fe);
    palette.on_tertiary_container = rgb(0x4c_1d_95);
    palette.surface_dim = rgb(0xff_ff_ff);
    palette.surface_bright = rgb(0xff_ff_ff);
    palette.surface_container_lowest = rgb(0xff_ff_ff);
    palette.surface_container_low = rgb(0xf8_f8_f8);
    palette.surface_container = rgb(0xf1_f1_f1);
    palette.surface_container_high = rgb(0xea_ea_ea);
    palette.surface_container_highest = rgb(0xe0_e0_e0);
    palette.surface_variant = rgb(0xf1_f1_f1);
    palette.on_surface = rgb(0x34_34_34);
    palette.on_surface_variant = rgb(0x66_66_66);
    palette.outline = rgb(0xb3_b3_b3);
    palette.outline_variant = rgb(0xe5_e5_e5);
    palette.error = rgb(0xdc_26_26);
    palette.on_error = rgb(0xff_ff_ff);
    palette.error_container = rgb(0xfe_e2_e2);
    palette.on_error_container = rgb(0x7f_1d_1d);
    palette.inverse_surface = rgb(0x34_34_34);
    palette.inverse_on_surface = rgb(0xf9_fa_fb);
    palette.inverse_primary = rgb(0x93_c5_fd);
    derive_row_tokens(&mut palette);
    palette.text_secondary = rgb(0x66_66_66);
    palette.text_faint = rgb(0x9b_9b_9b);
    palette.placeholder = rgb(0x83_83_83).opacity(0.6);
    palette.row_hover_bg = rgb(0xf8_f8_f8);
    palette.row_selected_bg = rgb(0xf1_f1_f1);
    StyleTokens {
        palette,
        radius_button: 6.,
        radius_card: 8.,
        radius_chip: 6.,
        radius_field: 6.,
        radius_nav: 6.,
        radius_fab: 8.,
        border_width: 1.,
        shadow: ShadowKind::Hairline,
        tab: TabKind::Underline,
        nav: NavKind::HairlineBar,
        field: FieldKind::Underline,
        backdrop: BackdropKind::LightFlat,
        uppercase_labels: false,
        mono_labels: false,
        translucent: false,
        label_weight: FontWeight::MEDIUM,
        density: Density::DESKTOP,
    }
}

// ---- Pembangun komponen bersama, digerakkan token struktural ----
// Tiap style masuk lewat kontrak di atas; perbedaan bahasa
// komponen lahir dari token strukturalnya (jenis tab/nav/field/
// shadow/backdrop + radius/border/tipografi), bukan hanya warna.

fn transparent() -> Rgba {
    Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    }
}

fn label_div(scale: f32, tokens: &StyleTokens, text: &str, style: TypeStyle, color: Rgba) -> Div {
    div()
        .min_w(px(0.))
        .truncate()
        .text_size(px(f32::from(style.size) * scale))
        .line_height(px(f32::from(style.line_height) * scale))
        .font_weight(tokens.label_weight)
        .font_family(tokens.label_font())
        .text_color(color)
        .child(SharedString::from(tokens.transform_label(text)))
}

/// Label dengan bobot eksplisit: tab/nav/menu memakai 400 di
/// style berlabel medium (Bruno), style ekspresif
/// (brutalist/terminal bold) mempertahankan bobotnya.
fn label_div_weighted(
    scale: f32,
    tokens: &StyleTokens,
    text: &str,
    style: TypeStyle,
    color: Rgba,
    weight: FontWeight,
) -> Div {
    let weight = if tokens.label_weight == FontWeight::MEDIUM {
        weight
    } else {
        tokens.label_weight
    };
    div()
        .min_w(px(0.))
        .truncate()
        .text_size(px(f32::from(style.size) * scale))
        .line_height(px(f32::from(style.line_height) * scale))
        .font_weight(weight)
        .font_family(tokens.label_font())
        .text_color(color)
        .child(SharedString::from(tokens.transform_label(text)))
}

fn body_div(scale: f32, tokens: &StyleTokens, text: &str, style: TypeStyle, color: Rgba) -> Div {
    div()
        .text_size(px(f32::from(style.size) * scale))
        .line_height(px(f32::from(style.line_height) * scale))
        .font_weight(style.weight)
        .font_family(tokens.label_font())
        .text_color(color)
        .child(SharedString::from(text.to_string()))
}

/// Border selebar token style (0/1/2/3/4 px).
pub fn bordered<T: Styled>(element: T, width: f32, color: Rgba) -> T {
    let element = match width.round() as i32 {
        1 => element.border_1(),
        2 => element.border_2(),
        3 => element.border_3(),
        4 => element.border_4(),
        _ => return element,
    };
    element.border_color(color)
}

/// Border kanan selebar token style (rail/drawer sidebar).
pub fn bordered_right<T: Styled>(element: T, width: f32, color: Rgba) -> T {
    let element = match width.round() as i32 {
        1 => element.border_r_1(),
        2 => element.border_r_2(),
        3 => element.border_r_3(),
        4 => element.border_r_4(),
        _ => return element,
    };
    element.border_color(color)
}

/// Border atas selebar token style (status bar).
pub fn bordered_top<T: Styled>(element: T, width: f32, color: Rgba) -> T {
    let element = match width.round() as i32 {
        1 => element.border_t_1(),
        2 => element.border_t_2(),
        3 => element.border_t_3(),
        4 => element.border_t_4(),
        _ => return element,
    };
    element.border_color(color)
}

fn bordered_left<T: Styled>(element: T, width: f32, color: Rgba) -> T {
    let element = match width.round() as i32 {
        1 => element.border_l_1(),
        2 => element.border_l_2(),
        3 => element.border_l_3(),
        4 => element.border_l_4(),
        _ => return element,
    };
    element.border_color(color)
}

pub fn bordered_bottom<T: Styled>(element: T, width: f32, color: Rgba) -> T {
    let element = match width.round() as i32 {
        1 => element.border_b_1(),
        2 => element.border_b_2(),
        3 => element.border_b_3(),
        4 => element.border_b_4(),
        _ => return element,
    };
    element.border_color(color)
}

/// Shadow keluar sesuai bahasa style; `level` 1 kecil, 2 sedang.
pub fn apply_shadow<T: Styled>(element: T, tokens: &StyleTokens, theme: &Theme, level: u8) -> T {
    match tokens.shadow {
        ShadowKind::Elevation => {
            if level >= 2 {
                element.shadow_md()
            } else {
                element.shadow_sm()
            }
        }
        ShadowKind::GlassGlow => element.shadow(vec![
            BoxShadow::new(px(0.), px(8.), alpha(theme.primary, 0.16).into()).blur_radius(px(24.)),
            BoxShadow::new(px(0.), px(1.), alpha(theme.on_surface, 0.14).into())
                .blur_radius(px(6.))
                .inset(),
        ]),
        ShadowKind::OffsetHard => {
            let offset = if level >= 2 { 6. } else { 4. };
            element.shadow(vec![BoxShadow::new(
                px(offset),
                px(offset),
                theme.outline.into(),
            )])
        }
        ShadowKind::Neumorphic => element.shadow(vec![
            BoxShadow::new(px(6.), px(6.), alpha(rgb(0x00_00_00), 0.16).into())
                .blur_radius(px(12.)),
            BoxShadow::new(px(-6.), px(-6.), alpha(rgb(0xff_ff_ff), 0.85).into())
                .blur_radius(px(12.)),
        ]),
        ShadowKind::None => element,
        ShadowKind::Hairline => element.shadow(vec![BoxShadow::new(
            px(0.),
            px(1.),
            theme.outline_variant.into(),
        )]),
    }
}

/// Shadow cekung (field/tab/nav soft, highlight glass).
fn apply_inset_shadow<T: Styled>(element: T, tokens: &StyleTokens, theme: &Theme) -> T {
    match tokens.shadow {
        ShadowKind::Neumorphic => element.shadow(vec![
            BoxShadow::new(px(4.), px(4.), alpha(rgb(0x00_00_00), 0.14).into())
                .blur_radius(px(8.))
                .inset(),
            BoxShadow::new(px(-4.), px(-4.), alpha(rgb(0xff_ff_ff), 0.8).into())
                .blur_radius(px(8.))
                .inset(),
        ]),
        ShadowKind::GlassGlow => element.shadow(vec![BoxShadow::new(
            px(0.),
            px(1.),
            alpha(theme.on_surface, 0.16).into(),
        )
        .blur_radius(px(6.))
        .inset()]),
        _ => element,
    }
}

fn button_colors(
    tokens: &StyleTokens,
    theme: &Theme,
    variant: ButtonVariant,
) -> (Rgba, Rgba, Option<Rgba>) {
    let plain_bg = if tokens.translucent {
        alpha(theme.surface_container_high, 0.45)
    } else {
        transparent()
    };
    match variant {
        ButtonVariant::Filled => (theme.primary, theme.on_primary, None),
        ButtonVariant::Tonal => (
            theme.secondary_container,
            theme.on_secondary_container,
            None,
        ),
        ButtonVariant::Elevated => (theme.surface_container_low, theme.primary, None),
        ButtonVariant::Outlined => (plain_bg, theme.primary, Some(theme.border)),
        ButtonVariant::Text => (plain_bg, theme.primary, None),
    }
}

/// Border wajib gaya keras/kaca: brutalist & terminal membingkai
/// semua tombol, glass memberi border lembut pada permukaan terisi.
fn frame_color(tokens: &StyleTokens, theme: &Theme) -> Option<Rgba> {
    if tokens.border_width >= 3. || tokens.field == FieldKind::TerminalBox {
        Some(theme.outline)
    } else if tokens.translucent {
        Some(alpha(theme.on_surface, 0.35))
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn render_button_sized(
    tokens: &StyleTokens,
    theme: &Theme,
    id: ElementId,
    variant: ButtonVariant,
    icon_kind: Option<Icon>,
    text: &SharedString,
    size: ControlSize,
    disabled: bool,
) -> Stateful<Div> {
    let (bg, fg, border) = button_colors(tokens, theme, variant);
    let hover = mix(bg, fg, state_layer::HOVER);
    let pressed = mix(bg, fg, state_layer::PRESSED + 0.04);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .min_w(px(0.))
        .h(px(tokens.density.button_height(size)))
        .px(px(if size == ControlSize::Xs { 8. } else { 12. }))
        .rounded(px(tokens.radius_button))
        .bg(bg)
        .text_color(fg);
    if !disabled {
        element = element
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed));
    }
    element = focusable(element, theme, bg, fg, disabled);
    if let Some(border) = border.or_else(|| frame_color(tokens, theme)) {
        element = bordered(element, tokens.border_width.max(1.), border);
    } else if tokens.border_width <= 1. {
        // Cadangan border transparan: ring focus-visible 1px
        // tidak menggeser isi.
        element = bordered(element, 1., transparent());
    }
    if variant == ButtonVariant::Elevated
        || matches!(
            tokens.shadow,
            ShadowKind::OffsetHard | ShadowKind::Neumorphic | ShadowKind::GlassGlow
        ) && variant != ButtonVariant::Text
    {
        element = apply_shadow(element, tokens, theme, 1);
    }
    if let Some(icon_kind) = icon_kind {
        let icon_px = if size == ControlSize::Md {
            icon_size::MEDIUM
        } else {
            icon_size::SMALL
        };
        element = element.child(icon(icon_kind, icon_px, fg));
    }
    element.child(label_div(
        theme.scale,
        tokens,
        text,
        typography::LABEL_LARGE,
        fg,
    ))
}

#[allow(clippy::too_many_arguments)]
fn render_icon_button_sized(
    tokens: &StyleTokens,
    theme: &Theme,
    id: ElementId,
    icon_kind: Icon,
    variant: IconButtonVariant,
    selected: bool,
    size: ControlSize,
    disabled: bool,
) -> Stateful<Div> {
    let plain_bg = if tokens.translucent {
        alpha(theme.surface_container_high, 0.45)
    } else {
        transparent()
    };
    let (bg, fg, border) = match (variant, selected) {
        (IconButtonVariant::Filled, true) => (theme.primary, theme.on_primary, None),
        (IconButtonVariant::Filled, false) => {
            (theme.surface_container_highest, theme.primary, None)
        }
        (IconButtonVariant::Tonal | IconButtonVariant::Standard, true) => {
            (theme.row_selected_bg, theme.text, None)
        }
        (IconButtonVariant::Tonal, false) => (
            theme.surface_container_highest,
            theme.on_surface_variant,
            None,
        ),
        (IconButtonVariant::Outlined, true) => {
            (theme.inverse_surface, theme.inverse_on_surface, None)
        }
        (IconButtonVariant::Outlined, false) => {
            (plain_bg, theme.on_surface_variant, Some(theme.border))
        }
        (IconButtonVariant::Standard, false) => (plain_bg, theme.on_surface_variant, None),
    };
    // Hover icon-button standar = flat surface0 (bukan tint
    // pill); varian terisi memakai state layer.
    let hover = if variant == IconButtonVariant::Standard && !selected && !tokens.translucent {
        theme.row_hover_bg
    } else {
        mix(bg, fg, state_layer::HOVER)
    };
    let pressed = mix(bg, fg, state_layer::PRESSED + 0.04);
    let radius = if tokens.radius_button > 100. {
        tokens.radius_button
    } else {
        tokens.radius_button.min(4.)
    };
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .size(px(tokens.density.icon_button_size(size)))
        .rounded(px(radius))
        .bg(bg);
    if !disabled {
        element = element
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed));
    }
    element = focusable(element, theme, bg, fg, disabled);
    if let Some(border) = border.or_else(|| frame_color(tokens, theme)) {
        element = bordered(element, tokens.border_width.max(1.), border);
    } else if tokens.border_width <= 1. {
        element = bordered(element, 1., transparent());
    }
    if selected && tokens.shadow == ShadowKind::Neumorphic {
        element = apply_inset_shadow(element, tokens, theme);
    }
    let icon_px = if size == ControlSize::Xs {
        icon_size::XS
    } else {
        icon_size::SMALL
    };
    element.child(icon(icon_kind, icon_px, fg))
}

fn render_fab(
    tokens: &StyleTokens,
    theme: &Theme,
    id: ElementId,
    icon_kind: Icon,
    text: &SharedString,
    disabled: bool,
) -> Stateful<Div> {
    let bg = theme.primary_container;
    let fg = theme.on_primary_container;
    let hover = mix(bg, fg, state_layer::HOVER);
    let pressed = mix(bg, fg, state_layer::PRESSED + 0.04);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .h(px(tokens.density.fab_h))
        .px(space::MD)
        .rounded(px(tokens.radius_fab))
        .bg(bg);
    if !disabled {
        element = element
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed));
    }
    element = focusable(element, theme, bg, fg, disabled);
    if let Some(border) = frame_color(tokens, theme) {
        element = bordered(element, tokens.border_width.max(1.), border);
    } else if tokens.border_width <= 1. {
        element = bordered(element, 1., transparent());
    }
    element = apply_shadow(element, tokens, theme, 1);
    element
        .child(icon(icon_kind, icon_size::MEDIUM, fg))
        .child(label_div(
            theme.scale,
            tokens,
            text,
            typography::LABEL_LARGE,
            fg,
        ))
}

#[allow(clippy::too_many_arguments)]
fn render_chip_sized(
    tokens: &StyleTokens,
    theme: &Theme,
    id: ElementId,
    icon_kind: Option<Icon>,
    text: &SharedString,
    selected: bool,
    size: ControlSize,
    disabled: bool,
) -> Stateful<Div> {
    let (bg, fg) = if selected && tokens.field == FieldKind::TerminalBox {
        (theme.primary, theme.on_primary)
    } else if selected {
        (theme.row_selected_bg, theme.text)
    } else {
        (transparent(), theme.on_surface_variant)
    };
    let hover = if selected {
        mix(bg, fg, state_layer::HOVER)
    } else {
        theme.row_hover_bg
    };
    let pressed = mix(bg, fg, state_layer::PRESSED + 0.04);
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .gap(space::XS)
        .flex_none()
        .h(px(tokens.density.chip_height(size)))
        .px(px(10.))
        .rounded(px(tokens.radius_chip))
        .bg(bg);
    if !disabled {
        element = element
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed));
    }
    element = focusable(element, theme, bg, fg, disabled);
    if !selected || tokens.border_width >= 3. {
        let border = if tokens.border_width >= 3. || tokens.field == FieldKind::TerminalBox {
            theme.outline
        } else {
            theme.outline_variant
        };
        element = bordered(element, tokens.border_width.max(1.), border);
    } else if tokens.border_width <= 1. {
        element = bordered(element, 1., transparent());
    }
    if selected && tokens.shadow == ShadowKind::Neumorphic {
        element = apply_inset_shadow(element, tokens, theme);
    }
    if selected {
        element = element.child(icon(Icon::Check, icon_size::XS, fg));
    } else if let Some(icon_kind) = icon_kind {
        element = element.child(icon(icon_kind, icon_size::XS, fg));
    }
    element.child(label_div(
        theme.scale,
        tokens,
        text,
        typography::LABEL_LARGE,
        fg,
    ))
}

fn render_card(tokens: &StyleTokens, theme: &Theme, variant: CardVariant) -> Div {
    let base = div().rounded(px(tokens.radius_card)).p(space::MD);
    match variant {
        CardVariant::Elevated => {
            apply_shadow(base.bg(theme.surface_container_low), tokens, theme, 1)
        }
        CardVariant::Filled => {
            let filled = base.bg(theme.surface_container);
            if tokens.shadow == ShadowKind::Neumorphic {
                apply_inset_shadow(filled, tokens, theme)
            } else {
                filled
            }
        }
        CardVariant::Outlined => {
            let outlined = bordered(
                base.bg(if tokens.palette.style_id == StyleId::Material3 {
                    theme.mantle
                } else {
                    theme.surface
                }),
                tokens.border_width.max(1.),
                if tokens.border_width >= 3. {
                    theme.outline
                } else {
                    theme.outline_variant
                },
            );
            if tokens.shadow == ShadowKind::OffsetHard {
                apply_shadow(outlined, tokens, theme, 1)
            } else if tokens.translucent {
                apply_inset_shadow(outlined, tokens, theme)
            } else {
                outlined
            }
        }
    }
}

/// Canvas tak terlihat yang mencatat bounds area teks tiap
/// frame (pola yang sama dengan anchor menu editor) untuk
/// hit-testing mouse pemanggil.
fn bounds_canvas(cell: Rc<Cell<Option<Bounds<Pixels>>>>) -> impl IntoElement {
    canvas(move |bounds, _, _| cell.set(Some(bounds)), |_, (), _, _| {})
        .absolute()
        .inset_0()
}

/// Bar kursor teks: garis vertikal primary setinggi baris di
/// posisi kolom char (aproksimasi metrik mono, lihat textedit).
fn caret_bar(theme: &Theme, left: f32, height: f32) -> Div {
    div()
        .absolute()
        .left(px(left))
        .top(px(0.))
        .w(px(2.))
        .h(px(height))
        .bg(theme.primary)
}

#[allow(clippy::too_many_lines, clippy::cast_precision_loss)]
fn render_text_field(
    tokens: &StyleTokens,
    theme: &Theme,
    id: ElementId,
    spec: &TextField<'_>,
    filled: bool,
) -> Stateful<Div> {
    let label_color = if spec.error {
        theme.error
    } else if spec.active {
        theme.primary
    } else {
        theme.on_surface_variant
    };
    // Border input #444 (border2) di default; fokus primary
    // tetap 1px — lebar border tidak pernah tumbuh.
    let border_color = if spec.error {
        theme.error
    } else if spec.active {
        theme.primary
    } else {
        theme.border
    };
    let multiline = spec.multiline && !spec.compact;
    let mut field = if multiline {
        div()
            .flex()
            .items_start()
            .gap(space::SM)
            .min_h(px(if spec.fill { 0. } else { 116. }))
            .max_h(px(if spec.fill { 100_000. } else { 260. }))
            .px(space::SM)
            .py(space::SM)
            .text_color(theme.on_surface)
            .font_family(if spec.mono || tokens.mono_labels {
                font::MONO
            } else {
                font::SANS
            })
            .text_size(theme.text(typography::BODY_MEDIUM))
            .line_height(theme.line(typography::BODY_MEDIUM))
    } else {
        div()
            .flex()
            .items_center()
            .gap(space::SM)
            .min_h(px(if spec.compact {
                tokens.density.field_compact_h
            } else {
                tokens.density.field_h
            }))
            .h(px(if spec.compact {
                tokens.density.field_compact_h
            } else {
                tokens.density.field_h
            }))
            .px(space::SM)
            .text_color(theme.on_surface)
            .font_family(if spec.mono || tokens.mono_labels {
                font::MONO
            } else {
                font::SANS
            })
            .text_size(theme.text(typography::BODY_SMALL))
            .line_height(theme.line(typography::BODY_SMALL))
    };
    field = match tokens.field {
        FieldKind::Outlined => {
            if filled {
                field
                    .bg(theme.surface_container_low)
                    .rounded(px(tokens.radius_field))
                    .border_b_1()
                    .border_color(border_color)
            } else {
                bordered(
                    field.bg(transparent()).rounded(px(tokens.radius_field)),
                    1.,
                    border_color,
                )
            }
        }
        FieldKind::Glass => bordered(
            field
                .bg(alpha(theme.surface_container_high, 0.5))
                .rounded(px(tokens.radius_field)),
            1.,
            if spec.active || spec.error {
                border_color
            } else {
                alpha(theme.on_surface, 0.35)
            },
        ),
        FieldKind::Boxed => {
            let boxed = bordered(field.bg(theme.surface), 3., border_color);
            if spec.active {
                apply_shadow(boxed, tokens, theme, 1)
            } else {
                boxed
            }
        }
        FieldKind::Inset => {
            let inset = apply_inset_shadow(
                field
                    .bg(theme.surface_container)
                    .rounded(px(tokens.radius_field)),
                tokens,
                theme,
            );
            if spec.active || spec.error {
                bordered(inset, 1., border_color)
            } else {
                inset
            }
        }
        FieldKind::TerminalBox => bordered(field.bg(theme.surface_dim), 1., border_color),
        FieldKind::Underline => {
            bordered_bottom(field.bg(transparent()).px(space::XS), 1., border_color)
        }
    };
    if let Some(leading) = spec.leading {
        field = field.child(icon(leading, icon_size::MEDIUM, theme.on_surface_variant));
    }
    let placeholder = spec.value.is_empty() && (spec.compact || spec.placeholder.is_some());
    let value = if placeholder {
        spec.placeholder.unwrap_or(spec.label).to_string()
    } else if spec.value.is_empty() {
        " ".to_string()
    } else {
        spec.value.to_string()
    };
    // Seleksi/kursor hanya untuk nilai asli (bukan placeholder);
    // nilai kosong tampil sebagai satu spasi agar baris tetap ada.
    let selection = if placeholder || spec.disabled {
        None
    } else {
        spec.selection.clone()
    };
    let caret = if spec.disabled || (placeholder && spec.caret != Some(0)) {
        None
    } else {
        spec.caret
    };
    let type_style = if multiline {
        typography::BODY_MEDIUM
    } else {
        typography::BODY_SMALL
    };
    let char_width = if spec.mono || tokens.mono_labels {
        mono_char_width(f32::from(type_style.size) * theme.scale)
    } else {
        f32::from(type_style.size) * theme.scale * 0.5
    };
    let line_height = f32::from(type_style.line_height) * theme.scale;
    if multiline {
        let segments: std::collections::HashMap<usize, Range<usize>> = selection
            .as_ref()
            .map_or_else(Vec::new, |range| line_selection_segments(spec.value, range))
            .into_iter()
            .collect();
        let caret_pos = caret.map(|pos| line_col(spec.value, pos));
        let lines_col = div()
            .id((id.clone(), "lines"))
            .flex_1()
            .min_w(px(0.))
            .max_h(px(if spec.fill { 100_000. } else { 236. }))
            .overflow_y_scroll();
        let lines_col = if spec.disabled {
            lines_col
        } else {
            lines_col.cursor_text()
        };
        // Kolom isi di dalam kontainer scroll: canvas bounds di
        // sini ikut bergeser scroll sehingga asal area teks
        // tetap benar saat isi ter-scroll.
        let mut lines_inner = div().relative().w_full().flex().flex_col().gap_0();
        if let Some(cell) = &spec.text_bounds {
            lines_inner = lines_inner.child(bounds_canvas(cell.clone()));
        }
        for (index, line) in value.split('\n').enumerate() {
            let shown_line = if line.is_empty() { " " } else { line };
            let segment = segments
                .get(&index)
                .map(|range| range.start.min(shown_line.len())..range.end.min(shown_line.len()));
            let mut line_div = div()
                .relative()
                .w_full()
                .min_w(px(0.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_color(theme.on_surface)
                .child(highlighted_text_selected(
                    theme,
                    shown_line.to_string(),
                    spec.known_vars,
                    segment,
                ));
            if let Some((caret_line, caret_col)) = caret_pos {
                if caret_line == index {
                    line_div = line_div.child(caret_bar(
                        theme,
                        caret_col as f32 * char_width,
                        line_height,
                    ));
                }
            }
            lines_inner = lines_inner.child(line_div);
        }
        field = field.child(lines_col.child(lines_inner));
    } else {
        let caret_col = caret.map(|pos| {
            let pos = pos.min(spec.value.len());
            spec.value[..pos].chars().count()
        });
        // Jepit bar kursor ke lebar area teks frame sebelumnya
        // agar kursor di akhir teks terpotong tetap terlihat.
        let caret_left = caret_col.map(|col| {
            let left = col as f32 * char_width;
            match spec.text_bounds.as_ref().and_then(|cell| cell.get()) {
                Some(bounds) => left.min((f32::from(bounds.size.width) - 2.).max(0.)),
                None => left,
            }
        });
        let mut value_div = div()
            .relative()
            .flex_1()
            .min_w(px(0.))
            .truncate()
            .text_color(if placeholder {
                theme.placeholder
            } else {
                theme.on_surface
            });
        if !spec.disabled {
            value_div = value_div.cursor_text();
        }
        if let Some(cell) = &spec.text_bounds {
            value_div = value_div.child(bounds_canvas(cell.clone()));
        }
        value_div = value_div.child(highlighted_text_selected(
            theme,
            value,
            if placeholder { None } else { spec.known_vars },
            selection,
        ));
        if let Some(left) = caret_left {
            value_div = value_div.child(caret_bar(theme, left, line_height));
        }
        field = field.child(value_div);
    }
    if spec.error {
        field = field.child(icon(Icon::Alert, icon_size::MEDIUM, theme.error));
    }
    let label_text = if tokens.field == FieldKind::TerminalBox {
        format!("> {}", spec.label)
    } else {
        spec.label.to_string()
    };
    if spec.compact {
        // Satu baris rapat: tanpa label di atas, tanpa supporting.
        let element = div().id(id).flex().flex_col().child(field);
        return if spec.disabled {
            apply_disabled(element, true)
        } else {
            element.tab_index(0)
        };
    }
    let mut column = div().id(id).flex().flex_col().gap(space::XS);
    if spec.fill {
        column = column.flex_1().min_h(px(0.));
    }
    column = column
        .child(label_div(
            theme.scale,
            tokens,
            &label_text,
            typography::LABEL_SMALL,
            label_color,
        ))
        .child(field);
    if let Some(supporting) = spec.supporting {
        column = column.child(
            body_div(
                theme.scale,
                tokens,
                supporting,
                typography::BODY_SMALL,
                if spec.error {
                    theme.error
                } else {
                    theme.on_surface_variant
                },
            )
            .px(space::SM),
        );
    }
    if spec.disabled {
        apply_disabled(column, true)
    } else {
        column.tab_index(0)
    }
}

#[allow(clippy::too_many_lines)]
fn render_tab(
    tokens: &StyleTokens,
    theme: &Theme,
    id: ElementId,
    icon_kind: Option<Icon>,
    text: &SharedString,
    selected: bool,
    disabled: bool,
) -> Stateful<Div> {
    match tokens.tab {
        // Default (dulu indikator M3): filled chip rapat ala
        // Bruno secondary tabs — aktif flat surface0, teks
        // 12/400, tanpa underline/cyan.
        TabKind::Indicator => {
            let (bg, fg) = if selected {
                (theme.row_selected_bg, theme.text)
            } else {
                (transparent(), theme.on_surface_variant)
            };
            let hover = if selected {
                mix(bg, fg, state_layer::HOVER)
            } else {
                theme.row_hover_bg
            };
            let pressed = mix(bg, fg, state_layer::PRESSED);
            let mut element = div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(tokens.density.tab_h))
                .px(space::SM)
                .rounded(px(tokens.radius_chip))
                .bg(bg);
            if !disabled {
                element = element
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed));
            }
            element = focusable(element, theme, bg, fg, disabled);
            if tokens.border_width <= 1. {
                element = bordered(element, 1., transparent());
            }
            if let Some(icon_kind) = icon_kind {
                element = element.child(icon(icon_kind, icon_size::SMALL, fg));
            }
            element.child(label_div_weighted(
                theme.scale,
                tokens,
                text,
                typography::LABEL_LARGE,
                fg,
                FontWeight::NORMAL,
            ))
        }
        TabKind::Underline => {
            let fg = if selected {
                theme.primary
            } else {
                theme.on_surface_variant
            };
            let hover_bg = mix(theme.bg, fg, state_layer::HOVER);
            let pressed_bg = mix(theme.bg, fg, state_layer::PRESSED);
            let mut row = div().flex().items_center().gap(px(6.)).px(space::SM);
            if let Some(icon_kind) = icon_kind {
                row = row.child(icon(icon_kind, icon_size::SMALL, fg));
            }
            row = row.child(label_div_weighted(
                theme.scale,
                tokens,
                text,
                typography::LABEL_LARGE,
                fg,
                FontWeight::NORMAL,
            ));
            let mut element = div()
                .id(id)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_0()
                .h(px(tokens.density.tab_h))
                .rounded_t(px(tokens.radius_chip));
            if !disabled {
                element = element
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .active(move |s| s.bg(pressed_bg));
            }
            element = focusable(element, theme, theme.bg, fg, disabled);
            element
                .child(row)
                .child(div().h(px(2.)).w_full().bg(if selected {
                    theme.primary
                } else {
                    transparent()
                }))
        }
        TabKind::Pill | TabKind::InsetPill | TabKind::Block => {
            let (bg, fg) = if selected && tokens.tab == TabKind::Block {
                (theme.primary, theme.on_primary)
            } else if selected {
                (theme.row_selected_bg, theme.text)
            } else {
                (transparent(), theme.on_surface_variant)
            };
            let hover = mix(theme.surface_container_low, fg, state_layer::HOVER);
            let pressed = mix(theme.surface_container_low, fg, state_layer::PRESSED);
            let mut element = div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(tokens.density.tab_h))
                .px(space::SM)
                .rounded(px(tokens.radius_nav))
                .bg(bg);
            if !disabled {
                element = element
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed));
            }
            element = focusable(element, theme, bg, fg, disabled);
            if tokens.tab == TabKind::Block {
                element = bordered(
                    element.bg(if selected { bg } else { theme.surface }),
                    3.,
                    theme.outline,
                );
                if selected {
                    element = apply_shadow(element, tokens, theme, 1);
                }
            } else if tokens.tab == TabKind::Pill && selected {
                element = bordered(element, 1., alpha(theme.on_surface, 0.35));
            } else if tokens.tab == TabKind::InsetPill && selected {
                element = apply_inset_shadow(element, tokens, theme);
                if tokens.border_width <= 1. {
                    element = bordered(element, 1., transparent());
                }
            } else if tokens.border_width <= 1. {
                element = bordered(element, 1., transparent());
            }
            if let Some(icon_kind) = icon_kind {
                element = element.child(icon(icon_kind, icon_size::SMALL, fg));
            }
            element.child(label_div_weighted(
                theme.scale,
                tokens,
                text,
                typography::LABEL_LARGE,
                fg,
                FontWeight::NORMAL,
            ))
        }
        TabKind::Bracket => {
            let fg = if selected {
                theme.primary
            } else {
                theme.on_surface_variant
            };
            let shown = if selected {
                format!("[ {} ]", tokens.transform_label(text))
            } else {
                format!("  {}  ", tokens.transform_label(text))
            };
            let hover = mix(theme.bg, fg, state_layer::HOVER);
            let pressed = mix(theme.bg, fg, state_layer::PRESSED);
            let mut element = div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(tokens.density.tab_h))
                .px(space::SM)
                .border_1()
                .border_color(transparent());
            if !disabled {
                element = element
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed));
            }
            element = focusable(element, theme, theme.bg, fg, disabled);
            if let Some(icon_kind) = icon_kind {
                element = element.child(icon(icon_kind, icon_size::SMALL, fg));
            }
            element.child(
                div()
                    .font_family(font::MONO)
                    .text_size(theme.text(typography::LABEL_LARGE))
                    .line_height(theme.line(typography::LABEL_LARGE))
                    .font_weight(if selected {
                        FontWeight::BOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(fg)
                    .child(SharedString::from(shown)),
            )
        }
    }
}

#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
fn render_nav_item(
    tokens: &StyleTokens,
    theme: &Theme,
    id: ElementId,
    placement: NavPlacement,
    icon_kind: Icon,
    text: &SharedString,
    active: bool,
    disabled: bool,
) -> Stateful<Div> {
    let (bg, fg) = if active && tokens.nav == NavKind::BlockBar {
        (theme.primary, theme.on_primary)
    } else if active {
        (theme.row_selected_bg, theme.text)
    } else {
        (transparent(), theme.on_surface_variant)
    };
    let hover = if active {
        mix(bg, fg, state_layer::HOVER)
    } else {
        theme.row_hover_bg
    };
    let pressed = mix(theme.surface_container_low, fg, state_layer::PRESSED);
    match placement {
        NavPlacement::Rail => {
            let mut indicator = div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(44.))
                .h(px(24.))
                .rounded(px(tokens.radius_nav))
                .bg(bg);
            indicator = match tokens.nav {
                NavKind::BlockBar => bordered(
                    indicator.bg(if active { bg } else { theme.surface }),
                    3.,
                    theme.outline,
                ),
                NavKind::GlassPill if active => {
                    bordered(indicator, 1., alpha(theme.on_surface, 0.35))
                }
                NavKind::SoftInset if active => apply_inset_shadow(indicator, tokens, theme),
                NavKind::PromptBar | NavKind::HairlineBar if active => bordered_left(
                    indicator,
                    if tokens.nav == NavKind::PromptBar {
                        3.
                    } else {
                        2.
                    },
                    theme.primary,
                ),
                _ => indicator,
            };
            let mut element = div()
                .id(id)
                .flex()
                .flex_col()
                .items_center()
                .gap_0()
                .py(space::XS)
                .w_full()
                .rounded(px(tokens.radius_nav))
                .border_1()
                .border_color(transparent());
            if !disabled {
                element = element
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed));
            }
            element = focusable(element, theme, bg, fg, disabled);
            element
                .child(indicator.child(icon(icon_kind, icon_size::LARGE, fg)))
                .child(label_div(
                    theme.scale,
                    tokens,
                    text,
                    typography::LABEL_SMALL,
                    fg,
                ))
        }
        NavPlacement::Drawer => {
            let mut element = div()
                .id(id)
                .flex()
                .items_center()
                .gap(space::SM)
                .h(px(tokens.density.nav_row_h))
                .px(space::SM)
                .rounded(px(tokens.radius_nav))
                .bg(bg);
            if !disabled {
                element = element
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed));
            }
            element = focusable(element, theme, bg, fg, disabled);
            element = match tokens.nav {
                NavKind::BlockBar => {
                    let blocked = bordered(
                        element.bg(if active { bg } else { theme.surface }),
                        3.,
                        theme.outline,
                    );
                    if active {
                        apply_shadow(blocked, tokens, theme, 1)
                    } else {
                        blocked
                    }
                }
                NavKind::GlassPill if active => {
                    bordered(element, 1., alpha(theme.on_surface, 0.35))
                }
                NavKind::SoftInset if active => {
                    let inset = apply_inset_shadow(element, tokens, theme);
                    if tokens.border_width <= 1. {
                        bordered(inset, 1., transparent())
                    } else {
                        inset
                    }
                }
                NavKind::PromptBar | NavKind::HairlineBar if active => bordered_left(
                    element,
                    if tokens.nav == NavKind::PromptBar {
                        3.
                    } else {
                        2.
                    },
                    theme.primary,
                ),
                _ => {
                    if tokens.border_width <= 1. {
                        bordered(element, 1., transparent())
                    } else {
                        element
                    }
                }
            };
            if tokens.nav == NavKind::PromptBar {
                element = element.child(label_div(
                    theme.scale,
                    tokens,
                    if active { ">" } else { " " },
                    typography::LABEL_LARGE,
                    theme.primary,
                ));
            }
            element
                .child(icon(icon_kind, icon_size::MEDIUM, fg))
                .child(label_div_weighted(
                    theme.scale,
                    tokens,
                    text,
                    typography::BODY_MEDIUM,
                    fg,
                    FontWeight::NORMAL,
                ))
        }
    }
}

#[allow(clippy::too_many_lines)]
fn render_backdrop(tokens: &StyleTokens, theme: &Theme) -> Div {
    let root = div()
        .relative()
        .overflow_hidden()
        .flex()
        .flex_col()
        .size_full()
        .bg(theme.surface_dim)
        .text_color(theme.text);
    match tokens.backdrop {
        BackdropKind::Flat => root,
        BackdropKind::Aurora => root
            .child(
                div()
                    .absolute()
                    .top(px(-140.))
                    .left(px(180.))
                    .size(px(460.))
                    .rounded(px(999.))
                    .bg(alpha(theme.primary, 0.16)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(320.))
                    .left(px(-120.))
                    .size(px(380.))
                    .rounded(px(999.))
                    .bg(alpha(theme.tertiary, 0.14)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(120.))
                    .left(px(760.))
                    .size(px(300.))
                    .rounded(px(999.))
                    .bg(alpha(theme.secondary, 0.12)),
            ),
        BackdropKind::Paper => root
            .child(
                div()
                    .absolute()
                    .top(px(0.))
                    .left(px(0.))
                    .w_full()
                    .h(px(6.))
                    .bg(theme.primary),
            )
            .child(bordered(
                div()
                    .absolute()
                    .top(px(560.))
                    .left(px(1020.))
                    .size(px(180.)),
                3.,
                alpha(theme.outline, 0.25),
            )),
        BackdropKind::SoftWash => root
            .child(
                div()
                    .absolute()
                    .top(px(-100.))
                    .left(px(240.))
                    .size(px(420.))
                    .rounded(px(999.))
                    .bg(alpha(theme.primary, 0.14)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(420.))
                    .left(px(-80.))
                    .size(px(340.))
                    .rounded(px(999.))
                    .bg(alpha(theme.tertiary, 0.12)),
            ),
        BackdropKind::Scanlines => {
            let mut lines = div()
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full()
                .flex()
                .flex_col();
            for _ in 0..220 {
                lines = lines
                    .child(div().h(px(3.)).w_full())
                    .child(div().h(px(1.)).w_full().bg(alpha(theme.primary, 0.05)));
            }
            root.child(lines)
        }
        BackdropKind::LightFlat => root.child(
            div()
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .w_full()
                .h(px(1.))
                .bg(theme.outline_variant),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_exhaustive_dan_slug_roundtrip() {
        assert_eq!(StyleId::ALL.len(), 6);
        let mut slugs = Vec::new();
        for id in StyleId::ALL {
            let style = style_of(id);
            assert_eq!(style.id(), id);
            assert_eq!(StyleId::from_slug(id.slug()), Some(id));
            assert!(!slugs.contains(&id.slug()), "slug duplikat {}", id.slug());
            slugs.push(id.slug());
            assert_eq!(style.tokens().palette.style_id, id);
        }
        assert_eq!(all_styles().len(), 6);
        assert_eq!(StyleId::from_slug("tidak-ada"), None);
    }

    #[test]
    fn token_tiap_style_berbeda_bukan_hanya_warna() {
        for (index, left) in StyleId::ALL.iter().enumerate() {
            for right in &StyleId::ALL[index + 1..] {
                let a = style_of(*left).tokens();
                let b = style_of(*right).tokens();
                let shape_a = (
                    a.radius_button,
                    a.radius_card,
                    a.radius_chip,
                    a.radius_field,
                    a.border_width,
                );
                let shape_b = (
                    b.radius_button,
                    b.radius_card,
                    b.radius_chip,
                    b.radius_field,
                    b.border_width,
                );
                assert_ne!(shape_a, shape_b, "{left:?} vs {right:?} bentuk sama");
                let kinds_a = (a.shadow, a.tab, a.nav, a.field, a.backdrop);
                let kinds_b = (b.shadow, b.tab, b.nav, b.field, b.backdrop);
                assert_ne!(kinds_a, kinds_b, "{left:?} vs {right:?} komponen sama");
                assert_ne!(a.palette.bg, b.palette.bg, "{left:?} vs {right:?} bg sama");
            }
        }
    }

    #[test]
    fn ciri_khas_tiap_style() {
        let m3 = style_of(StyleId::Material3).tokens();
        assert_eq!(m3.palette.primary, rgb(0x35_b6_c9));
        assert_eq!(m3.palette.bg, rgb(0x1a_1a_1a));
        assert_eq!(m3.tab, TabKind::Indicator);
        assert_eq!(m3.density, Density::DESKTOP);
        assert_eq!(m3.density.button_h, 28.);
        assert_eq!(m3.density.field_h, 30.);
        assert_eq!(m3.radius_field, 6.);
        for id in StyleId::ALL {
            assert_eq!(
                style_of(id).tokens().density,
                Density::DESKTOP,
                "densitas sama semua style: {id:?}"
            );
        }
        for radius in [
            m3.radius_button,
            m3.radius_card,
            m3.radius_chip,
            m3.radius_field,
            m3.radius_nav,
            m3.radius_fab,
        ] {
            assert!(
                (4. ..=6.).contains(&radius),
                "radius M3 ala Bruno 4-6: {radius}"
            );
        }

        let glass = style_of(StyleId::Glass).tokens();
        assert!(glass.translucent);
        assert!(glass.palette.surface_container_low.a < 1.0);
        assert!(glass.radius_card >= 24.);

        let brutalist = style_of(StyleId::Brutalist).tokens();
        assert_eq!(brutalist.radius_button, 0.);
        assert_eq!(brutalist.border_width, 3.);
        assert_eq!(brutalist.shadow, ShadowKind::OffsetHard);
        assert!(brutalist.uppercase_labels);
        assert_eq!(brutalist.transform_label("Kirim"), "KIRIM");

        let soft = style_of(StyleId::Soft).tokens();
        assert_eq!(soft.shadow, ShadowKind::Neumorphic);
        assert_eq!(soft.field, FieldKind::Inset);
        assert_eq!(soft.radius_button, 999.);

        let terminal = style_of(StyleId::Terminal).tokens();
        assert!(terminal.mono_labels);
        assert_eq!(terminal.label_font(), font::MONO);
        assert_eq!(terminal.radius_card, 0.);
        assert_eq!(terminal.backdrop, BackdropKind::Scanlines);
        assert!(terminal.palette.bg.r < 0.05 && terminal.palette.primary.g > 0.9);

        let minimal = style_of(StyleId::MinimalLight).tokens();
        assert!(minimal.palette.bg.r > 0.9, "minimal harus terang");
        assert!(minimal.radius_card <= 8.);
        assert_eq!(minimal.field, FieldKind::Underline);
    }
}
