//! Token tema: satu-satunya sumber warna, ukuran, dan tipografi komponen.
//!
//! Komponen tidak pernah menyebut warna mentah. Mereka membaca [`Theme`],
//! sehingga mengganti tema cukup dengan menukar satu struct token ini.
//! Tema bawaan satu-satunya saat ini adalah Option A "Hutan Malam":
//! lapisan hijau-obsidian, aksen cyan-green, variabel berwarna amber.

use gpui::{rgb, rgba, Hsla, SharedString};

/// Palet warna lengkap satu tema. Semua field publik agar tema lain bisa
/// dibangun dengan menyalin tema bawaan lalu menimpa token yang berbeda.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorTokens {
    /// Latar terdalam aplikasi, di belakang semua panel.
    pub app_bg: Hsla,
    /// Latar sidebar / pohon koleksi.
    pub sidebar_bg: Hsla,
    /// Latar panel utama (editor, response).
    pub panel_bg: Hsla,
    /// Permukaan kartu dan kontrol diam.
    pub surface: Hsla,
    /// Permukaan terangkat: menu, dialog, popover.
    pub surface_raised: Hsla,
    /// Permukaan saat kursor di atasnya.
    pub surface_hover: Hsla,
    /// Permukaan saat ditekan.
    pub surface_active: Hsla,
    /// Latar item terpilih (baris pohon, tab aktif, chip aktif).
    pub selected_bg: Hsla,
    /// Garis pemisah paling halus.
    pub border_subtle: Hsla,
    /// Garis tepi kontrol standar.
    pub border: Hsla,
    /// Garis tepi tegas: fokus pasif, panel terangkat.
    pub border_strong: Hsla,
    /// Teks utama.
    pub text: Hsla,
    /// Teks pendukung.
    pub text_secondary: Hsla,
    /// Teks redup: placeholder, metadata, shortcut.
    pub text_muted: Hsla,
    /// Teks kontrol nonaktif.
    pub text_disabled: Hsla,
    /// Aksen utama cyan-green: aksi primer, fokus, indikator aktif.
    pub accent: Hsla,
    /// Aksen saat hover.
    pub accent_hover: Hsla,
    /// Aksen saat ditekan.
    pub accent_active: Hsla,
    /// Latar aksen lembut untuk keadaan terpilih.
    pub accent_bg: Hsla,
    /// Teks/ikon di atas permukaan aksen penuh.
    pub on_accent: Hsla,
    /// Warna variabel `{{var}}` yang ter-resolve: amber.
    pub variable: Hsla,
    /// Latar sorotan variabel ter-resolve.
    pub variable_bg: Hsla,
    /// Warna variabel yang tidak ter-resolve.
    pub variable_unresolved: Hsla,
    /// Latar sorotan variabel tidak ter-resolve.
    pub variable_unresolved_bg: Hsla,
    /// Keadaan berhasil.
    pub success: Hsla,
    /// Keadaan peringatan.
    pub warning: Hsla,
    /// Keadaan berbahaya / destruktif.
    pub danger: Hsla,
    /// Aksi destruktif saat hover.
    pub danger_hover: Hsla,
    /// Latar lembut keadaan berbahaya.
    pub danger_bg: Hsla,
    /// Teks/ikon di atas permukaan danger penuh.
    pub on_danger: Hsla,
    /// Informasi netral.
    pub info: Hsla,
    /// Latar seleksi teks.
    pub selection_bg: Hsla,
    /// Warna caret teks.
    pub caret: Hsla,
    /// Selubung gelap di belakang dialog.
    pub overlay: Hsla,
    /// Warna bayangan panel terangkat.
    pub shadow: Hsla,
}

/// Ukuran kontrol desktop terukur (px). Nilai ini kontrak densitas:
/// mengubahnya mengubah seluruh aplikasi sekaligus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// Tinggi tombol standar.
    pub button_height: f32,
    /// Tinggi tombol kecil.
    pub button_height_sm: f32,
    /// Sisi tombol ikon persegi.
    pub icon_button_size: f32,
    /// Tinggi field teks.
    pub input_height: f32,
    /// Tinggi baris pohon koleksi.
    pub tree_row_height: f32,
    /// Tinggi tab dokumen.
    pub tab_height: f32,
    /// Tinggi item menu.
    pub menu_item_height: f32,
    /// Tinggi title bar jendela.
    pub title_bar_height: f32,
    /// Tinggi status bar bawah.
    pub status_bar_height: f32,
    /// Tinggi chip.
    pub chip_height: f32,
    /// Tinggi baris key-value.
    pub kv_row_height: f32,
    /// Lebar rel switch.
    pub switch_width: f32,
    /// Tinggi rel switch.
    pub switch_height: f32,
    /// Sisi kotak checkbox.
    pub checkbox_size: f32,
    /// Ketebalan garis tepi kontrol.
    pub border_width: f32,
    /// Ketebalan indikator aktif (garis bawah tab, caret).
    pub indicator_width: f32,
}

impl Metrics {
    /// Densitas desktop bawaan.
    pub const DESKTOP: Self = Self {
        button_height: 28.0,
        button_height_sm: 24.0,
        icon_button_size: 24.0,
        input_height: 30.0,
        tree_row_height: 27.0,
        tab_height: 34.0,
        menu_item_height: 28.0,
        title_bar_height: 36.0,
        status_bar_height: 28.0,
        chip_height: 22.0,
        kv_row_height: 24.0,
        switch_width: 32.0,
        switch_height: 18.0,
        checkbox_size: 16.0,
        border_width: 1.0,
        indicator_width: 2.0,
    };
}

/// Skala ukuran huruf (px): 11 / 12 / 13 / 14 / 16 / 18.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeScale {
    /// 11px: badge, metadata, label mikro.
    pub micro: f32,
    /// 12px: teks sekunder, menu, pohon.
    pub small: f32,
    /// 13px: teks UI standar.
    pub body: f32,
    /// 14px: teks menonjol, judul panel kecil.
    pub emphasis: f32,
    /// 16px: judul dialog dan empty state.
    pub title: f32,
    /// 18px: judul besar.
    pub heading: f32,
}

impl TypeScale {
    /// Skala huruf bawaan.
    pub const DEFAULT: Self = Self {
        micro: 11.0,
        small: 12.0,
        body: 13.0,
        emphasis: 14.0,
        title: 16.0,
        heading: 18.0,
    };
}

/// Skala spasi (px): 2 / 3 / 4 / 6 / 8 / 10 / 12 / 16.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    /// 2px.
    pub xxs: f32,
    /// 3px.
    pub xs: f32,
    /// 4px.
    pub sm: f32,
    /// 6px.
    pub md: f32,
    /// 8px.
    pub lg: f32,
    /// 10px.
    pub xl: f32,
    /// 12px.
    pub xxl: f32,
    /// 16px.
    pub xxxl: f32,
}

impl Spacing {
    /// Skala spasi bawaan.
    pub const DEFAULT: Self = Self {
        xxs: 2.0,
        xs: 3.0,
        sm: 4.0,
        md: 6.0,
        lg: 8.0,
        xl: 10.0,
        xxl: 12.0,
        xxxl: 16.0,
    };
}

/// Skala radius sudut (px): 4 / 6 / 8, plus pill untuk chip/switch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radius {
    /// 4px: badge, checkbox, sorotan variabel.
    pub sm: f32,
    /// 6px: tombol, input, item menu, baris pohon.
    pub md: f32,
    /// 8px: panel, menu, dialog.
    pub lg: f32,
    /// Radius penuh untuk chip dan switch.
    pub pill: f32,
}

impl Radius {
    /// Skala radius bawaan.
    pub const DEFAULT: Self = Self {
        sm: 4.0,
        md: 6.0,
        lg: 8.0,
        pill: 999.0,
    };
}

/// Satu tema utuh yang bisa ditukar (swap-able). Komponen menerima
/// `Theme` lewat builder `.theme(...)`; tanpa itu dipakai Hutan Malam.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Nama tema untuk ditampilkan di pengaturan.
    pub name: SharedString,
    /// Token warna.
    pub colors: ColorTokens,
    /// Token ukuran kontrol.
    pub metrics: Metrics,
    /// Token skala huruf.
    pub type_scale: TypeScale,
    /// Token spasi.
    pub spacing: Spacing,
    /// Token radius.
    pub radius: Radius,
    /// Keluarga huruf antarmuka.
    pub ui_font: SharedString,
    /// Keluarga huruf monospace untuk URL, body, dan nilai.
    pub mono_font: SharedString,
}

impl Theme {
    /// Option A "Hutan Malam": hijau-obsidian berlapis, aksen cyan-green,
    /// variabel amber. Satu-satunya tema yang disediakan crate ini.
    #[must_use]
    pub fn hutan_malam() -> Self {
        Self {
            name: "Hutan Malam".into(),
            colors: ColorTokens {
                app_bg: rgb(0x0a_10_0d).into(),
                sidebar_bg: rgb(0x0d_16_11).into(),
                panel_bg: rgb(0x10_1b_14).into(),
                surface: rgb(0x15_22_1a).into(),
                surface_raised: rgb(0x1b_2b_20).into(),
                surface_hover: rgb(0x21_35_28).into(),
                surface_active: rgb(0x29_41_31).into(),
                selected_bg: rgb(0x16_3a_2a).into(),
                border_subtle: rgb(0x19_29_1f).into(),
                border: rgb(0x23_37_2a).into(),
                border_strong: rgb(0x32_4f_3c).into(),
                text: rgb(0xe7_f3_e9).into(),
                text_secondary: rgb(0xaa_c0_af).into(),
                text_muted: rgb(0x7d_93_83).into(),
                text_disabled: rgb(0x54_66_5b).into(),
                accent: rgb(0x2f_d8_a7).into(),
                accent_hover: rgb(0x4c_e8_bc).into(),
                accent_active: rgb(0x1f_bf_8f).into(),
                accent_bg: rgb(0x12_3b_2c).into(),
                on_accent: rgb(0x06_23_1a).into(),
                variable: rgb(0xf5_b5_44).into(),
                variable_bg: rgb(0x3a_2c_12).into(),
                variable_unresolved: rgb(0xff_7a_6b).into(),
                variable_unresolved_bg: rgb(0x3d_1e_1a).into(),
                success: rgb(0x4a_de_80).into(),
                warning: rgb(0xf5_b5_44).into(),
                danger: rgb(0xf8_71_71).into(),
                danger_hover: rgb(0xfb_92_92).into(),
                danger_bg: rgb(0x3b_1d_1d).into(),
                on_danger: rgb(0x2b_0d_0d).into(),
                info: rgb(0x38_bd_f8).into(),
                selection_bg: rgb(0x1d_4a_34).into(),
                caret: rgb(0x2f_d8_a7).into(),
                overlay: rgba(0x04_08_06_8c).into(),
                shadow: rgba(0x00_00_00_66).into(),
            },
            metrics: Metrics::DESKTOP,
            type_scale: TypeScale::DEFAULT,
            spacing: Spacing::DEFAULT,
            radius: Radius::DEFAULT,
            ui_font: "Inter".into(),
            mono_font: "JetBrains Mono".into(),
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::hutan_malam()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn densitas_desktop_terukur() {
        let m = Metrics::DESKTOP;
        assert_eq!(m.button_height, 28.0);
        assert_eq!(m.icon_button_size, 24.0);
        assert_eq!(m.input_height, 30.0);
        assert_eq!(m.tree_row_height, 27.0);
        assert_eq!(m.tab_height, 34.0);
        assert_eq!(m.menu_item_height, 28.0);
        assert_eq!(m.title_bar_height, 36.0);
        assert_eq!(m.status_bar_height, 28.0);
    }

    #[test]
    fn skala_tipe_spasi_radius() {
        let t = Theme::hutan_malam();
        assert_eq!(
            [
                t.type_scale.micro,
                t.type_scale.small,
                t.type_scale.body,
                t.type_scale.emphasis,
                t.type_scale.title,
                t.type_scale.heading
            ],
            [11.0, 12.0, 13.0, 14.0, 16.0, 18.0]
        );
        assert_eq!(
            [
                t.spacing.xxs,
                t.spacing.xs,
                t.spacing.sm,
                t.spacing.md,
                t.spacing.lg,
                t.spacing.xl,
                t.spacing.xxl,
                t.spacing.xxxl
            ],
            [2.0, 3.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0]
        );
        assert_eq!([t.radius.sm, t.radius.md, t.radius.lg], [4.0, 6.0, 8.0]);
    }

    #[test]
    fn lapisan_hutan_malam_berbeda_dan_aksen_bukan_latar() {
        let c = Theme::hutan_malam().colors;
        assert_ne!(c.app_bg, c.sidebar_bg);
        assert_ne!(c.sidebar_bg, c.panel_bg);
        assert_ne!(c.panel_bg, c.surface);
        assert_ne!(c.surface, c.surface_raised);
        assert_ne!(c.accent, c.app_bg);
        assert_ne!(c.variable, c.variable_unresolved);
        assert_ne!(c.text, c.text_muted);
    }

    #[test]
    fn tema_bisa_ditukar_dengan_menimpa_token() {
        let mut tema = Theme::hutan_malam();
        tema.name = "Uji".into();
        tema.colors.accent = rgb(0xff_00_00).into();
        assert_eq!(tema.name.as_ref(), "Uji");
        assert_ne!(tema.colors.accent, Theme::hutan_malam().colors.accent);
        assert_eq!(tema.metrics, Metrics::DESKTOP);
    }
}
