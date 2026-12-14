//! Registry route sebagai data (docs/UI-MAP.md §5, AUDIT tahap 1).
//!
//! Satu tabel mode -> (surface, panel) menggantikan if/else
//! tersebar: `sidebar_section` kini hanya mode rail, sedangkan
//! area utama ditentukan `Surface` dan isi drawer `PanelRoute`.
//! Tambah halaman = satu baris `MODE_TABLE` + satu render fn.

use ::ui::icons::Icon;

/// Halaman area utama (route). Workbench bukan halaman: ia
/// dokumen tab yang tetap hidup saat halaman lain aktif.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Route {
    Home,
    Mock,
    Git,
    Specs,
    Ai,
    Devtools,
}

/// Permukaan area utama yang aktif: tepat satu pada satu waktu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Surface {
    Workbench,
    Page(Route),
}

/// Isi drawer (panel, bukan halaman — keputusan D1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PanelRoute {
    All,
    Collections,
    Runner,
    Environments,
    Cookies,
    History,
    /// Panel konteks halaman penuh (penjelasan singkat).
    Context,
}

/// Gate beta yang menjaga sebuah route (D3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum BetaGate {
    AiAssistant,
    MockServer,
}

/// Mode rail: pilihan pengguna di navigation rail. Ini satu-
/// satunya state navigasi yang disimpan; surface+panel
/// diturunkan dari `MODE_TABLE`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SidebarSection {
    All,
    Home,
    Collections,
    Runner,
    Mock,
    Git,
    Specs,
    Ai,
    Environments,
    Cookies,
    History,
    Devtools,
}

/// Satu baris registry: identitas mode untuk rail, shortcut,
/// gate, dan pemetaan mode -> (surface, panel).
pub(crate) struct ModeInfo {
    pub mode: SidebarSection,
    /// Id stabil untuk deep link / restore (`nyawit://...`).
    pub id: &'static str,
    pub label: &'static str,
    pub icon: Icon,
    pub surface: Surface,
    pub panel: PanelRoute,
    pub gate: Option<BetaGate>,
    /// Digit shortcut Ctrl+Shift+<digit> (D7), bila ada.
    pub shortcut: Option<char>,
}

/// Tabel mode -> (surface, panel). Urutan = urutan rail.
pub(crate) const MODE_TABLE: &[ModeInfo] = &[
    ModeInfo {
        mode: SidebarSection::All,
        id: "all",
        label: "Semua",
        icon: Icon::Layers,
        surface: Surface::Workbench,
        panel: PanelRoute::All,
        gate: None,
        shortcut: Some('1'),
    },
    ModeInfo {
        mode: SidebarSection::Home,
        id: "home",
        label: "Home",
        icon: Icon::Star,
        surface: Surface::Page(Route::Home),
        panel: PanelRoute::Context,
        gate: None,
        shortcut: Some('2'),
    },
    ModeInfo {
        mode: SidebarSection::Collections,
        id: "collections",
        label: "Koleksi",
        icon: Icon::Folder,
        surface: Surface::Workbench,
        panel: PanelRoute::Collections,
        gate: None,
        shortcut: Some('3'),
    },
    ModeInfo {
        mode: SidebarSection::Runner,
        id: "runner",
        label: "Runner",
        icon: Icon::Play,
        surface: Surface::Workbench,
        panel: PanelRoute::Runner,
        gate: None,
        shortcut: Some('4'),
    },
    ModeInfo {
        mode: SidebarSection::Mock,
        id: "mock",
        label: "Mock",
        icon: Icon::Plug,
        surface: Surface::Page(Route::Mock),
        panel: PanelRoute::Context,
        gate: Some(BetaGate::MockServer),
        shortcut: Some('5'),
    },
    ModeInfo {
        mode: SidebarSection::Git,
        id: "git",
        label: "Git",
        icon: Icon::Code,
        surface: Surface::Page(Route::Git),
        panel: PanelRoute::Context,
        gate: None,
        shortcut: Some('6'),
    },
    ModeInfo {
        mode: SidebarSection::Specs,
        id: "specs",
        label: "Specs",
        icon: Icon::Globe,
        surface: Surface::Page(Route::Specs),
        panel: PanelRoute::Context,
        gate: None,
        shortcut: Some('7'),
    },
    ModeInfo {
        mode: SidebarSection::Ai,
        id: "ai",
        label: "AI",
        icon: Icon::Bolt,
        surface: Surface::Page(Route::Ai),
        panel: PanelRoute::Context,
        gate: Some(BetaGate::AiAssistant),
        shortcut: Some('8'),
    },
    ModeInfo {
        mode: SidebarSection::Environments,
        id: "environments",
        label: "Env",
        icon: Icon::Globe,
        surface: Surface::Workbench,
        panel: PanelRoute::Environments,
        gate: None,
        shortcut: Some('9'),
    },
    ModeInfo {
        mode: SidebarSection::Cookies,
        id: "cookies",
        label: "Cookie",
        icon: Icon::Cookie,
        surface: Surface::Workbench,
        panel: PanelRoute::Cookies,
        gate: None,
        shortcut: None,
    },
    ModeInfo {
        mode: SidebarSection::History,
        id: "history",
        label: "Riwayat",
        icon: Icon::History,
        surface: Surface::Workbench,
        panel: PanelRoute::History,
        gate: None,
        shortcut: None,
    },
    ModeInfo {
        mode: SidebarSection::Devtools,
        id: "devtools",
        label: "Devtools",
        icon: Icon::Terminal,
        surface: Surface::Page(Route::Devtools),
        panel: PanelRoute::Context,
        gate: None,
        shortcut: None,
    },
];

impl SidebarSection {
    pub(crate) fn info(self) -> &'static ModeInfo {
        MODE_TABLE
            .iter()
            .find(|info| info.mode == self)
            .expect("semua mode ada di MODE_TABLE")
    }

    pub(crate) fn surface(self) -> Surface {
        self.info().surface
    }

    pub(crate) fn panel(self) -> PanelRoute {
        self.info().panel
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        MODE_TABLE
            .iter()
            .find(|info| info.id.eq_ignore_ascii_case(id))
            .map(|info| info.mode)
    }

    /// Mode untuk digit Ctrl+Shift+1..9 (D7).
    pub(crate) fn from_shortcut(digit: char) -> Option<Self> {
        MODE_TABLE
            .iter()
            .find(|info| info.shortcut == Some(digit))
            .map(|info| info.mode)
    }
}

impl Route {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Route::Home => "Home",
            Route::Mock => "Mock Server",
            Route::Git => "Git Studio",
            Route::Specs => "API Specs",
            Route::Ai => "Asisten AI",
            Route::Devtools => "Devtools",
        }
    }

    pub(crate) fn gate(self) -> Option<BetaGate> {
        match self {
            Route::Mock => Some(BetaGate::MockServer),
            Route::Ai => Some(BetaGate::AiAssistant),
            _ => None,
        }
    }
}

impl BetaGate {
    pub(crate) fn setting_label(self) -> &'static str {
        match self {
            BetaGate::AiAssistant => "Preferences > Beta > Asisten AI",
            BetaGate::MockServer => "Preferences > Beta > Mock server",
        }
    }
}

impl PanelRoute {
    pub(crate) fn id(self) -> &'static str {
        match self {
            PanelRoute::All => "all",
            PanelRoute::Collections => "collections",
            PanelRoute::Runner => "runner",
            PanelRoute::Environments => "environments",
            PanelRoute::Cookies => "cookies",
            PanelRoute::History => "history",
            PanelRoute::Context => "context",
        }
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        [
            PanelRoute::All,
            PanelRoute::Collections,
            PanelRoute::Runner,
            PanelRoute::Environments,
            PanelRoute::Cookies,
            PanelRoute::History,
            PanelRoute::Context,
        ]
        .into_iter()
        .find(|panel| panel.id() == id)
    }
}
