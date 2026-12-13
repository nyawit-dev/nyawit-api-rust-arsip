//! Sistem ikon vektor Nyawit: ikon garis (stroke) 24x24 digambar
//! sebagai SVG inline dan dirender GPUI lewat `svg().data(...)`.
//! GPUI memakai SVG sebagai alpha mask, jadi warna ikon mengikuti
//! `text_color` elemen — satu aset untuk semua warna/state.
//! Tanpa file aset eksternal dan tanpa font ikon: ikon ikut
//! ter-compile ke binary dan tajam di semua skala.

use gpui::{prelude::*, svg, Pixels, Rgba, Svg};

/// Ikon yang tersedia. Tambah varian baru di sini + markup-nya di
/// `markup()` + daftarkan di `ALL` agar katalog/test ikut melihat.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Send,
    Plus,
    Close,
    Trash,
    Folder,
    FolderOpen,
    History,
    Settings,
    Save,
    Import,
    Export,
    Play,
    Stop,
    Check,
    ChevronDown,
    ChevronRight,
    Search,
    Copy,
    Download,
    Refresh,
    Plug,
    Bolt,
    Key,
    Cookie,
    Globe,
    Code,
    Clock,
    Star,
    Bookmark,
    Edit,
    Layers,
    Terminal,
    Palette,
}

impl Icon {
    pub const ALL: [Icon; 33] = [
        Icon::Send,
        Icon::Plus,
        Icon::Close,
        Icon::Trash,
        Icon::Folder,
        Icon::FolderOpen,
        Icon::History,
        Icon::Settings,
        Icon::Save,
        Icon::Import,
        Icon::Export,
        Icon::Play,
        Icon::Stop,
        Icon::Check,
        Icon::ChevronDown,
        Icon::ChevronRight,
        Icon::Search,
        Icon::Copy,
        Icon::Download,
        Icon::Refresh,
        Icon::Plug,
        Icon::Bolt,
        Icon::Key,
        Icon::Cookie,
        Icon::Globe,
        Icon::Code,
        Icon::Clock,
        Icon::Star,
        Icon::Bookmark,
        Icon::Edit,
        Icon::Layers,
        Icon::Terminal,
        Icon::Palette,
    ];

    /// Nama kebab-case untuk katalog dokumentasi.
    pub fn name(self) -> &'static str {
        match self {
            Icon::Send => "send",
            Icon::Plus => "plus",
            Icon::Close => "close",
            Icon::Trash => "trash",
            Icon::Folder => "folder",
            Icon::FolderOpen => "folder-open",
            Icon::History => "history",
            Icon::Settings => "settings",
            Icon::Save => "save",
            Icon::Import => "import",
            Icon::Export => "export",
            Icon::Play => "play",
            Icon::Stop => "stop",
            Icon::Check => "check",
            Icon::ChevronDown => "chevron-down",
            Icon::ChevronRight => "chevron-right",
            Icon::Search => "search",
            Icon::Copy => "copy",
            Icon::Download => "download",
            Icon::Refresh => "refresh",
            Icon::Plug => "plug",
            Icon::Bolt => "bolt",
            Icon::Key => "key",
            Icon::Cookie => "cookie",
            Icon::Globe => "globe",
            Icon::Code => "code",
            Icon::Clock => "clock",
            Icon::Star => "star",
            Icon::Bookmark => "bookmark",
            Icon::Edit => "edit",
            Icon::Layers => "layers",
            Icon::Terminal => "terminal",
            Icon::Palette => "palette",
        }
    }

    /// Markup SVG bagian dalam (path/circle/rect) pada grid 24.
    fn markup(self) -> &'static str {
        match self {
            Icon::Send => {
                "<path d=\"M22 2 11 13\"/><path d=\"M22 2 15 22l-4-9-9-4Z\"/>"
            }
            Icon::Plus => "<path d=\"M12 5v14M5 12h14\"/>",
            Icon::Close => "<path d=\"M18 6 6 18M6 6l12 12\"/>",
            Icon::Trash => {
                "<path d=\"M3 6h18M8 6V4h8v2M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6M10 11v6M14 11v6\"/>"
            }
            Icon::Folder => {
                "<path d=\"M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z\"/>"
            }
            Icon::FolderOpen => {
                "<path d=\"M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v1H3Z\"/><path d=\"M3 18l2-8h16l-2 8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z\"/>"
            }
            Icon::History => {
                "<path d=\"M3 12a9 9 0 1 0 3-6.7L3 8\"/><path d=\"M3 3v5h5\"/><path d=\"M12 7v5l3 2\"/>"
            }
            Icon::Settings => {
                "<circle cx=\"12\" cy=\"12\" r=\"3.2\"/><path d=\"M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M18.7 5.3l-2.1 2.1M7.4 16.6l-2.1 2.1\"/>"
            }
            Icon::Save => {
                "<path d=\"M5 3h11l5 5v13H5Z\"/><path d=\"M8 3v5h8V3\"/><path d=\"M8 21v-7h8v7\"/>"
            }
            Icon::Import => {
                "<path d=\"M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4\"/><path d=\"m10 17 5-5-5-5\"/><path d=\"M15 12H3\"/>"
            }
            Icon::Export => {
                "<path d=\"M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4\"/><path d=\"m16 17 5-5-5-5\"/><path d=\"M21 12H9\"/>"
            }
            Icon::Play => "<path d=\"M6 4l14 8-14 8Z\"/>",
            Icon::Stop => "<rect x=\"6\" y=\"6\" width=\"12\" height=\"12\" rx=\"2\"/>",
            Icon::Check => "<path d=\"m4 12.5 5.5 5.5L20 6.5\"/>",
            Icon::ChevronDown => "<path d=\"m6 9 6 6 6-6\"/>",
            Icon::ChevronRight => "<path d=\"m9 6 6 6-6 6\"/>",
            Icon::Search => {
                "<circle cx=\"11\" cy=\"11\" r=\"7\"/><path d=\"m21 21-4.3-4.3\"/>"
            }
            Icon::Copy => {
                "<rect x=\"9\" y=\"9\" width=\"12\" height=\"12\" rx=\"2\"/><path d=\"M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1\"/>"
            }
            Icon::Download => {
                "<path d=\"M12 3v12\"/><path d=\"m7 10 5 5 5-5\"/><path d=\"M3 17v2a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-2\"/>"
            }
            Icon::Refresh => {
                "<path d=\"M21 12a9 9 0 1 1-2.6-6.4L21 8\"/><path d=\"M21 3v5h-5\"/>"
            }
            Icon::Plug => {
                "<path d=\"M9 2v6M15 2v6\"/><path d=\"M6 8h12v3a6 6 0 0 1-12 0Z\"/><path d=\"M12 17v5\"/>"
            }
            Icon::Bolt => "<path d=\"M13 2 4 14h6l-1 8 9-12h-6Z\"/>",
            Icon::Key => {
                "<circle cx=\"7.5\" cy=\"16.5\" r=\"4.5\"/><path d=\"m10.8 13.2 9.2-9.2\"/><path d=\"m15 6 3 3M18 3l3 3\"/>"
            }
            Icon::Cookie => {
                "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path stroke-width=\"3\" d=\"M8.5 9.5h.01M15.5 8.5h.01M10 15h.01M16 14.5h.01\"/>"
            }
            Icon::Globe => {
                "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M3 12h18\"/><path d=\"M12 3a14 14 0 0 1 0 18 14 14 0 0 1 0-18Z\"/>"
            }
            Icon::Code => "<path d=\"m8 6-6 6 6 6M16 6l6 6-6 6\"/>",
            Icon::Clock => {
                "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M12 7v5l3 2\"/>"
            }
            Icon::Star => {
                "<path d=\"m12 3 2.7 5.6 6.1.8-4.5 4.2 1.1 6.1L12 16.8l-5.4 2.9 1.1-6.1L3.2 9.4l6.1-.8Z\"/>"
            }
            Icon::Bookmark => "<path d=\"M6 3h12v18l-6-4-6 4Z\"/>",
            Icon::Edit => {
                "<path d=\"M17 3a2.8 2.8 0 1 1 4 4L8 20l-5 1 1-5Z\"/><path d=\"m15 5 4 4\"/>"
            }
            Icon::Layers => {
                "<path d=\"m12 3 9 5-9 5-9-5Z\"/><path d=\"m3 13 9 5 9-5\"/>"
            }
            Icon::Terminal => {
                "<rect x=\"3\" y=\"4\" width=\"18\" height=\"16\" rx=\"2\"/><path d=\"m7 9 3 3-3 3M12 15h5\"/>"
            }
            Icon::Palette => {
                "<path d=\"M12 3a9 9 0 1 0 0 18c1.4 0 2-.9 2-1.9 0-.8-.5-1.4.5-2.3.7-.7 1.8-.8 2.9-.8A3.7 3.7 0 0 0 21 12.3C21 7.2 17 3 12 3Z\"/><path stroke-width=\"3\" d=\"M7.5 10.5h.01M12 7.5h.01M16.5 10.5h.01\"/>"
            }
        }
    }

    /// Dokumen SVG lengkap ikon ini (stroke hitam; warna akhir
    /// berasal dari tint `text_color` GPUI).
    pub fn svg_document(self) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" \
             fill=\"none\" stroke=\"#000\" stroke-width=\"2\" \
             stroke-linecap=\"round\" stroke-linejoin=\"round\">{}</svg>",
            self.markup()
        )
    }

    /// Elemen ikon GPUI dengan ukuran dan warna tertentu.
    pub fn element(self, size: Pixels, color: Rgba) -> Svg {
        let document = self.svg_document();
        svg()
            .data(document.as_bytes())
            .size(size)
            .flex_none()
            .text_color(color)
    }
}

/// Komponen ikon: `icon(Icon::Send, px(18.), theme.primary)`.
pub fn icon(icon: Icon, size: Pixels, color: Rgba) -> Svg {
    icon.element(size, color)
}

/// Ukuran ikon baku M3 di dalam tombol/chip (18) dan FAB (24).
pub mod icon_size {
    use gpui::{px, Pixels};
    pub const SMALL: Pixels = px(16.);
    pub const MEDIUM: Pixels = px(18.);
    pub const LARGE: Pixels = px(24.);
}

#[cfg(test)]
mod tests {
    use super::Icon;
    use std::collections::BTreeSet;

    #[test]
    fn every_icon_has_unique_name_and_valid_svg_shell() {
        let mut names = BTreeSet::new();
        for icon in Icon::ALL {
            assert!(
                names.insert(icon.name()),
                "nama ikon duplikat: {}",
                icon.name()
            );
            let document = icon.svg_document();
            assert!(document.starts_with("<svg"), "{}", icon.name());
            assert!(
                document.contains("viewBox=\"0 0 24 24\""),
                "{}",
                icon.name()
            );
            assert!(document.ends_with("</svg>"), "{}", icon.name());
            assert!(
                document.len() > 120,
                "markup terlalu pendek: {}",
                icon.name()
            );
        }
        assert_eq!(names.len(), 33);
    }
}
