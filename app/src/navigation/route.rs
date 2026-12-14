//! Registry mode drawer sebagai data.
//!
//! Area utama selalu workbench request (ala Bruno); navigasi
//! hanya memilih isi drawer. Mode yang tidak punya permukaan
//! hidup (Home/Mock/Git/Specs/AI/Devtools) sudah dihapus dari
//! registry, jadi shortcut/deep-link/restore lama ke mode itu
//! tidak menemukan baris dan jatuh ke Koleksi.
//!
//! Satu tabel mode -> panel menggantikan if/else tersebar.
//! Tambah panel = satu baris `MODE_TABLE` + satu render arm.

/// Isi drawer (panel, bukan halaman).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PanelRoute {
    Collections,
    Environments,
    Cookies,
    History,
    Runner,
}

/// Mode navigasi aktif. Ini satu-satunya state navigasi yang
/// disimpan; isi drawer (`PanelRoute`) diturunkan dari
/// `MODE_TABLE` dan disinkronkan di `NavState::go`, jadi aksi
/// keyboard/palette/menu tidak bisa desync dari tab drawer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SidebarSection {
    Collections,
    Environments,
    Cookies,
    History,
    Runner,
}

/// Satu baris registry: identitas mode untuk tab drawer,
/// shortcut, dan pemetaan mode -> panel.
pub(crate) struct ModeInfo {
    pub mode: SidebarSection,
    /// Id stabil untuk deep link / restore (`nyawit://...`).
    pub id: &'static str,
    pub label: &'static str,
    pub panel: PanelRoute,
    /// Digit shortcut Ctrl+Shift+<digit>, bila ada.
    pub shortcut: Option<char>,
}

/// Tabel mode -> panel. Urutan = urutan tab drawer.
pub(crate) const MODE_TABLE: &[ModeInfo] = &[
    ModeInfo {
        mode: SidebarSection::Collections,
        id: "collections",
        label: "Koleksi",
        panel: PanelRoute::Collections,
        shortcut: Some('1'),
    },
    ModeInfo {
        mode: SidebarSection::Environments,
        id: "environments",
        label: "Env",
        panel: PanelRoute::Environments,
        shortcut: Some('2'),
    },
    ModeInfo {
        mode: SidebarSection::Cookies,
        id: "cookies",
        label: "Cookie",
        panel: PanelRoute::Cookies,
        shortcut: Some('3'),
    },
    ModeInfo {
        mode: SidebarSection::History,
        id: "history",
        label: "Riwayat",
        panel: PanelRoute::History,
        shortcut: Some('4'),
    },
    ModeInfo {
        mode: SidebarSection::Runner,
        id: "runner",
        label: "Runner",
        panel: PanelRoute::Runner,
        shortcut: Some('5'),
    },
];

impl SidebarSection {
    pub(crate) fn info(self) -> &'static ModeInfo {
        MODE_TABLE
            .iter()
            .find(|info| info.mode == self)
            .expect("semua mode ada di MODE_TABLE")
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

    /// Mode untuk digit Ctrl+Shift+1..5.
    pub(crate) fn from_shortcut(digit: char) -> Option<Self> {
        MODE_TABLE
            .iter()
            .find(|info| info.shortcut == Some(digit))
            .map(|info| info.mode)
    }
}

impl PanelRoute {
    pub(crate) fn id(self) -> &'static str {
        self.section().info().id
    }

    pub(crate) fn section(self) -> SidebarSection {
        MODE_TABLE
            .iter()
            .find(|info| info.panel == self)
            .expect("semua panel ada di MODE_TABLE")
            .mode
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        SidebarSection::from_id(id).map(SidebarSection::panel)
    }
}
