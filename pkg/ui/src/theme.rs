//! Token warna per style + skala M3. Style Material3 (default)
//! memakai palet abu netral ala Bruno dengan aksen cyan halus
//! (identitas obsidian/cyan Nyawit dipertahankan, tidak lagi
//! electric). Nama role mengikuti M3 (primary/on-primary/container,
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
    /// Teks sekunder (hierarki #ccc/#bbb/#aaa/#999 di default).
    pub text_secondary: Rgba,
    /// Teks paling redup (hint, metadata).
    pub text_faint: Rgba,
    /// Placeholder field: visibly lighter than real text
    /// (default #aaa @ 60%).
    pub placeholder: Rgba,
    /// Latar hover baris daftar/tree/menu (flat, satu langkah).
    pub row_hover_bg: Rgba,
    /// Latar terpilih baris/tab/chip: flat surface0, bukan
    /// pill berwarna.
    pub row_selected_bg: Rgba,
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
    /// Palet obsidian/cyan lama: basis turunan lima style lain
    /// (Glass/Brutalist/Soft/Terminal/MinimalLight menimpa field
    /// di atasnya), jadi nilainya dipertahankan apa adanya agar
    /// style tersebut tidak berubah. Default Material3 memakai
    /// [`Theme::neutral_gray`].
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
            text_secondary: rgb(0xb3_bc_c7),
            text_faint: rgb(0x8b_94_9e),
            placeholder: rgb(0x8b_94_9e).opacity(0.6),
            row_hover_bg: rgb(0x16_1b_22),
            row_selected_bg: rgb(0x21_26_2d),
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

    /// Palet default Material3: ramp abu netral Bruno terukur
    /// (bg #1a1a1a, mantle #222224, surface0 #26292b, border
    /// #2a/#333/#444/#555, teks #ccc/#bbb/#aaa/#999), aksen cyan
    /// halus sebagai primary (identitas Nyawit), teks dasar
    /// 13px langsung dari token tipografi (skala 1.0 pada font
    /// settings bawaan 14/zoom 100, tanpa hack 13/14).
    pub fn neutral_gray() -> Self {
        Self {
            style_id: StyleId::Material3,
            scale: 1.0,
            bg: rgb(0x1a_1a_1a),
            mantle: rgb(0x22_22_24),
            surface: rgb(0x26_29_2b),
            border: rgb(0x44_44_44),
            divider: rgb(0x2a_2a_2a),
            text: rgb(0xcc_cc_cc),
            text_muted: rgb(0xaa_aa_aa),
            text_secondary: rgb(0xbb_bb_bb),
            text_faint: rgb(0x99_99_99),
            placeholder: rgb(0xaa_aa_aa).opacity(0.6),
            row_hover_bg: rgb(0x22_22_24),
            row_selected_bg: rgb(0x26_29_2b),
            accent: rgb(0x35_b6_c9),
            accent_dim: rgb(0x25_87_9a),
            success: rgb(0x73_e8_9a),
            warning: rgb(0xf6_ab_79),
            danger: rgb(0xe2_6c_5a),
            primary: rgb(0x35_b6_c9),
            on_primary: rgb(0x0a_2e_35),
            primary_container: rgb(0x1d_3a_40),
            on_primary_container: rgb(0xa8_dd_e6),
            secondary: rgb(0xaa_aa_aa),
            on_secondary: rgb(0x1a_1a_1a),
            secondary_container: rgb(0x26_29_2b),
            on_secondary_container: rgb(0xcc_cc_cc),
            tertiary: rgb(0xb8_a8_c8),
            on_tertiary: rgb(0x2e_26_38),
            tertiary_container: rgb(0x3a_32_47),
            on_tertiary_container: rgb(0xe2_d9_ee),
            surface_dim: rgb(0x1a_1a_1a),
            surface_bright: rgb(0x3a_3d_3f),
            surface_container_lowest: rgb(0x14_14_14),
            surface_container_low: rgb(0x22_22_24),
            surface_container: rgb(0x26_29_2b),
            surface_container_high: rgb(0x2a_2a_2a),
            surface_container_highest: rgb(0x3a_3d_3f),
            surface_variant: rgb(0x26_29_2b),
            on_surface: rgb(0xcc_cc_cc),
            on_surface_variant: rgb(0xbb_bb_bb),
            outline: rgb(0x55_55_55),
            outline_variant: rgb(0x33_33_33),
            error: rgb(0xe2_6c_5a),
            on_error: rgb(0x3d_0f_14),
            error_container: rgb(0xe2_6c_5a).opacity(0.15),
            on_error_container: rgb(0xf5_d7_db),
            inverse_surface: rgb(0x22_22_24),
            inverse_on_surface: rgb(0xcc_cc_cc),
            inverse_primary: rgb(0x1f_7d_8f),
            scrim: rgb(0x00_00_00),
        }
    }

    /// Tema lengkap (palet + bahasa komponen) untuk satu style.
    pub fn for_style(style_id: StyleId) -> Self {
        style_of(style_id).tokens().palette
    }

    /// Tema dengan skala teks dari Preferences: zoom persen +
    /// ukuran font dasar (14 = 1.0). Token tipografi sendiri
    /// sudah 11/12/13/14/16/18 (body 13px ala Bruno pada
    /// settings bawaan), jadi tidak ada lagi faktor hack 13/14:
    /// zoom/font mengalikan dari token apa adanya, sama untuk
    /// keenam style.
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
            // Selected tetap flat surface0, aksen hanya sentuhan
            // tipis (bukan pill berwarna).
            self.secondary_container = mix(self.row_selected_bg, color, 0.08);
            self.on_secondary_container = self.text;
        } else {
            self.primary_container = mix(self.bg, color, 0.28);
            self.on_primary_container = mix(color, rgb(0xff_ff_ff), 0.65);
            self.secondary = mix(color, rgb(0xff_ff_ff), 0.35);
            self.secondary_container = mix(self.row_selected_bg, color, 0.08);
            self.on_secondary_container = self.text;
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

    /// Warna method HTTP pastel ala Bruno (hsl terukur):
    /// GET 140/72/68, POST 202/88/72, PUT+PATCH 24/88/72,
    /// DELETE 8/70/62, OPTIONS 170/70/60, HEAD 190/82/72.
    /// Dipakai sebagai teks polos (`components::method_label`),
    /// bukan chip terisi.
    pub fn method_color(&self, method: &str) -> Rgba {
        match method {
            "GET" => rgb(0x73_e8_9a),
            "POST" => rgb(0x79_c8_f6),
            "PUT" | "PATCH" => rgb(0xf6_ab_79),
            "DELETE" => rgb(0xe2_6c_5a),
            "OPTIONS" => rgb(0x52_e0_c9),
            "HEAD" => rgb(0x7d_df_f2),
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
        Self::neutral_gray()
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

/// Spacing desktop rapat: langkah kecil 2/4/6/8/10/12/16
/// (tanpa 2/3/6/10 semua jarak membulat ke 8/12/16).
pub mod space {
    use super::{px, Pixels};
    pub const XXS: Pixels = px(2.);
    pub const XS: Pixels = px(4.);
    pub const S6: Pixels = px(6.);
    pub const SM: Pixels = px(8.);
    pub const M10: Pixels = px(10.);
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

/// Skala radius desktop: 4/6/8/10/12 + full (6 = basis field/
/// button/kartu, 4 = chip/menu-item/icon-button).
pub mod radius {
    use super::{px, Pixels};
    pub const XS: Pixels = px(4.);
    pub const SM: Pixels = px(6.);
    pub const MD: Pixels = px(8.);
    pub const LG: Pixels = px(10.);
    pub const XL: Pixels = px(12.);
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

/// Skala tipografi desktop terukur: 11/12/13/14/16/18, bobot
/// 400 body / 500 label / 600 emphasis+method. Nama konstanta
/// M3 lama dipertahankan (API kompatibel) tetapi ukuran
/// efektifnya kini persis skala itu pada skala 1.0 — tidak ada
/// lagi display 57px atau hack 13/14. Line-height kontrol ~1
/// (label), body ~1.45.
pub mod typography {
    use super::{style, FontWeight, TypeStyle};

    pub const XS: TypeStyle = style(11., 14., FontWeight::NORMAL);
    pub const SM: TypeStyle = style(12., 16., FontWeight::NORMAL);
    pub const BASE: TypeStyle = style(13., 19., FontWeight::NORMAL);
    pub const MD: TypeStyle = style(14., 20., FontWeight::NORMAL);
    pub const LG: TypeStyle = style(16., 22., FontWeight::MEDIUM);
    pub const XL: TypeStyle = style(18., 24., FontWeight::SEMIBOLD);

    pub const WEIGHT_BODY: FontWeight = FontWeight::NORMAL;
    pub const WEIGHT_LABEL: FontWeight = FontWeight::MEDIUM;
    pub const WEIGHT_EMPHASIS: FontWeight = FontWeight::SEMIBOLD;

    pub const DISPLAY_LARGE: TypeStyle = style(24., 30., FontWeight::SEMIBOLD);
    pub const DISPLAY_MEDIUM: TypeStyle = style(20., 26., FontWeight::SEMIBOLD);
    pub const DISPLAY_SMALL: TypeStyle = XL;
    pub const HEADLINE_LARGE: TypeStyle = XL;
    pub const HEADLINE_MEDIUM: TypeStyle = LG;
    pub const HEADLINE_SMALL: TypeStyle = style(14., 20., FontWeight::SEMIBOLD);
    pub const TITLE_LARGE: TypeStyle = XL;
    pub const TITLE_MEDIUM: TypeStyle = style(14., 20., FontWeight::MEDIUM);
    pub const TITLE_SMALL: TypeStyle = style(13., 18., FontWeight::MEDIUM);
    pub const BODY_LARGE: TypeStyle = MD;
    pub const BODY_MEDIUM: TypeStyle = BASE;
    pub const BODY_SMALL: TypeStyle = SM;
    pub const LABEL_LARGE: TypeStyle = style(12., 16., FontWeight::MEDIUM);
    pub const LABEL_MEDIUM: TypeStyle = style(12., 16., FontWeight::MEDIUM);
    pub const LABEL_SMALL: TypeStyle = style(11., 14., FontWeight::MEDIUM);
}

#[cfg(test)]
mod tests {
    use super::{mix, px, resolve_accent, rgb, typography, StyleId, Theme};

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
    fn m3_default_abu_netral_aksen_cyan_halus() {
        let theme = Theme::neutral_gray();
        assert_eq!(Theme::default().bg, theme.bg);
        assert_eq!(theme.primary, theme.accent);
        assert_eq!(theme.surface_dim, theme.bg);
        assert_ne!(theme.on_primary, theme.primary);
        assert_ne!(theme.surface_container_low, theme.surface_container_high);
        assert_ne!(theme.outline, theme.outline_variant);
        assert_ne!(theme.error, theme.on_error);
        // Ramp Bruno terukur persis.
        assert_eq!(theme.bg, rgb(0x1a_1a_1a));
        assert_eq!(theme.mantle, rgb(0x22_22_24));
        assert_eq!(theme.surface, rgb(0x26_29_2b));
        assert_eq!(theme.divider, rgb(0x2a_2a_2a));
        assert_eq!(theme.outline_variant, rgb(0x33_33_33));
        assert_eq!(theme.border, rgb(0x44_44_44));
        assert_eq!(theme.outline, rgb(0x55_55_55));
        assert_eq!(theme.text, rgb(0xcc_cc_cc));
        assert_eq!(theme.text_secondary, rgb(0xbb_bb_bb));
        assert_eq!(theme.text_muted, rgb(0xaa_aa_aa));
        assert_eq!(theme.text_faint, rgb(0x99_99_99));
        assert!((theme.placeholder.a - 0.6).abs() < f32::EPSILON);
        // Selected flat surface0, hover mantle: bukan pill tint.
        assert_eq!(theme.row_selected_bg, theme.surface);
        assert_eq!(theme.row_hover_bg, theme.mantle);
        assert_eq!(theme.secondary_container, theme.row_selected_bg);
        assert_eq!(theme.on_secondary_container, theme.text);
        assert!(theme.primary.b > theme.primary.g && theme.primary.g > theme.primary.r);
        assert!(theme.primary.g < 0.85, "cyan halus, bukan electric");
    }

    #[test]
    fn skala_teks_dari_zoom_dan_font() {
        let theme = Theme::neutral_gray().with_scale(14, 100);
        assert_eq!(theme.scale, 1.0, "tanpa hack 13/14");
        assert_eq!(theme.text(typography::BODY_MEDIUM), px(13.));
        assert_eq!(theme.text(typography::LABEL_LARGE), px(12.));
        assert_eq!(theme.text(typography::BODY_SMALL), px(12.));
        assert_eq!(theme.text(typography::LABEL_SMALL), px(11.));
        let glass = Theme::for_style(StyleId::Glass).with_scale(14, 100);
        assert_eq!(glass.scale, 1.0, "skala sama untuk semua style");
        let big = Theme::neutral_gray().with_scale(16, 150);
        assert!(big.text(typography::BODY_MEDIUM) > theme.text(typography::BODY_MEDIUM));
        assert!(Theme::neutral_gray().with_scale(14, 1000).scale <= 2.5);
    }

    #[test]
    fn typography_scale_is_ordered() {
        assert!(typography::DISPLAY_LARGE.size > typography::HEADLINE_LARGE.size);
        assert!(typography::TITLE_LARGE.size > typography::BODY_LARGE.size);
        assert_eq!(typography::XS.size, px(11.));
        assert_eq!(typography::SM.size, px(12.));
        assert_eq!(typography::BASE.size, px(13.));
        assert_eq!(typography::MD.size, px(14.));
        assert_eq!(typography::LG.size, px(16.));
        assert_eq!(typography::XL.size, px(18.));
        assert!(typography::BODY_LARGE.size > typography::LABEL_SMALL.size);
    }

    #[test]
    fn method_pastel_bruno() {
        let theme = Theme::neutral_gray();
        assert_eq!(theme.method_color("GET"), rgb(0x73_e8_9a));
        assert_eq!(theme.method_color("POST"), rgb(0x79_c8_f6));
        assert_eq!(theme.method_color("PUT"), theme.method_color("PATCH"));
        assert_eq!(theme.method_color("PUT"), rgb(0xf6_ab_79));
        assert_eq!(theme.method_color("DELETE"), rgb(0xe2_6c_5a));
        assert_ne!(theme.method_color("OPTIONS"), theme.method_color("HEAD"));
        assert_eq!(theme.method_color("GRAPHQL"), theme.text_muted);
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
