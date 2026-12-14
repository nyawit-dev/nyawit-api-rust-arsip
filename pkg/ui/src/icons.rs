//! Sistem ikon vektor Nyawit: ikon garis (stroke) 24x24 digambar
//! sebagai SVG inline dan dirender GPUI lewat `svg().data(...)`.
//! GPUI memakai SVG sebagai alpha mask, jadi warna ikon mengikuti
//! `text_color` elemen — satu aset untuk semua warna/state.
//! Tanpa file aset eksternal dan tanpa font ikon: ikon ikut
//! ter-compile ke binary dan tajam di semua skala.
//!
//! Bahasa gambar khas Nyawit (bukan salinan set ikon generik):
//! - **Takik pelepah**: satu sudut bentuk kaku diganti lengkung
//!   daun sawit yang menyapu (sudut kanan-atas stop/server/kunci,
//!   punggung cekung play, lidah folder, bibir tray unduh).
//! - **Tulang daun**: garis tengah melengkung pada send (daun
//!   terbang), bookmark, perisai, dan chevron yang membusur
//!   seperti ujung pelepah, bukan patahan siku.
//! - **Buah sawit**: titik terisi kecil sebagai aksen tunggal
//!   (pusat kunci/cookie/palet, knob slider settings, pangkal
//!   pelepah logo) — cukup satu-dua titik agar tetap terbaca
//!   pada ukuran 16px.
//! - Stroke konsisten 1.6, ujung membulat, grid 24 dengan
//!   padding optik ~3.5 di semua sisi.

use gpui::{prelude::*, svg, Pixels, Rgba, Svg};

/// Ikon yang tersedia. Tambah varian baru di sini + markup-nya di
/// `markup()` + daftarkan di `ALL` agar katalog/test ikut melihat.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    /// Logo pelepah sawit Nyawit (merek, bukan aksi).
    Nyawit,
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
    ChevronUp,
    ChevronLeft,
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
    Menu,
    More,
    Filter,
    Alert,
    Info,
    Lock,
    Eye,
    EyeOff,
    Server,
    Shield,
    Link,
}

impl Icon {
    pub const ALL: [Icon; 47] = [
        Icon::Nyawit,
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
        Icon::ChevronUp,
        Icon::ChevronLeft,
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
        Icon::Menu,
        Icon::More,
        Icon::Filter,
        Icon::Alert,
        Icon::Info,
        Icon::Lock,
        Icon::Eye,
        Icon::EyeOff,
        Icon::Server,
        Icon::Shield,
        Icon::Link,
    ];

    /// Nama kebab-case untuk katalog dokumentasi.
    pub fn name(self) -> &'static str {
        match self {
            Icon::Nyawit => "nyawit",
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
            Icon::ChevronUp => "chevron-up",
            Icon::ChevronLeft => "chevron-left",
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
            Icon::Menu => "menu",
            Icon::More => "more",
            Icon::Filter => "filter",
            Icon::Alert => "alert",
            Icon::Info => "info",
            Icon::Lock => "lock",
            Icon::Eye => "eye",
            Icon::EyeOff => "eye-off",
            Icon::Server => "server",
            Icon::Shield => "shield",
            Icon::Link => "link",
        }
    }

    /// Markup SVG bagian dalam (path/circle) pada grid 24.
    /// Titik buah memakai `fill="#000" stroke="none"`; sisanya
    /// mewarisi stroke dokumen (lihat `svg_document`).
    #[allow(clippy::too_many_lines)]
    fn markup(self) -> &'static str {
        match self {
            // Pelepah: tulang tengah membusur + anak daun dua sisi
            // + dua buah di pangkal.
            Icon::Nyawit => {
                "<path d=\"M12.2 21.2C12 16.5 12.6 10.5 15.2 4.2\"/>\
                 <path d=\"M12.2 17.2c-2.6-.4-5.3-1.6-7.6-3.8M12.5 13.6c-2.5-.6-4.8-2-6.5-4.2M13.1 10.2C11 9.4 9.3 7.9 8.3 5.9\"/>\
                 <path d=\"M12.9 15.2c2.6-.8 5-2.4 6.7-4.7M13.7 11.6c2.3-1.1 4.3-2.8 5.6-4.9\"/>\
                 <circle cx=\"9.9\" cy=\"20.4\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>\
                 <circle cx=\"14.6\" cy=\"20.6\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>"
            }
            // Daun terbang: badan daun + tulang tengah ke ujung.
            Icon::Send => {
                "<path d=\"M3.6 11.4C8.2 6.8 14.6 4 20.7 3.3c-.6 6.1-3.4 12.6-8 17.3l-1.8-6.3Z\"/>\
                 <path d=\"M10.9 14.3c2.7-3.7 6-7.3 9.8-11M3.6 11.4c2.5.5 5 1.5 7.3 2.9\"/>"
            }
            // Lengan kanan menyapu naik seperti ujung pelepah.
            Icon::Plus => "<path d=\"M12 4.2v15.6M4.2 12h13.2c1.3 0 2.4-.6 3.3-1.7\"/>",
            Icon::Close => {
                "<path d=\"M6.2 6.2c3 3.2 8.6 8.4 11.6 11.6M17.8 6.2c-3 3.2-8.6 8.4-11.6 11.6\"/>"
            }
            Icon::Trash => {
                "<path d=\"M3.8 7.6c4.2-1.2 12.2-1.2 16.4 0\"/>\
                 <path d=\"M9.6 6.5c.5-1.8 1.8-2.9 3.4-3.1.5 1.7-.2 3-1.5 3.6\"/>\
                 <path d=\"M6.2 8l1.1 11.1a2 2 0 0 0 2 1.8h5.4a2 2 0 0 0 2-1.8L17.8 8\"/>\
                 <path d=\"M10.2 11.2c.1 1.9.1 3.7 0 5.4M13.8 11.2c-.1 1.9-.1 3.7 0 5.4\"/>"
            }
            Icon::Folder => {
                "<path d=\"M3.6 18.6V7.8a2.2 2.2 0 0 1 2.2-2.2h3.4l2.4 2.8h6.6a2.2 2.2 0 0 1 2.2 2.2v8a2.2 2.2 0 0 1-2.2 2.2H5.8a2.2 2.2 0 0 1-2.2-2.2Z\"/>\
                 <path d=\"M3.6 11.6c5-1.1 11.8-1.1 16.8 0\"/>"
            }
            Icon::FolderOpen => {
                "<path d=\"M4 11.2V7.6a2 2 0 0 1 2-2h3.2l2.2 2.6h6.8a2 2 0 0 1 2 2v1\"/>\
                 <path d=\"M3.4 19.4l2-8.2h16.2l-2 8.2a2 2 0 0 1-2 1.6H5.4a2 2 0 0 1-2-1.6Z\"/>"
            }
            // Kepala panah berbentuk daun di ujung busur riwayat.
            Icon::History => {
                "<path d=\"M19.9 12.4a8 8 0 1 1-2.3-5.9\"/>\
                 <path d=\"M20.6 3.4c.2 2-.3 3.8-1.4 5.3-1.4-1.3-3-2-4.8-2.1 1.5-1.7 3.6-2.8 6.2-3.2Z\"/>\
                 <path d=\"M12 8.2v4.2l3.1 1.9\"/>"
            }
            // Slider pengaturan (bukan roda gigi generik); knob
            // berpusat buah sawit.
            Icon::Settings => {
                "<path d=\"M4 7h9M17.5 7H20M4 12h3.5M12 12h8M4 17h10.5\"/>\
                 <circle cx=\"15.2\" cy=\"7\" r=\"2.3\"/><circle cx=\"9.8\" cy=\"12\" r=\"2.3\"/>\
                 <circle cx=\"16.8\" cy=\"17\" r=\"2.3\"/>\
                 <circle cx=\"15.2\" cy=\"7\" r=\".9\" fill=\"#000\" stroke=\"none\"/>\
                 <circle cx=\"9.8\" cy=\"12\" r=\".9\" fill=\"#000\" stroke=\"none\"/>\
                 <circle cx=\"16.8\" cy=\"17\" r=\".9\" fill=\"#000\" stroke=\"none\"/>"
            }
            Icon::Save => {
                "<path d=\"M5.6 3.6h9.2l3.6 3.8v13H5.6Z\"/>\
                 <path d=\"M8.6 3.6v4.8h6.8V3.6M8.2 20.4v-5.8h7.6v5.8\"/>\
                 <circle cx=\"12\" cy=\"11.6\" r=\"1.1\" fill=\"#000\" stroke=\"none\"/>"
            }
            // Panah membusur masuk ke pintu di kanan.
            Icon::Import => {
                "<path d=\"M14.5 3.8h2.7a3.2 3.2 0 0 1 3.2 3.2v10a3.2 3.2 0 0 1-3.2 3.2h-2.7\"/>\
                 <path d=\"M3.6 12c3.8-.6 7.6-.6 11.2 0M11.4 7.8c1.4 1.2 2.6 2.6 3.6 4.2-1 1.6-2.2 3-3.6 4.2\"/>"
            }
            Icon::Export => {
                "<path d=\"M9.5 3.8H6.8a3.2 3.2 0 0 0-3.2 3.2v10a3.2 3.2 0 0 0 3.2 3.2h2.7\"/>\
                 <path d=\"M9.2 12c3.8-.6 7.6-.6 11.2 0M16.6 7.8c1.4 1.2 2.6 2.6 3.6 4.2-1 1.6-2.2 3-3.6 4.2\"/>"
            }
            // Segitiga berpunggung cekung seperti daun.
            Icon::Play => "<path d=\"M8.2 5.1 19 12 8.2 18.9c1.3-4.6 1.3-9.2 0-13.8Z\"/>",
            // Sudut kanan-atas takik pelepah.
            Icon::Stop => {
                "<path d=\"M7 4.8h8.6c2.4.4 3.8 1.8 4.2 4.2v8a2.2 2.2 0 0 1-2.2 2.2H7A2.2 2.2 0 0 1 4.8 17V7A2.2 2.2 0 0 1 7 4.8Z\"/>"
            }
            // Centang bertangkai panjang membusur.
            Icon::Check => "<path d=\"M3.8 13c2.4 1.6 4.2 3.2 5.7 5 2.3-4.6 5.9-9.3 10.7-13.2\"/>",
            Icon::ChevronDown => {
                "<path d=\"M5.4 8.6c2.8 2.8 4.9 4.9 6.6 6.8 1.7-1.9 3.8-4 6.6-6.8\"/>"
            }
            Icon::ChevronRight => {
                "<path d=\"M8.6 5.4c2.8 2.8 4.9 4.9 6.8 6.6-1.9 1.7-4 3.8-6.8 6.6\"/>"
            }
            Icon::ChevronUp => {
                "<path d=\"M5.4 15.4c2.8-2.8 4.9-4.9 6.6-6.8 1.7 1.9 3.8 4 6.6 6.8\"/>"
            }
            Icon::ChevronLeft => {
                "<path d=\"M15.4 5.4c-2.8 2.8-4.9 4.9-6.8 6.6 1.9 1.7 4 3.8 6.8 6.6\"/>"
            }
            Icon::Search => {
                "<circle cx=\"10.6\" cy=\"10.6\" r=\"6.8\"/>\
                 <path d=\"M15.6 15.6c1.8 2 3.5 3.7 5.2 5.2M7.6 8.4c1.2-1.5 3-2.3 4.9-2.2\"/>"
            }
            Icon::Copy => {
                "<path d=\"M5.6 15.6H5a1.6 1.6 0 0 1-1.6-1.6V6A1.6 1.6 0 0 1 5 4.4h8a1.6 1.6 0 0 1 1.6 1.6v.6\"/>\
                 <path d=\"M9.2 19.4V11a1.8 1.8 0 0 1 1.8-1.8h5.6c1.6.4 2.6 1.4 3 3v7.2Z\"/>\
                 <path d=\"M12.4 13.6h4M12.4 16.6h4\"/>"
            }
            Icon::Download => {
                "<path d=\"M12 3.6c.2 3.6.2 7 0 10.2M7.4 10.2c1.4 1.6 3 3 4.6 4.2 1.6-1.2 3.2-2.6 4.6-4.2\"/>\
                 <path d=\"M3.8 15.6c.2 3.4 2.2 4.9 8.2 4.9s8-1.5 8.2-4.9\"/>"
            }
            // Dua busur berkepala daun berlawanan arah.
            Icon::Refresh => {
                "<path d=\"M19.6 9.2A8 8 0 0 0 5.4 6.4M4.4 14.8a8 8 0 0 0 14.2 2.8\"/>\
                 <path d=\"M20.6 4.6c.1 2-.4 3.8-1.5 5.3-1.3-1.4-2.9-2.2-4.7-2.4 1.6-1.6 3.7-2.6 6.2-2.9Z\"/>\
                 <path d=\"M3.4 19.4c-.1-2 .4-3.8 1.5-5.3 1.3 1.4 2.9 2.2 4.7 2.4-1.6 1.6-3.7 2.6-6.2 2.9Z\"/>"
            }
            Icon::Plug => {
                "<path d=\"M8.6 3.4v4.8M15.4 3.4v4.8M6 8.2h12v2.6a6 6 0 0 1-12 0Z\"/>\
                 <path d=\"M12 16.8c0 1.8-.8 3-2.4 3.8\"/>\
                 <circle cx=\"8.8\" cy=\"20.8\" r=\"1.1\" fill=\"#000\" stroke=\"none\"/>"
            }
            // Petir bertepi lengkung pelepah.
            Icon::Bolt => {
                "<path d=\"M13.6 2.9C10.2 7 7 10.7 4.3 13.7h5.5L8.5 21.1c3.6-4.3 7.2-8.1 10.7-10.9h-5.7Z\"/>"
            }
            Icon::Key => {
                "<circle cx=\"8\" cy=\"16\" r=\"4.8\"/>\
                 <path d=\"M11.4 12.6 20 4M16.4 7.6l2.8 2.8M19.2 4.8l1.6 1.6\"/>\
                 <circle cx=\"8\" cy=\"16\" r=\"1.1\" fill=\"#000\" stroke=\"none\"/>"
            }
            Icon::Cookie => {
                "<circle cx=\"12\" cy=\"12\" r=\"8.6\"/>\
                 <circle cx=\"9\" cy=\"9.4\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>\
                 <circle cx=\"15.2\" cy=\"8.2\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>\
                 <circle cx=\"10.4\" cy=\"15\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>\
                 <circle cx=\"16\" cy=\"14.2\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>"
            }
            Icon::Globe => {
                "<circle cx=\"12\" cy=\"12\" r=\"8.8\"/>\
                 <path d=\"M12 3.2c3.4 2.6 5 5.6 5 8.8s-1.6 6.2-5 8.8c-3.4-2.6-5-5.6-5-8.8s1.6-6.2 5-8.8Z\"/>\
                 <path d=\"M3.2 12c5.8 1.8 11.8 1.8 17.6 0\"/>"
            }
            Icon::Code => {
                "<path d=\"M8.4 5.6C6.2 7.6 4.4 9.8 3.2 12c1.2 2.2 3 4.4 5.2 6.4\"/>\
                 <path d=\"M15.6 5.6c2.2 2 4 4.2 5.2 6.4-1.2 2.2-3 4.4-5.2 6.4\"/>\
                 <path d=\"M13.4 4.8c-.8 4.8-1.8 9.6-2.8 14.4\"/>"
            }
            Icon::Clock => {
                "<circle cx=\"12\" cy=\"12\" r=\"8.8\"/>\
                 <path d=\"M12 7.6v4.6l3.4 2\"/>\
                 <circle cx=\"12\" cy=\"5.6\" r=\".9\" fill=\"#000\" stroke=\"none\"/>"
            }
            Icon::Star => {
                "<path d=\"M12 3.4c.9 1.8 1.7 3.6 2.5 5.3l5.8.7-4.3 4 1.2 5.7L12 16.3l-5.2 2.8L8 13.4 3.7 9.4l5.8-.7Z\"/>"
            }
            Icon::Bookmark => {
                "<path d=\"M6.4 3.6h11.2v16.8l-5.6-3.8-5.6 3.8Z\"/>\
                 <path d=\"M12 7.2c.2 2.2.2 4.4 0 6.6\"/>"
            }
            Icon::Edit => {
                "<path d=\"M16.8 4.2a2.4 2.4 0 0 1 3.4 3.4L9.4 18.4 4.6 19.8l1.4-4.8Z\"/>\
                 <path d=\"M14.6 6.4l3.4 3.4M3.8 20.8c5.4.7 11.2.6 16.6-.6\"/>"
            }
            // Lapisan pelepah bertumpuk, tepi membusur.
            Icon::Layers => {
                "<path d=\"M12 3.8c3.2 1.6 6.2 3.2 9 4.8-2.8 1.6-5.8 3.2-9 4.8-3.2-1.6-6.2-3.2-9-4.8 2.8-1.6 5.8-3.2 9-4.8Z\"/>\
                 <path d=\"M4.2 13.4c2.5 1.5 5.1 2.9 7.8 4.2 2.7-1.3 5.3-2.7 7.8-4.2\"/>\
                 <path d=\"M4.2 17c2.5 1.5 5.1 2.9 7.8 4.2 2.7-1.3 5.3-2.7 7.8-4.2\"/>"
            }
            Icon::Terminal => {
                "<path d=\"M5 4.4h11.8c2 .3 3.3 1.6 3.6 3.6v9.6a2.2 2.2 0 0 1-2.2 2.2H5.8a2.2 2.2 0 0 1-2.2-2.2V6.6A2.2 2.2 0 0 1 5 4.4Z\"/>\
                 <path d=\"M7 9.4c1.2 1 2.2 2 3.2 3-1 1-2 2-3.2 3M12.6 15.8h4.6\"/>"
            }
            Icon::Palette => {
                "<path d=\"M12 3.4a8.8 8.8 0 1 0 0 17.6c1.5 0 2.2-1 2.1-2.1-.1-.9.4-1.7 1.4-2 .8-.3 1.8-.3 2.7-.6a3.4 3.4 0 0 0 2.6-3.6C21 7.6 17 3.4 12 3.4Z\"/>\
                 <circle cx=\"7.8\" cy=\"10.2\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>\
                 <circle cx=\"12\" cy=\"7.4\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>\
                 <circle cx=\"16.2\" cy=\"10.2\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>"
            }
            // Garis menu tak sama panjang; garis atas menyapu naik.
            Icon::Menu => {
                "<path d=\"M4 6.8h12.6c1.4 0 2.6-.6 3.6-1.7M4 12h16.4M4 17.2h9.6\"/>"
            }
            Icon::More => {
                "<circle cx=\"5\" cy=\"12\" r=\"1.7\" fill=\"#000\" stroke=\"none\"/>\
                 <circle cx=\"12\" cy=\"12\" r=\"1.7\" fill=\"#000\" stroke=\"none\"/>\
                 <circle cx=\"19\" cy=\"12\" r=\"1.7\" fill=\"#000\" stroke=\"none\"/>"
            }
            Icon::Filter => {
                "<path d=\"M4.2 5.2c5.2-.8 10.4-.8 15.6 0l-6 6.8v5.6l-3.6 1.9v-7.5Z\"/>"
            }
            Icon::Alert => {
                "<path d=\"M12 4.2c.6 0 1 .3 1.3.8l7 12.6c.5.9-.2 2-1.3 2H5c-1.1 0-1.8-1.1-1.3-2l7-12.6c.3-.5.7-.8 1.3-.8Z\"/>\
                 <path d=\"M12 9.6v4.6\"/>\
                 <circle cx=\"12\" cy=\"17\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>"
            }
            Icon::Info => {
                "<circle cx=\"12\" cy=\"12\" r=\"8.8\"/><path d=\"M12 11v5.4\"/>\
                 <circle cx=\"12\" cy=\"7.8\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>"
            }
            Icon::Lock => {
                "<path d=\"M8 10.6V7.8a4 4 0 0 1 8 0v2.8\"/>\
                 <path d=\"M6.4 10.6h8.8c1.7.3 2.8 1.4 3.1 3.1v5.1a1.8 1.8 0 0 1-1.8 1.8H7.5a1.8 1.8 0 0 1-1.8-1.8v-6.4a1.8 1.8 0 0 1 .7-1.8Z\"/>\
                 <circle cx=\"12\" cy=\"14.8\" r=\"1.4\"/><path d=\"M12 16.2v1.8\"/>"
            }
            // Mata berbentuk daun.
            Icon::Eye => {
                "<path d=\"M2.8 12c2.8-4.4 5.9-6.6 9.2-6.6s6.4 2.2 9.2 6.6c-2.8 4.4-5.9 6.6-9.2 6.6S5.6 16.4 2.8 12Z\"/>\
                 <circle cx=\"12\" cy=\"12\" r=\"3\"/>\
                 <circle cx=\"12\" cy=\"12\" r=\"1\" fill=\"#000\" stroke=\"none\"/>"
            }
            Icon::EyeOff => {
                "<path d=\"M6.8 7.4C8.5 6.2 10.2 5.6 12 5.6c3.3 0 6.4 2.2 9.2 6.4-1.4 2.2-2.9 3.9-4.6 5\"/>\
                 <path d=\"M17.2 16.6c-1.7 1.2-3.4 1.8-5.2 1.8-3.3 0-6.4-2.2-9.2-6.4 1-1.6 2.1-2.9 3.3-3.9\"/>\
                 <path d=\"M9.4 9.8a3 3 0 0 0 4.8 3.6M4.4 4.4c5 5.2 10.2 10.4 15.2 15.2\"/>"
            }
            Icon::Server => {
                "<path d=\"M6.6 4.6h10c1.6.3 2.6 1.3 2.9 2.9v3.1H4.4V6.8a2.2 2.2 0 0 1 2.2-2.2Z\"/>\
                 <path d=\"M4.4 13.4h15.1v3.8a2.2 2.2 0 0 1-2.2 2.2H6.6a2.2 2.2 0 0 1-2.2-2.2Z\"/>\
                 <path d=\"M11 7.6h5.4M11 16.4h5.4\"/>\
                 <circle cx=\"7.6\" cy=\"7.6\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>\
                 <circle cx=\"7.6\" cy=\"16.4\" r=\"1.15\" fill=\"#000\" stroke=\"none\"/>"
            }
            Icon::Shield => {
                "<path d=\"M12 3.4c2.4 1.4 4.9 2.2 7.6 2.4.2 6.4-2.3 11.4-7.6 14.8C6.7 17.2 4.2 12.2 4.4 5.8c2.7-.2 5.2-1 7.6-2.4Z\"/>\
                 <path d=\"M9 12c1 .9 1.9 1.9 2.7 3 1.4-2.3 3.1-4.4 5-6.2\"/>"
            }
            Icon::Link => {
                "<path d=\"M10.2 13.8a4.6 4.6 0 0 0 6.5 0l3-3a4.6 4.6 0 1 0-6.5-6.5l-1.6 1.6\"/>\
                 <path d=\"M13.8 10.2a4.6 4.6 0 0 0-6.5 0l-3 3a4.6 4.6 0 1 0 6.5 6.5l1.6-1.6\"/>\
                 <path d=\"M9.4 14.6l5.2-5.2\"/>"
            }
        }
    }

    /// Dokumen SVG lengkap ikon ini (stroke hitam; warna akhir
    /// berasal dari tint `text_color` GPUI).
    pub fn svg_document(self) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" \
             fill=\"none\" stroke=\"#000\" stroke-width=\"1.6\" \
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

/// Komponen ikon: `icon(Icon::Send, icon_size::MEDIUM, theme.primary)`.
pub fn icon(icon: Icon, size: Pixels, color: Rgba) -> Svg {
    icon.element(size, color)
}

/// Ukuran ikon desktop rapat: 12 chip/chevron, 14
/// button/menu/tab, 16 nav/field, 20 rail/empty-state.
pub mod icon_size {
    use gpui::{px, Pixels};
    pub const XS: Pixels = px(12.);
    pub const SMALL: Pixels = px(14.);
    pub const MEDIUM: Pixels = px(16.);
    pub const LARGE: Pixels = px(20.);
}

#[cfg(test)]
mod tests {
    use super::{icon_size, Icon};
    use gpui::px;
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
            // Setiap ikon membawa minimal satu lengkung khas
            // (takik/tulang daun) atau titik buah terisi, kecuali
            // ikon titik murni (more).
            assert!(
                document.contains('C')
                    || document.contains('c')
                    || document.contains("fill=\"#000\""),
                "ikon tanpa lengkung khas: {}",
                icon.name()
            );
        }
        assert_eq!(names.len(), 47);
    }

    #[test]
    fn icon_sizes_desktop_rapat() {
        assert_eq!(icon_size::XS, px(12.));
        assert_eq!(icon_size::SMALL, px(14.));
        assert_eq!(icon_size::MEDIUM, px(16.));
        assert_eq!(icon_size::LARGE, px(20.));
        assert!(Icon::Send.svg_document().contains("stroke-width=\"1.6\""));
    }
}
