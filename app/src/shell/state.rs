//! State shell per layar + tipe bersama (tahap 2).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

/// Asal dokumen: workspace + collection + nama request.
/// Identitas idempoten buka request (D5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct DocumentOrigin {
    pub(crate) workspace: String,
    pub(crate) collection: String,
    pub(crate) request: String,
}

impl DocumentOrigin {
    pub(crate) fn encode(&self) -> String {
        format!(
            "{}\u{1f}{}\u{1f}{}",
            self.workspace, self.collection, self.request
        )
    }

    pub(crate) fn decode(text: &str) -> Option<Self> {
        let mut parts = text.split('\u{1f}');
        let workspace = parts.next()?.to_string();
        let collection = parts.next()?.to_string();
        let request = parts.next()?.to_string();
        if collection.is_empty() || request.is_empty() {
            return None;
        }
        Some(Self {
            workspace,
            collection,
            request,
        })
    }
}

pub(crate) struct Tab {
    /// Id dokumen stabil (dipersist di session).
    pub(crate) id: String,
    pub(crate) origin: Option<DocumentOrigin>,
    pub(crate) editor: Entity<EditorView>,
    pub(crate) response: Entity<ResponseView>,
    pub(crate) websocket: Entity<WebSocketView>,
    pub(crate) grpc: Entity<GrpcView>,
    pub(crate) kind: RequestKind,
    pub(crate) last_response: Option<ApiResponse>,
    pub(crate) ws_handle: Option<WsSessionHandle>,
    pub(crate) sse_stop: Option<Arc<AtomicBool>>,
    pub(crate) _subscriptions: Vec<Subscription>,
}

/// Pesan jembatan thread latar -> GPUI untuk sesi WebSocket.
pub(crate) enum WsBridge {
    Connected(WsSessionHandle),
    Log(WsLogEntry),
    Error(String),
    Ended,
}

/// Pesan jembatan thread latar -> GPUI untuk stream SSE.
pub(crate) enum SseBridge {
    Line(String),
    Done(Result<usize, String>),
}

/// Pesan jembatan thread runner -> GPUI (hasil live + selesai).
pub(crate) enum RunnerBridge {
    Line(String, TimelineEntry),
    Done(String),
}

/// Seksi Pengaturan. Hanya seksi yang benar-benar dirender;
/// seksi AI/Beta lama dihapus bersama halamannya, jadi deep
/// link/restore ke id itu tidak menemukan seksi dan jatuh ke
/// Umum.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PrefSection {
    General,
    Display,
    Keybindings,
    Proxy,
    Certs,
    Cache,
    About,
}

impl PrefSection {
    pub(crate) fn all() -> [PrefSection; 7] {
        [
            PrefSection::General,
            PrefSection::Display,
            PrefSection::Keybindings,
            PrefSection::Proxy,
            PrefSection::Certs,
            PrefSection::Cache,
            PrefSection::About,
        ]
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            PrefSection::General => "Umum",
            PrefSection::Display => "Tampilan",
            PrefSection::Keybindings => "Pintasan",
            PrefSection::Proxy => "Proxy",
            PrefSection::Certs => "Sertifikat",
            PrefSection::Cache => "Cache",
            PrefSection::About => "Tentang",
        }
    }

    pub(crate) fn icon(self) -> Icon {
        match self {
            PrefSection::General => Icon::Settings,
            PrefSection::Display => Icon::Palette,
            PrefSection::Keybindings => Icon::Key,
            PrefSection::Proxy => Icon::Globe,
            PrefSection::Certs => Icon::Shield,
            PrefSection::Cache => Icon::Layers,
            PrefSection::About => Icon::Info,
        }
    }

    pub(crate) fn id(self) -> &'static str {
        match self {
            PrefSection::General => "general",
            PrefSection::Display => "display",
            PrefSection::Keybindings => "keybindings",
            PrefSection::Proxy => "proxy",
            PrefSection::Certs => "certs",
            PrefSection::Cache => "cache",
            PrefSection::About => "about",
        }
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        PrefSection::all()
            .into_iter()
            .find(|section| section.id() == id)
    }

    pub(crate) fn from_label(label: &str) -> PrefSection {
        PrefSection::all()
            .into_iter()
            .find(|section| section.label().eq_ignore_ascii_case(label))
            .unwrap_or(PrefSection::General)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum SettingField {
    ProxyUrl,
    ProxyBypass,
    ProxyPac,
    DotEnv,
    CustomCa,
    ClientCerts,
    GlobalVars,
    PromptVars,
    Keybindings,
    WorkspaceName,
}

/// Pemetaan exhaustive style tersimpan (domain) <-> style
/// komponen (pkg/ui); slug keduanya sama.
pub(crate) fn style_id_of(style: ThemeStyle) -> StyleId {
    match style {
        ThemeStyle::Material3 => StyleId::Material3,
        ThemeStyle::Glass => StyleId::Glass,
        ThemeStyle::Brutalist => StyleId::Brutalist,
        ThemeStyle::Soft => StyleId::Soft,
        ThemeStyle::Terminal => StyleId::Terminal,
        ThemeStyle::MinimalLight => StyleId::MinimalLight,
    }
}

pub(crate) fn theme_style_of(id: StyleId) -> ThemeStyle {
    match id {
        StyleId::Material3 => ThemeStyle::Material3,
        StyleId::Glass => ThemeStyle::Glass,
        StyleId::Brutalist => ThemeStyle::Brutalist,
        StyleId::Soft => ThemeStyle::Soft,
        StyleId::Terminal => ThemeStyle::Terminal,
        StyleId::MinimalLight => ThemeStyle::MinimalLight,
    }
}

/// Potong label panjang dengan ellipsis untuk chip/tombol
/// selector agar tidak mendorong layout.
pub(crate) fn short_label(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let cut: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{cut}…")
}

/// Splitter yang sedang di-drag (sidebar / panel response).
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum SplitDrag {
    Sidebar,
    Response,
}

/// State navigasi (Voyager Navigator nanti di tahap 6):
/// mode rail aktif + preferensi drawer/viewport.
pub(crate) struct NavState {
    pub(crate) navigator: Navigator<SidebarSection>,
    pub(crate) sidebar_pref: Option<bool>,
    pub(crate) viewport: (f32, f32),
    pub(crate) focus_cycle: usize,
    pub(crate) split_drag: Option<(SplitDrag, f32, u16)>,
    /// Tab drawer aktif; disinkronkan `go()` dari mode.
    pub(crate) all_tab: PanelRoute,
}

/// Dokumen tab workbench (`TabNavigator` ala Voyager).
pub(crate) struct WorkbenchState {
    pub(crate) tabs: TabNavigator<Tab>,
    /// Penghitung id dokumen berikutnya.
    pub(crate) next_id: u64,
}

impl WorkbenchState {
    pub(crate) fn fresh_id(&mut self) -> String {
        self.next_id += 1;
        format!("doc-{}", self.next_id)
    }

    /// Indeks tab dengan asal sama (idempoten D5).
    pub(crate) fn find_origin(&self, origin: &DocumentOrigin) -> Option<usize> {
        self.tabs
            .items
            .iter()
            .position(|tab| tab.origin.as_ref() == Some(origin))
    }
}

impl NavState {
    pub(crate) fn current(&self) -> SidebarSection {
        *self.navigator.current()
    }

    /// Satu pintu pindah mode: navigator dan tab drawer
    /// (`all_tab`) selalu bergerak bersama, jadi aksi
    /// keyboard/palette/menu tidak bisa desync dari panel
    /// yang terlihat.
    pub(crate) fn go(&mut self, mode: SidebarSection) {
        self.navigator.push(mode);
        self.all_tab = mode.panel();
    }
}

/// Entity view panel drawer (dimiliki shell, dirender panel).
pub(crate) struct PanelViews {
    pub(crate) collections: Entity<CollectionsView>,
    pub(crate) runner: Entity<RunnerView>,
    pub(crate) environments: Entity<EnvironmentsView>,
    pub(crate) history: Entity<HistoryView>,
    pub(crate) cookies: Entity<CookiesView>,
}

/// Model workspace + konteks collection aktif.
pub(crate) struct WorkspaceState {
    pub(crate) registry: domain::WorkspaceRegistry,
    pub(crate) name_text: String,
    /// Dropdown pemilih workspace di drawer sedang terbuka.
    pub(crate) menu_open: bool,
    pub(crate) collection_auth: Auth,
    pub(crate) collection_context: Option<Collection>,
}

/// Buffer teks Pengaturan (nested navigator tahap 6).
pub(crate) struct SettingsUiState {
    /// Nested navigator Settings: root = daftar seksi,
    /// push = seksi, pop = kembali ke daftar.
    pub(crate) navigator: Navigator<PrefSection>,
    pub(crate) keybindings_text: String,
    pub(crate) global_vars_text: String,
    pub(crate) prompt_vars_text: String,
    pub(crate) proxy_url_text: String,
    pub(crate) proxy_bypass_text: String,
    pub(crate) proxy_pac_text: String,
    pub(crate) dotenv_text: String,
    pub(crate) custom_ca_text: String,
    pub(crate) client_certs_text: String,
    pub(crate) active_setting: Option<SettingField>,
    pub(crate) setting_cursor: ::ui::TextCursor,
}

/// Satu overlay pada tumpukan (tahap 4): urutan stack =
/// urutan z sekaligus urutan Esc (teratas dulu).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Overlay {
    Panel,
    EnvMenu,
    Overflow,
    Settings,
    Notifications,
    Changelog,
    About,
    Palette,
}

/// State overlay: satu `OverlayHost` (stack), bukan flag
/// boolean independen. Data palette/notifikasi di sini.
impl SettingsUiState {
    pub(crate) fn section(&self) -> PrefSection {
        *self.navigator.current()
    }

    /// Buka seksi (push bila belum di seksi itu).
    pub(crate) fn go_section(&mut self, section: PrefSection) {
        if self.navigator.depth() == 1 {
            self.navigator.push(section);
        } else {
            self.navigator.replace(section);
        }
    }
}

/// Tingkat keparahan notifikasi dalam aplikasi.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotificationSeverity {
    Info,
    Warning,
    Error,
}

/// Satu notifikasi: pesan + waktu + severity, bukan string
/// polos, agar panel notifikasi bisa menampilkannya.
#[derive(Clone)]
pub(crate) struct AppNotification {
    pub(crate) message: String,
    pub(crate) at: String,
    pub(crate) severity: NotificationSeverity,
}

pub(crate) struct OverlayUiState {
    pub(crate) host: OverlayHost<Overlay>,
    pub(crate) palette_query: String,
    pub(crate) palette_selected: usize,
    pub(crate) palette_scroll: ScrollHandle,
    pub(crate) notifications: Vec<AppNotification>,
    /// Bounds trigger popover (dicatat canvas tiap frame) agar
    /// popover menempel ke trigger dan klik trigger tidak
    /// dianggap klik-di-luar.
    pub(crate) env_anchor: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    pub(crate) overflow_anchor: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
}

impl OverlayUiState {
    pub(crate) fn is_open(&self, overlay: Overlay) -> bool {
        self.host.contains(&overlay)
    }

    pub(crate) fn open(&mut self, overlay: Overlay) {
        self.host.push(overlay);
    }

    pub(crate) fn close(&mut self, overlay: Overlay) {
        self.host.remove(&overlay);
    }

    pub(crate) fn toggle(&mut self, overlay: Overlay) {
        self.host.toggle(overlay);
    }
}

/// Diagnostik internal shell (log, timing, monitor, cek
/// pembaruan); bukan lagi halaman yang ditampilkan.
pub(crate) struct DevtoolsState {
    pub(crate) app_logs: Vec<String>,
    pub(crate) send_timings: Vec<String>,
    pub(crate) frame_ms: Vec<f32>,
    pub(crate) last_frame: std::time::Instant,
    pub(crate) monitor_text: String,
    pub(crate) last_cpu: (f64, std::time::Instant),
    pub(crate) started_at: std::time::Instant,
    pub(crate) update_rx: Option<Receiver<Result<nyawit_core::UpdateInfo, String>>>,
}

/// Layanan latar: runner, watcher, import.
pub(crate) struct ServiceState {
    pub(crate) runner_stop: Arc<AtomicBool>,
    pub(crate) runner_running: bool,
    pub(crate) watcher: Option<nyawit_core::DataWatcher>,
    pub(crate) last_autosave: std::time::Instant,
    pub(crate) import_loading: bool,
    pub(crate) import_error: Option<String>,
    pub(crate) last_import_path: String,
}

/// Shell = composition root + state per layar (sub-struct),
/// bukan lagi god object 77 field rata.
pub(crate) struct Shell {
    pub(crate) theme: Theme,
    pub(crate) container: AppContainer,
    pub(crate) nav: NavState,
    pub(crate) workbench: WorkbenchState,
    pub(crate) panels: PanelViews,
    pub(crate) workspace: WorkspaceState,
    pub(crate) settings_ui: SettingsUiState,
    pub(crate) overlays: OverlayUiState,
    pub(crate) devtools: DevtoolsState,
    pub(crate) services: ServiceState,
    pub(crate) session: SessionState,
    pub(crate) settings: Settings,
    pub(crate) focus: FocusHandle,
    pub(crate) status_left: SharedString,
    pub(crate) status_right: SharedString,
    pub(crate) _subscriptions: Vec<Subscription>,
}
