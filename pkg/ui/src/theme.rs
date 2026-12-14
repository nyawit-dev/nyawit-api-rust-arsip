//! Token warna per style + skala M3. Style Material3 memakai
//! identitas Nyawit dipertahankan:
//! obsidian slate sebagai surface gelap, electric cyan sebagai
//! primary. Nama role mengikuti M3 (primary/on-primary/container,
//! surface-container bertingkat, outline, error) supaya komponen
//! tidak lagi memakai warna mentah. Field lama (`bg`, `mantle`,
//! `accent`, ...) dipertahankan sebagai alias agar fitur lama tetap
//! terbaca, tetapi komponen baru wajib memakai role M3.

use gpui::{px, rgb, FontWeight, Pixels, Rgba};

use crate::style::{style_of, StyleId, StyleTokens, ThemeStyle};

#[derive(Clone, Copy)]
pub struct Theme {
    /// Style komponen aktif (kontrak `ThemeStyle`); palet warna di
    /// bawah adalah milik style ini. Fitur menerima `Theme` dari
    /// shell dan merender lewat kontrak, bukan komponen M3 langsung.
    pub style_id: StyleId,
    /// Faktor skala teks UI (zoom x `font_size`/14, putaran poles
    /// A): semua ukuran tipografi eksplisit + teks warisan root
    /// dikalikan faktor ini.
    pub scale: f32,
    pub bg: Rgba,
    pub mantle: Rgba,
    pub surface: Rgba,
    pub border: Rgba,
    pub divider: Rgba,
    pub text: Rgba,
    pub text_muted: Rgba,
    pub accent: Rgba,
    pub accent_dim: Rgba,
    pub success: Rgba,
    pub warning: Rgba,
    pub danger: Rgba,
    pub primary: Rgba,
    pub on_primary: Rgba,
    pub primary_container: Rgba,
    pub on_primary_container: Rgba,
    pub secondary: Rgba,
    pub on_secondary: Rgba,
    pub secondary_container: Rgba,
    pub on_secondary_container: Rgba,
    pub tertiary: Rgba,
    pub on_tertiary: Rgba,
    pub tertiary_container: Rgba,
    pub on_tertiary_container: Rgba,
    pub surface_dim: Rgba,
    pub surface_bright: Rgba,
    pub surface_container_lowest: Rgba,
    pub surface_container_low: Rgba,
    pub surface_container: Rgba,
    pub surface_container_high: Rgba,
    pub surface_container_highest: Rgba,
    pub surface_variant: Rgba,
    pub on_surface: Rgba,
    pub on_surface_variant: Rgba,
    pub outline: Rgba,
    pub outline_variant: Rgba,
    pub error: Rgba,
    pub on_error: Rgba,
    pub error_container: Rgba,
    pub on_error_container: Rgba,
    pub inverse_surface: Rgba,
    pub inverse_on_surface: Rgba,
    pub inverse_primary: Rgba,
    pub scrim: Rgba,
}

impl Theme {
    pub fn obsidian() -> Self {
        Self {
            style_id: StyleId::Material3,
            scale: 1.0,
            bg: rgb(0x0d_11_17),
            mantle: rgb(0x16_1b_22),
            surface: rgb(0x21_26_2d),
            border: rgb(0x30_36_3d),
            divider: rgb(0x48_4f_58),
            text: rgb(0xe6_ed_f3),
            text_muted: rgb(0x8b_94_9e),
            accent: rgb(0x00_f0_ff),
            accent_dim: rgb(0x06_b6_d4),
            success: rgb(0x10_b9_81),
            warning: rgb(0xf5_9e_0b),
            danger: rgb(0xf4_3f_5e),
            primary: rgb(0x00_f0_ff),
            on_primary: rgb(0x00_2b_33),
            primary_container: rgb(0x00_4d_5c),
            on_primary_container: rgb(0xa5_f3_fc),
            secondary: rgb(0x67_e8_f9),
            on_secondary: rgb(0x08_33_44),
            secondary_container: rgb(0x15_4e_5e),
            on_secondary_container: rgb(0xc4_f1_f9),
            tertiary: rgb(0xc4_b5_fd),
            on_tertiary: rgb(0x2e_10_65),
            tertiary_container: rgb(0x4c_1d_95),
            on_tertiary_container: rgb(0xede_9fe),
            surface_dim: rgb(0x0d_11_17),
            surface_bright: rgb(0x2d_33_3b),
            surface_container_lowest: rgb(0x09_0c_10),
            surface_container_low: rgb(0x16_1b_22),
            surface_container: rgb(0x1c_21_28),
            surface_container_high: rgb(0x21_26_2d),
            surface_container_highest: rgb(0x2d_33_3b),
            surface_variant: rgb(0x30_36_3d),
            on_surface: rgb(0xe6_ed_f3),
            on_surface_variant: rgb(0xb3_bc_c7),
            outline: rgb(0x8b_94_9e),
            outline_variant: rgb(0x30_36_3d),
            error: rgb(0xfb_71_85),
            on_error: rgb(0x4c_05_19),
            error_container: rgb(0x88_11_37),
            on_error_container: rgb(0xff_e4_e6),
            inverse_surface: rgb(0xe6_ed_f3),
            inverse_on_surface: rgb(0x1c_21_28),
            inverse_primary: rgb(0x0e_74_90),
            scrim: rgb(0x00_00_00),
        }
    }

    /// Tema lengkap (palet + bahasa komponen) untuk satu style.
    pub fn for_style(style_id: StyleId) -> Self {
        style_of(style_id).tokens().palette
    }

    /// Tema dengan skala teks dari Preferences: zoom persen +
    /// ukuran font dasar (14 = 1.0).
    #[must_use]
    pub fn with_scale(mut self, font_size: u16, zoom_percent: u16) -> Self {
        self.scale =
            (f32::from(zoom_percent) / 100.0 * f32::from(font_size.max(8)) / 14.0).clamp(0.5, 2.5);
        self
    }

    /// Terapkan palet warna aksen opsional (preset slug atau `#RRGGBB`)
    /// di atas palet style aktif dengan kontras aman terang/gelap.
    #[must_use]
    pub fn with_accent(mut self, accent: Option<&str>) -> Self {
        let Some(color) = accent.and_then(resolve_accent) else {
            return self;
        };
        let is_light = (self.bg.r + self.bg.g + self.bg.b) > 1.5;
        let luma = 0.299 * color.r + 0.587 * color.g + 0.114 * color.b;
        self.primary = color;
        self.accent = color;
        self.accent_dim = mix(color, self.bg, 0.2);
        self.on_primary = if luma > 0.55 {
            rgb(0x0b_11_17)
        } else {
            rgb(0xff_ff_ff)
        };
        if is_light {
            self.primary_container = mix(self.surface, color, 0.22);
            self.on_primary_container = mix(color, rgb(0x11_18_27), 0.55);
            self.secondary = mix(color, self.on_surface, 0.25);
            self.secondary_container = mix(self.surface, color, 0.16);
            self.on_secondary_container = mix(color, rgb(0x11_18_27), 0.6);
        } else {
            self.primary_container = mix(self.bg, color, 0.28);
            self.on_primary_container = mix(color, rgb(0xff_ff_ff), 0.65);
            self.secondary = mix(color, rgb(0xff_ff_ff), 0.35);
            self.secondary_container = mix(self.surface, color, 0.24);
            self.on_secondary_container = mix(color, rgb(0xff_ff_ff), 0.72);
        }
        self
    }

    /// Ukuran teks tipografi terskala.
    pub fn text(&self, style: TypeStyle) -> Pixels {
        px(f32::from(style.size) * self.scale)
    }

    /// Tinggi baris tipografi terskala.
    pub fn line(&self, style: TypeStyle) -> Pixels {
        px(f32::from(style.line_height) * self.scale)
    }

    /// Spacing terskala (ritme 4px ikut zoom).
    pub fn space(&self, base: f32) -> Pixels {
        px(base * self.scale)
    }

    /// Kontrak komponen style aktif.
    pub fn style(&self) -> &'static dyn ThemeStyle {
        style_of(self.style_id)
    }

    /// Token struktural style aktif (radius/border/shadow/jenis
    /// tab/nav/field/backdrop/tipografi label).
    pub fn tokens(&self) -> StyleTokens {
        self.style().tokens()
    }

    /// Warna badge per method HTTP (token DESIGN.md).
    pub fn method_color(&self, method: &str) -> Rgba {
        match method {
            "GET" => rgb(0x10_b9_81),
            "POST" => rgb(0x06_b6_d4),
            "PUT" => rgb(0xf5_9e_0b),
            "PATCH" => rgb(0xa8_55_f7),
            "DELETE" => rgb(0xf4_3f_5e),
            _ => self.text_muted,
        }
    }

    /// State layer M3: warna konten dicampur ke permukaan dengan
    /// opasitas hover/pressed/focus. GPUI tidak punya ripple, jadi
    /// pressed memakai campuran lebih kuat sebagai umpan balik.
    pub fn state_layer(&self, base: Rgba, content: Rgba, opacity: f32) -> Rgba {
        mix(base, content, opacity)
    }

    /// Latar hover baku dari pasangan (latar, konten).
    pub fn hover_bg(&self, base: Rgba, content: Rgba) -> Rgba {
        mix(base, content, state_layer::HOVER)
    }

    /// Latar pressed baku (sedikit lebih kuat dari opasitas M3
    /// karena GPUI tidak punya ripple sebagai umpan balik).
    pub fn pressed_bg(&self, base: Rgba, content: Rgba) -> Rgba {
        mix(base, content, state_layer::PRESSED + 0.04)
    }

    /// Latar focus baku dari pasangan (latar, konten).
    pub fn focus_bg(&self, base: Rgba, content: Rgba) -> Rgba {
        mix(base, content, state_layer::FOCUS)
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::obsidian()
    }
}

/// Preset color palette aksen aplikasi.
#[derive(Clone, Copy)]
pub struct AccentPreset {
    pub slug: &'static str,
    pub label: &'static str,
    pub color: u32,
}

pub const ACCENT_PRESETS: &[AccentPreset] = &[
    AccentPreset {
        slug: "cyan",
        label: "Cyan",
        color: 0x00_f0_ff,
    },
    AccentPreset {
        slug: "emerald",
        label: "Emerald",
        color: 0x10_b9_81,
    },
    AccentPreset {
        slug: "blue",
        label: "Blue",
        color: 0x3b_82_f6,
    },
    AccentPreset {
        slug: "violet",
        label: "Violet",
        color: 0xa8_55_f7,
    },
    AccentPreset {
        slug: "amber",
        label: "Amber",
        color: 0xf5_9e_0b,
    },
    AccentPreset {
        slug: "rose",
        label: "Rose",
        color: 0xf4_3f_5e,
    },
    AccentPreset {
        slug: "teal",
        label: "Teal",
        color: 0x14_b8_a6,
    },
];

/// Parse warna hex `#RRGGBB` atau `RRGGBB`.
pub fn parse_hex_color(text: &str) -> Option<Rgba> {
    let hex = text.trim().strip_prefix('#').unwrap_or(text.trim());
    if hex.len() != 6 {
        return None;
    }
    u32::from_str_radix(hex, 16).ok().map(rgb)
}

/// Resolusi nama preset (`cyan`, `emerald`, ...) atau kode hex ke `Rgba`.
pub fn resolve_accent(spec: &str) -> Option<Rgba> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(preset) = ACCENT_PRESETS
        .iter()
        .find(|p| p.slug.eq_ignore_ascii_case(trimmed) || p.label.eq_ignore_ascii_case(trimmed))
    {
        return Some(rgb(preset.color));
    }
    parse_hex_color(trimmed)
}

/// Campur dua warna sRGB: `t=0` menghasilkan `a`, `t=1` menghasilkan `b`.
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// Opasitas state layer Material 3.
pub mod state_layer {
    pub const HOVER: f32 = 0.08;
    pub const FOCUS: f32 = 0.12;
    pub const PRESSED: f32 = 0.12;
    pub const DRAGGED: f32 = 0.16;
}

/// Spacing rhythm 4px.
pub mod space {
    use super::{px, Pixels};
    pub const XS: Pixels = px(4.);
    pub const SM: Pixels = px(8.);
    pub const MD: Pixels = px(12.);
    pub const LG: Pixels = px(16.);
    pub const XL: Pixels = px(24.);
    pub const XXL: Pixels = px(32.);
}

/// Token gerak: durasi transisi baku (ms). Komponen memakai
/// nilai ini agar ritme animasi konsisten di semua style;
/// easing baku adalah ease-out (cepat di awal, melambat di
/// akhir) seperti pelepah yang berhenti bergoyang.
pub mod motion {
    /// Umpan balik tekan/hover yang terasa seketika.
    pub const INSTANT_MS: u64 = 80;
    /// Masuknya menu/popover dan pergantian tab.
    pub const ENTER_MS: u64 = 160;
    /// Perpindahan panel/dialog yang lebih besar.
    pub const PANEL_MS: u64 = 240;
    /// Denyut indikator memuat (satu siklus penuh).
    pub const PULSE_MS: u64 = 900;
}

/// Skala bentuk Material 3 (extra-small s/d extra-large + full).
pub mod radius {
    use super::{px, Pixels};
    pub const XS: Pixels = px(4.);
    pub const SM: Pixels = px(8.);
    pub const MD: Pixels = px(12.);
    pub const LG: Pixels = px(16.);
    pub const XL: Pixels = px(28.);
    pub const FULL: Pixels = px(999.);
}

pub mod font {
    pub const SANS: &str = "Inter";
    pub const MONO: &str = "JetBrains Mono";
}

/// Satu gaya tipografi M3: ukuran, tinggi baris, bobot.
#[derive(Clone, Copy)]
pub struct TypeStyle {
    pub size: Pixels,
    pub line_height: Pixels,
    pub weight: FontWeight,
}

const fn style(size: f32, line_height: f32, weight: FontWeight) -> TypeStyle {
    TypeStyle {
        size: px(size),
        line_height: px(line_height),
        weight,
    }
}

/// Skala tipografi Material 3 (display/headline/title/body/label).
pub mod typography {
    use super::{style, FontWeight, TypeStyle};

    pub const DISPLAY_LARGE: TypeStyle = style(57., 64., FontWeight::NORMAL);
    pub const DISPLAY_MEDIUM: TypeStyle = style(45., 52., FontWeight::NORMAL);
    pub const DISPLAY_SMALL: TypeStyle = style(36., 44., FontWeight::NORMAL);
    pub const HEADLINE_LARGE: TypeStyle = style(32., 40., FontWeight::NORMAL);
    pub const HEADLINE_MEDIUM: TypeStyle = style(28., 36., FontWeight::NORMAL);
    pub const HEADLINE_SMALL: TypeStyle = style(24., 32., FontWeight::NORMAL);
    pub const TITLE_LARGE: TypeStyle = style(22., 28., FontWeight::NORMAL);
    pub const TITLE_MEDIUM: TypeStyle = style(16., 24., FontWeight::MEDIUM);
    pub const TITLE_SMALL: TypeStyle = style(14., 20., FontWeight::MEDIUM);
    pub const BODY_LARGE: TypeStyle = style(16., 24., FontWeight::NORMAL);
    pub const BODY_MEDIUM: TypeStyle = style(14., 20., FontWeight::NORMAL);
    pub const BODY_SMALL: TypeStyle = style(12., 16., FontWeight::NORMAL);
    pub const LABEL_LARGE: TypeStyle = style(14., 20., FontWeight::MEDIUM);
    pub const LABEL_MEDIUM: TypeStyle = style(12., 16., FontWeight::MEDIUM);
    pub const LABEL_SMALL: TypeStyle = style(11., 16., FontWeight::MEDIUM);
}

#[cfg(test)]
mod tests {
    use super::{mix, resolve_accent, rgb, typography, Theme};

    #[test]
    fn mix_endpoints_and_midpoint() {
        let theme = Theme::obsidian();
        assert_eq!(mix(theme.bg, theme.primary, 0.0), theme.bg);
        assert_eq!(mix(theme.bg, theme.primary, 1.0), theme.primary);
        let mid = mix(theme.bg, theme.primary, 0.5);
        assert!(mid.g > theme.bg.g && mid.g < theme.primary.g);
        assert_eq!(mix(theme.bg, theme.primary, 2.0), theme.primary);
    }

    #[test]
    fn m3_roles_keep_obsidian_cyan_identity() {
        let theme = Theme::obsidian();
        assert_eq!(theme.primary, theme.accent);
        assert_eq!(theme.surface_dim, theme.bg);
        assert_ne!(theme.on_primary, theme.primary);
        assert_ne!(theme.surface_container_low, theme.surface_container_high);
        assert_ne!(theme.outline, theme.outline_variant);
        assert_ne!(theme.error, theme.on_error);
    }

    #[test]
    fn skala_teks_dari_zoom_dan_font() {
        let theme = Theme::obsidian().with_scale(14, 100);
        assert_eq!(theme.scale, 1.0);
        let big = Theme::obsidian().with_scale(16, 150);
        assert!(big.text(typography::BODY_MEDIUM) > theme.text(typography::BODY_MEDIUM));
        assert!(Theme::obsidian().with_scale(14, 1000).scale <= 2.5);
    }

    #[test]
    fn typography_scale_is_ordered() {
        assert!(typography::DISPLAY_LARGE.size > typography::HEADLINE_LARGE.size);
        assert!(typography::HEADLINE_LARGE.size > typography::TITLE_LARGE.size);
        assert!(typography::TITLE_LARGE.size > typography::BODY_LARGE.size);
        assert!(typography::BODY_LARGE.size > typography::LABEL_SMALL.size);
    }

    #[test]
    fn accent_palette_preset_dan_hex() {
        assert_eq!(resolve_accent("emerald"), Some(rgb(0x10_b9_81)));
        assert_eq!(resolve_accent("#3b82f6"), Some(rgb(0x3b_82_f6)));
        assert_eq!(resolve_accent("bukan-warna"), None);
        let themed = Theme::obsidian().with_accent(Some("violet"));
        assert_eq!(themed.primary, rgb(0xa8_55_f7));
        assert_eq!(themed.accent, rgb(0xa8_55_f7));
    }
}
