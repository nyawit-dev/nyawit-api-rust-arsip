//! Token desain dari DESIGN.md nyawit-api:
//! obsidian slate, charcoal surface, electric cyan, method colors.

use gpui::{px, rgb, Pixels, Rgba};

#[derive(Clone, Copy)]
pub struct Theme {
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
}

impl Theme {
    pub fn obsidian() -> Self {
        Self {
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
        }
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
}

impl Default for Theme {
    fn default() -> Self {
        Self::obsidian()
    }
}

/// Spacing rhythm 4px.
pub mod space {
    use super::{px, Pixels};
    pub const XS: Pixels = px(4.);
    pub const SM: Pixels = px(8.);
    pub const MD: Pixels = px(12.);
    pub const LG: Pixels = px(16.);
    pub const XL: Pixels = px(24.);
}

/// Radius tajam 3-6px, bukan pill (DESIGN.md).
pub mod radius {
    use super::{px, Pixels};
    pub const SM: Pixels = px(3.);
    pub const MD: Pixels = px(6.);
}

pub mod font {
    pub const SANS: &str = "Inter";
    pub const MONO: &str = "JetBrains Mono";
}
