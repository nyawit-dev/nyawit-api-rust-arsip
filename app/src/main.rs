//! app: shell desktop GPUI Nyawit API — composition root saja.
//!
//! Merakit fitur (collections, environments, history, editor,
//! response, websocket, grpc), mengelola tab request per jenis
//! (HTTP/GraphQL/WebSocket/gRPC), settings, dan menjalankan
//! mesin `nyawit-core` (termasuk sesi WebSocket, stream SSE,
//! introspection GraphQL, panggilan gRPC). Layout: Sidebar ->
//! Tabs -> Editor -> panel sesuai jenis + status bar.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::icons::{icon, icon_size, Icon};
use ::ui::style::{bordered_right, StyleId};
use ::ui::theme::typography;
use ::ui::Theme;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Duration;

use domain::actions::{
    action_for_chord, chord_from_parts, effective_keybindings, keybinding_conflicts,
    keybindings_to_text, parse_keybindings_text, search_palette, AppAction, PaletteAction,
    PaletteItem,
};
use domain::contract::{GrpcTransport, WebSocketTransport};
use domain::mock::MockServerConfig;
use domain::models::{
    ApiRequest, ApiResponse, Auth, ClientCert, Collection, Environment, RequestBody, RequestKind,
    ResponseExample, Settings, ThemeStyle,
};
use domain::response_tools::TimelineEntry;
use domain::scripting::{PromptFn, Variable};
use domain::usecases;
use domain::websocket::{WsConfig, WsLogEntry, WsState};
use domain::SessionState;
use feature_collections::{CollectionsEvent, CollectionsView};
use feature_cookies::{CookiesEvent, CookiesView};
use feature_editor::{EditorEvent, EditorView};
use feature_environments::{EnvironmentsEvent, EnvironmentsView};
use feature_git::{GitCommand, GitEvent, GitView};
use feature_grpc::{GrpcCallConfig, GrpcEvent, GrpcView};
use feature_history::{HistoryEvent, HistoryView};
use feature_mock::{MockEvent, MockView};
use feature_response::{ResponseEvent, ResponseView};
use feature_runner::{RunnerEvent, RunnerView};
use feature_websocket::{WebSocketEvent, WebSocketView};
use gpui::{
    anchored, deferred, div, point, prelude::*, px, size, Anchor, Animation, AnimationExt, App,
    Bounds, Context, Deferred, Entity, FocusHandle, KeyDownEvent, MouseButton, SharedString,
    Subscription, Window, WindowBounds, WindowOptions,
};
use nyawit_core::WsSessionHandle;

use crate::di::AppContainer;

mod di;
mod route;
mod ui;

use route::{BetaGate, PanelRoute, Route, SidebarSection, Surface, MODE_TABLE};

struct Tab {
    editor: Entity<EditorView>,
    response: Entity<ResponseView>,
    websocket: Entity<WebSocketView>,
    grpc: Entity<GrpcView>,
    kind: RequestKind,
    last_response: Option<ApiResponse>,
    ws_handle: Option<WsSessionHandle>,
    sse_stop: Option<Arc<AtomicBool>>,
    _subscriptions: Vec<Subscription>,
}

/// Pesan jembatan thread latar -> GPUI untuk sesi WebSocket.
enum WsBridge {
    Connected(WsSessionHandle),
    Log(WsLogEntry),
    Error(String),
    Ended,
}

/// Pesan jembatan thread latar -> GPUI untuk stream SSE.
enum SseBridge {
    Line(String),
    Done(Result<usize, String>),
}

/// Pesan jembatan thread runner -> GPUI (hasil live + selesai).
enum RunnerBridge {
    Line(String, TimelineEntry),
    Done(String),
}

/// Seksi Preferences (batch 6).
#[derive(Clone, Copy, PartialEq)]
enum PrefSection {
    General,
    Display,
    Keybindings,
    Proxy,
    Certs,
    Ai,
    Beta,
    Cache,
    About,
}

impl PrefSection {
    fn all() -> [PrefSection; 9] {
        [
            PrefSection::General,
            PrefSection::Display,
            PrefSection::Keybindings,
            PrefSection::Proxy,
            PrefSection::Certs,
            PrefSection::Ai,
            PrefSection::Beta,
            PrefSection::Cache,
            PrefSection::About,
        ]
    }

    fn label(self) -> &'static str {
        match self {
            PrefSection::General => "General",
            PrefSection::Display => "Display",
            PrefSection::Keybindings => "Keybindings",
            PrefSection::Proxy => "Proxy",
            PrefSection::Certs => "Certs",
            PrefSection::Ai => "AI",
            PrefSection::Beta => "Beta",
            PrefSection::Cache => "Cache",
            PrefSection::About => "About/Golden",
        }
    }

    fn from_label(label: &str) -> PrefSection {
        PrefSection::all()
            .into_iter()
            .find(|section| section.label().eq_ignore_ascii_case(label))
            .unwrap_or(PrefSection::General)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum SettingField {
    ProxyUrl,
    ProxyBypass,
    ProxyPac,
    DotEnv,
    CustomCa,
    ClientCerts,
    GlobalVars,
    PromptVars,
    Keybindings,
    AiEndpoint,
    AiModel,
    AiApiKey,
    AiChat,
    WorkspaceName,
    WorkspaceDocs,
    WorkspaceVars,
    SpecSource,
    TerminalInput,
}

/// Pemetaan exhaustive style tersimpan (domain) <-> style
/// komponen (pkg/ui); slug keduanya sama.
fn style_id_of(style: ThemeStyle) -> StyleId {
    match style {
        ThemeStyle::Material3 => StyleId::Material3,
        ThemeStyle::Glass => StyleId::Glass,
        ThemeStyle::Brutalist => StyleId::Brutalist,
        ThemeStyle::Soft => StyleId::Soft,
        ThemeStyle::Terminal => StyleId::Terminal,
        ThemeStyle::MinimalLight => StyleId::MinimalLight,
    }
}

fn theme_style_of(id: StyleId) -> ThemeStyle {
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
fn short_label(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let cut: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{cut}…")
}

/// Splitter yang sedang di-drag (sidebar / panel response).
#[derive(Clone, Copy, PartialEq)]
enum SplitDrag {
    Sidebar,
    Response,
}

#[allow(clippy::struct_excessive_bools)] // state panel shell
struct Shell {
    theme: Theme,
    container: AppContainer,
    collections: Entity<CollectionsView>,
    runner: Entity<RunnerView>,
    mock: Entity<MockView>,
    git: Entity<GitView>,
    registry: domain::WorkspaceRegistry,
    ai_api_key_text: String,
    ai_chat: Vec<domain::AiMessage>,
    ai_input: String,
    ai_status: String,
    spec_source_text: String,
    spec_lines: Vec<String>,
    workspace_name_text: String,
    workspace_docs_text: String,
    workspace_vars_text: String,
    app_logs: Vec<String>,
    send_timings: Vec<String>,
    frame_ms: Vec<f32>,
    last_frame: std::time::Instant,
    about_open: bool,
    mock_servers: BTreeMap<String, nyawit_core::MockServerHandle>,
    palette_open: bool,
    palette_query: String,
    palette_selected: usize,
    pref_section: PrefSection,
    keybindings_text: String,
    ai_endpoint_text: String,
    ai_model_text: String,
    notifications: Vec<String>,
    notifications_open: bool,
    changelog_open: bool,
    terminal_open: bool,
    terminal_input: String,
    terminal_output: Vec<String>,
    terminal_rx: Option<Receiver<nyawit_core::TerminalResult>>,
    update_rx: Option<Receiver<Result<nyawit_core::UpdateInfo, String>>>,
    monitor_text: String,
    last_cpu: (f64, std::time::Instant),
    last_autosave: std::time::Instant,
    session: SessionState,
    watcher: Option<nyawit_core::DataWatcher>,
    runner_stop: Arc<AtomicBool>,
    started_at: std::time::Instant,
    environments: Entity<EnvironmentsView>,
    history: Entity<HistoryView>,
    cookies: Entity<CookiesView>,
    collection_auth: Auth,
    collection_context: Option<Collection>,
    global_vars_text: String,
    prompt_vars_text: String,
    proxy_url_text: String,
    proxy_bypass_text: String,
    proxy_pac_text: String,
    dotenv_text: String,
    split_drag: Option<(SplitDrag, f32, u16)>,
    import_loading: bool,
    import_error: Option<String>,
    last_import_path: String,
    runner_running: bool,
    focus_cycle: usize,
    custom_ca_text: String,
    client_certs_text: String,
    active_setting: Option<SettingField>,
    focus: FocusHandle,
    tabs: Vec<Tab>,
    active_tab: usize,
    settings: Settings,
    settings_open: bool,
    sidebar_section: SidebarSection,
    /// Pilihan ciut/expand drawer sidebar oleh pengguna;
    /// `None` = otomatis mengikuti lebar jendela.
    sidebar_pref: Option<bool>,
    /// Menu overlay pemilih environment / style tema (tab bar).
    env_menu_open: bool,
    style_menu_open: bool,
    /// Ukuran viewport terakhir (breakpoint responsif shell).
    viewport: (f32, f32),
    status_left: SharedString,
    status_right: SharedString,
    _subscriptions: Vec<Subscription>,
}

impl Shell {
    #[allow(clippy::too_many_lines)]
    fn new(cx: &mut Context<Self>) -> Self {
        // Composition root: satu AppContainer me-wiring semua
        // contract -> implementasi -> use case (lihat di.rs).
        let container = AppContainer::new();
        let stored_collections = container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let stored_envs = container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let stored_history = container
            .manage_history
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let settings = container
            .manage_settings
            .as_ref()
            .and_then(|uc| uc.execute_load().ok())
            .unwrap_or_default();
        // Style tema dari settings.yaml (default Material 3);
        // tema ini disalurkan ke semua fitur sebagai state shell.
        let theme = Theme::for_style(style_id_of(settings.theme_style))
            .with_scale(settings.font_size, settings.zoom_percent);

        let session = container
            .storage
            .as_ref()
            .and_then(|storage| storage.load_session().ok())
            .unwrap_or_default();
        let watcher = container.storage.as_ref().and_then(|storage| {
            nyawit_core::DataWatcher::new(&storage.collections_dir(), &storage.dotenv_path()).ok()
        });
        let collections = cx.new(|cx| CollectionsView::new(theme, stored_collections.clone(), cx));
        let runner = cx.new(|cx| {
            RunnerView::new(
                theme,
                stored_collections.clone(),
                session.runner_configs.clone(),
                cx,
            )
        });
        let stored_mocks = container
            .storage
            .as_ref()
            .and_then(|storage| storage.load_mocks().ok())
            .unwrap_or_default();
        let mock = cx.new(|cx| MockView::new(theme, stored_mocks, stored_collections.clone(), cx));
        let registry = container
            .storage
            .as_ref()
            .and_then(|storage| storage.load_registry().ok())
            .unwrap_or_default();
        let git_dir = container.storage.as_ref().map_or_else(
            || ".".to_string(),
            |storage| storage.root().display().to_string(),
        );
        let git = cx.new(|cx| GitView::new(theme, git_dir, cx));
        let environments = cx.new(|cx| {
            EnvironmentsView::new(theme, stored_envs, settings.active_environment.clone(), cx)
        });
        let history = cx.new(|cx| HistoryView::new(theme, stored_history, cx));
        let stored_cookies = container
            .manage_cookies
            .as_ref()
            .and_then(|uc| uc.load().ok())
            .unwrap_or_default();
        let cookies = cx.new(|cx| CookiesView::new(theme, stored_cookies, cx));

        let sub_collections = cx.subscribe(&collections, |this, _, event, cx| match event {
            CollectionsEvent::Selected(request, collection) => {
                this.collection_auth = collection.auth.clone();
                this.session.push_recent(&collection.name);
                this.collection_context = Some((**collection).clone());
                this.load_into_active_tab(request, cx);
                this.persist_session(cx);
            }
            CollectionsEvent::ImportCollection(path) => this.import_collection(path, cx),
            CollectionsEvent::PickImportFile => Shell::pick_import_file(cx),
            CollectionsEvent::ExportCollection(name) => this.export_collection(name, cx),
            CollectionsEvent::Changed {
                collection,
                previous_name,
            } => {
                if let Some(storage) = &this.container.storage {
                    if let Some(previous) = previous_name {
                        if previous != &collection.name {
                            let _ = storage.delete_collection(previous);
                        }
                    }
                    let _ = storage.save_collection(collection);
                }
                this.collection_auth = collection.auth.clone();
                this.collection_context = Some((**collection).clone());
                this.session.push_recent(&collection.name);
                this.refresh_collections(cx);
                this.persist_session(cx);
                this.status_left = format!("collection {} tersimpan", collection.name).into();
                cx.notify();
            }
            CollectionsEvent::DeletedCollection(name) => {
                if let Some(storage) = &this.container.storage {
                    let _ = storage.delete_collection(name);
                }
                this.refresh_collections(cx);
                this.status_left = format!("collection {name} dihapus").into();
                cx.notify();
            }
            CollectionsEvent::OpenCollectionApp(title, html) => {
                this.open_collection_app(title, html, cx);
            }
            CollectionsEvent::OpenApiCheck(name) => this.openapi_check(name, false, cx),
            CollectionsEvent::OpenApiSync(name) => this.openapi_check(name, true, cx),
        });
        let sub_git = cx.subscribe(&git, |this, _, event, cx| match event {
            GitEvent::Run { dir, command } => this.run_git(dir, command.clone(), cx),
        });
        let sub_runner = cx.subscribe(&runner, |this, _, event, cx| match event {
            RunnerEvent::Start(config) => this.start_runner(config, cx),
            RunnerEvent::Stop => {
                this.runner_stop.store(true, Ordering::Relaxed);
                this.status_left = "runner dihentikan".into();
                cx.notify();
            }
            RunnerEvent::SaveConfig(config) => {
                this.session.upsert_runner_config((**config).clone());
                let configs = this.session.runner_configs.clone();
                let view = this.runner.clone();
                view.update(cx, |view, cx| view.set_saved_configs(configs, cx));
                this.persist_session(cx);
                this.status_left = format!("konfigurasi runner {} tersimpan", config.name).into();
                cx.notify();
            }
        });
        let sub_mock = cx.subscribe(&mock, |this, _, event, cx| match event {
            MockEvent::Changed(mocks) => {
                if let Some(storage) = &this.container.storage {
                    let _ = storage.save_mocks(mocks);
                }
            }
            MockEvent::Start(config) => this.start_mock(config, cx),
            MockEvent::Stop(name) => this.stop_mock(name, cx),
            MockEvent::CreateFromCollection(name) => {
                this.create_mock_from_collection(name, cx);
            }
            MockEvent::CreateFromOpenApi(path) => this.create_mock_from_openapi(path, cx),
        });
        let sub_cookies = cx.subscribe(&cookies, |this, _, event, cx| match event {
            CookiesEvent::Changed(jar) => {
                if let Some(uc) = &this.container.manage_cookies {
                    let _ = uc.save(jar);
                }
                this.status_left = format!("{} cookie tersimpan", jar.cookies.len()).into();
                cx.notify();
            }
        });
        let sub_envs = cx.subscribe(&environments, |this, _, event, cx| match event {
            EnvironmentsEvent::Activate(name) => {
                this.settings.active_environment.clone_from(name);
                this.persist_settings();
                this.status_left = match name {
                    Some(name) => format!("environment aktif: {name}").into(),
                    None => "tanpa environment".into(),
                };
                cx.notify();
            }
            EnvironmentsEvent::Save(env) => {
                if let Some(uc) = &this.container.manage_environments {
                    let _ = uc.execute_save(env);
                }
                this.refresh_environments(cx);
                this.status_left = format!("environment {} tersimpan", env.name).into();
                cx.notify();
            }
            EnvironmentsEvent::Delete(name) => {
                if let Some(uc) = &this.container.manage_environments {
                    let _ = uc.execute_delete(name);
                }
                if this.settings.active_environment.as_deref() == Some(name.as_str()) {
                    this.settings.active_environment = None;
                    this.persist_settings();
                }
                this.refresh_environments(cx);
                cx.notify();
            }
        });
        let sub_history = cx.subscribe(&history, |this, _, event, cx| match event {
            HistoryEvent::Selected(request) => {
                this.load_into_active_tab(request, cx);
            }
            HistoryEvent::Clear => {
                if let Some(uc) = &this.container.manage_history {
                    let _ = uc.execute_clear();
                }
                this.refresh_history(cx);
                this.status_left = "riwayat dibersihkan".into();
                cx.notify();
            }
        });

        let client_certs_text = settings
            .client_certs
            .iter()
            .map(|entry| {
                if entry.passphrase.is_empty() {
                    format!("{}={}", entry.host, entry.cert_path)
                } else {
                    format!("{}={}|{}", entry.host, entry.cert_path, entry.passphrase)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let variables_to_text = |vars: &[Variable]| {
            vars.iter()
                .map(|var| {
                    format!(
                        "{}{}={}",
                        if var.secret { "!" } else { "" },
                        var.name,
                        var.value
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let dotenv_text = container
            .storage
            .as_ref()
            .and_then(|storage| std::fs::read_to_string(storage.dotenv_path()).ok())
            .unwrap_or_default();
        let global_vars_text = variables_to_text(&settings.global_variables);
        let prompt_vars_text = variables_to_text(&settings.prompt_variables);
        let mut shell = Self {
            theme,
            container,
            collections,
            runner,
            mock,
            git,
            registry,
            ai_api_key_text: settings.ai_api_key.clone(),
            ai_chat: Vec::new(),
            ai_input: String::new(),
            ai_status: String::new(),
            spec_source_text: String::new(),
            spec_lines: Vec::new(),
            workspace_name_text: String::new(),
            workspace_docs_text: String::new(),
            workspace_vars_text: String::new(),
            app_logs: vec![format!(
                "{} aplikasi dibuka (workspace {})",
                nyawit_core::now_timestamp(),
                "aktif"
            )],
            send_timings: Vec::new(),
            frame_ms: Vec::new(),
            last_frame: std::time::Instant::now(),
            about_open: false,
            mock_servers: BTreeMap::new(),
            palette_open: false,
            palette_query: String::new(),
            palette_selected: 0,
            pref_section: PrefSection::General,
            keybindings_text: keybindings_to_text(&effective_keybindings(&settings.keybindings)),
            ai_endpoint_text: settings.ai_endpoint.clone(),
            ai_model_text: settings.ai_model.clone(),
            notifications: Vec::new(),
            notifications_open: false,
            changelog_open: false,
            terminal_open: false,
            terminal_input: String::new(),
            terminal_output: Vec::new(),
            terminal_rx: None,
            update_rx: None,
            monitor_text: String::new(),
            last_cpu: (0.0, std::time::Instant::now()),
            last_autosave: std::time::Instant::now(),
            session,
            watcher,
            runner_stop: Arc::new(AtomicBool::new(false)),
            started_at: std::time::Instant::now(),
            environments,
            history,
            cookies,
            collection_auth: Auth::None,
            collection_context: None,
            global_vars_text,
            prompt_vars_text,
            proxy_url_text: settings.proxy_url.clone(),
            proxy_bypass_text: settings.proxy_bypass.clone(),
            proxy_pac_text: settings.proxy_pac_url.clone(),
            dotenv_text,
            split_drag: None,
            import_loading: false,
            import_error: None,
            last_import_path: String::new(),
            runner_running: false,
            focus_cycle: 0,
            custom_ca_text: settings.custom_ca_path.clone(),
            client_certs_text,
            active_setting: None,
            focus: cx.focus_handle(),
            tabs: Vec::new(),
            active_tab: 0,
            settings,
            settings_open: false,
            sidebar_section: SidebarSection::All,
            sidebar_pref: None,
            env_menu_open: false,
            style_menu_open: false,
            viewport: (1280., 820.),
            status_left: "siap".into(),
            status_right: "local-first".into(),
            _subscriptions: vec![
                sub_collections,
                sub_git,
                sub_runner,
                sub_mock,
                sub_envs,
                sub_history,
                sub_cookies,
            ],
        };
        // Session restore: tab dari sesi sebelumnya, atau satu tab
        // baru bila belum ada.
        let restored = shell.session.tabs.clone();
        let restored_active = shell.session.active_tab;
        if restored.is_empty() {
            shell.add_tab(cx);
        } else {
            for request in &restored {
                shell.add_tab(cx);
                let index = shell.tabs.len() - 1;
                shell.active_tab = index;
                shell.load_into_active_tab(request, cx);
            }
            shell.active_tab = restored_active.min(shell.tabs.len() - 1);
        }
        shell.sync_workspace_texts();
        shell.apply_dotenv(cx);
        Shell::start_watcher_loop(cx);
        if !shell.settings.onboarding_done {
            shell.notify_user("Selamat datang di Nyawit API — Ctrl+K untuk command palette");
        }
        if shell.settings.check_updates_on_start {
            shell.check_updates(cx);
        }
        shell.refresh_monitor();
        shell
    }

    #[allow(clippy::too_many_lines)]
    fn add_tab(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme;
        let editor = cx.new(|cx| EditorView::new(theme, cx));
        let response = cx.new(|cx| ResponseView::new(theme, cx));
        let websocket = cx.new(|cx| WebSocketView::new(theme, cx));
        let grpc = cx.new(|cx| GrpcView::new(theme, cx));
        let sub_editor = cx.subscribe(&editor, |this, editor, event, cx| match event {
            EditorEvent::Send(request) => this.send_request(request, cx),
            EditorEvent::Save(request) => this.save_request(request, cx),
            EditorEvent::NewTab => {
                this.add_tab(cx);
                this.active_tab = this.tabs.len() - 1;
                this.persist_session(cx);
                cx.notify();
            }
            EditorEvent::CloseTab => this.close_tab(this.active_tab, cx),
            EditorEvent::Changed => cx.notify(),
            EditorEvent::KindChanged(kind) => {
                if let Some(index) = this.tab_index_of_editor(&editor) {
                    this.set_tab_kind(index, *kind, cx);
                }
            }
            EditorEvent::Introspect(request) => {
                this.graphql_introspect(editor.clone(), request, cx);
            }
            EditorEvent::PickBodyFile => {
                if let Some(index) = this.tab_index_of_editor(&editor) {
                    Shell::pick_body_file(index, cx);
                }
            }
        });
        let sub_response = cx.subscribe(&response, |this, response, event, cx| match event {
            ResponseEvent::StartSse => {
                if let Some(index) = this
                    .tabs
                    .iter()
                    .position(|tab| tab.response.entity_id() == response.entity_id())
                {
                    this.start_sse(index, cx);
                }
            }
            ResponseEvent::StopSse => {
                if let Some(index) = this
                    .tabs
                    .iter()
                    .position(|tab| tab.response.entity_id() == response.entity_id())
                {
                    this.stop_sse(index, cx);
                }
            }
            ResponseEvent::SaveExample(name) => {
                if let Some(index) = this
                    .tabs
                    .iter()
                    .position(|tab| tab.response.entity_id() == response.entity_id())
                {
                    this.save_example(index, name.clone(), cx);
                }
            }
            ResponseEvent::Bookmark => {
                if let Some(index) = this
                    .tabs
                    .iter()
                    .position(|tab| tab.response.entity_id() == response.entity_id())
                {
                    this.save_example(index, "bookmark".to_string(), cx);
                }
            }
            ResponseEvent::Retry => {
                if let Some(index) = this
                    .tabs
                    .iter()
                    .position(|tab| tab.response.entity_id() == response.entity_id())
                {
                    this.active_tab = index;
                    let request = this.tabs[index].editor.read(cx).build_request();
                    this.send_request(&request, cx);
                }
            }
            ResponseEvent::Download => {
                if let Some(index) = this
                    .tabs
                    .iter()
                    .position(|tab| tab.response.entity_id() == response.entity_id())
                {
                    this.download_response(index, cx);
                }
            }
        });
        let sub_websocket = cx.subscribe(&websocket, |this, websocket, event, cx| match event {
            WebSocketEvent::Connect(config) => {
                if let Some(index) = this
                    .tabs
                    .iter()
                    .position(|tab| tab.websocket.entity_id() == websocket.entity_id())
                {
                    let prepared = this.prepare_ws_config(config);
                    this.connect_websocket(index, prepared, cx);
                }
            }
            WebSocketEvent::Send(message) => {
                if let Some(tab) = this
                    .tabs
                    .iter()
                    .find(|tab| tab.websocket.entity_id() == websocket.entity_id())
                {
                    if let Some(handle) = &tab.ws_handle {
                        if let Err(error) = handle.send_text(message.clone()) {
                            this.status_left = error.into();
                        }
                    } else {
                        this.status_left = "WebSocket belum terhubung".into();
                    }
                }
                cx.notify();
            }
            WebSocketEvent::Ping => {
                if let Some(tab) = this
                    .tabs
                    .iter()
                    .find(|tab| tab.websocket.entity_id() == websocket.entity_id())
                {
                    if let Some(handle) = &tab.ws_handle {
                        let _ = handle.ping();
                    }
                }
            }
            WebSocketEvent::Close => {
                if let Some(tab) = this
                    .tabs
                    .iter_mut()
                    .find(|tab| tab.websocket.entity_id() == websocket.entity_id())
                {
                    if let Some(handle) = tab.ws_handle.take() {
                        handle.close();
                    }
                }
                cx.notify();
            }
        });
        let sub_grpc = cx.subscribe(&grpc, |this, grpc, event, cx| match event {
            GrpcEvent::Call(config) => {
                if let Some(index) = this
                    .tabs
                    .iter()
                    .position(|tab| tab.grpc.entity_id() == grpc.entity_id())
                {
                    this.grpc_call(index, config, false, cx);
                }
            }
            GrpcEvent::ListMethods(config) => {
                if let Some(index) = this
                    .tabs
                    .iter()
                    .position(|tab| tab.grpc.entity_id() == grpc.entity_id())
                {
                    this.grpc_call(index, config, true, cx);
                }
            }
            GrpcEvent::PickProtoFile => {
                if let Some(index) = this
                    .tabs
                    .iter()
                    .position(|tab| tab.grpc.entity_id() == grpc.entity_id())
                {
                    Shell::pick_proto_file(index, cx);
                }
            }
        });
        self.tabs.push(Tab {
            editor,
            response,
            websocket,
            grpc,
            kind: RequestKind::Http,
            last_response: None,
            ws_handle: None,
            sse_stop: None,
            _subscriptions: vec![sub_editor, sub_response, sub_websocket, sub_grpc],
        });
    }

    fn tab_index_of_editor(&self, editor: &Entity<EditorView>) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.editor.entity_id() == editor.entity_id())
    }

    /// Ganti jenis request tab: panel bawah mengikuti, panel
    /// WebSocket/gRPC dimuat dari request editor.
    fn set_tab_kind(&mut self, index: usize, kind: RequestKind, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        tab.kind = kind;
        let request = tab.editor.read(cx).build_request();
        let websocket = tab.websocket.clone();
        let grpc = tab.grpc.clone();
        websocket.update(cx, |view, cx| view.load_request(&request, cx));
        grpc.update(cx, |view, cx| view.load_request(&request, cx));
        self.status_left = format!("jenis request: {}", kind.label()).into();
        cx.notify();
    }

    /// Substitusi environment + auth inherit untuk konfigurasi WS.
    fn prepare_ws_config(&self, config: &WsConfig) -> WsConfig {
        let mut probe = ApiRequest::new("ws", domain::models::Method::Get, config.url.clone());
        probe.headers.clone_from(&config.headers);
        probe.auth = config.auth.clone();
        let prepared = usecases::prepare_collection_request(
            &probe,
            &self.active_environment(),
            Some(&self.collection_auth),
        );
        WsConfig {
            url: prepared.url,
            headers: prepared.headers,
            auth: prepared.auth,
        }
    }

    fn close_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.tabs.len() <= 1 || index >= self.tabs.len() {
            return;
        }
        let closed_request = self.tabs[index].editor.read(cx).build_request();
        self.session.record_closed(closed_request);
        let tab = self.tabs.remove(index);
        if let Some(handle) = &tab.ws_handle {
            handle.close();
        }
        if let Some(stop) = &tab.sse_stop {
            stop.store(true, Ordering::Relaxed);
        }
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
        self.persist_session(cx);
        cx.notify();
    }

    fn load_into_active_tab(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.kind = request.kind;
            let editor = tab.editor.clone();
            let websocket = tab.websocket.clone();
            let grpc = tab.grpc.clone();
            let response = tab.response.clone();
            editor.update(cx, |editor, cx| editor.load_request(request, cx));
            websocket.update(cx, |view, cx| view.load_request(request, cx));
            grpc.update(cx, |view, cx| view.load_request(request, cx));
            let examples = request.examples.clone();
            response.update(cx, |view, cx| view.set_examples(examples, cx));
        }
        cx.notify();
    }

    fn active_environment(&self) -> Environment {
        let Some(name) = &self.settings.active_environment else {
            return Environment::new("default");
        };
        self.container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default()
            .into_iter()
            .find(|env| &env.name == name)
            .unwrap_or_else(|| Environment::new("default"))
    }

    #[allow(clippy::too_many_lines)]
    fn send_request(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        match request.kind {
            RequestKind::WebSocket => {
                let index = self.active_tab;
                if let Some(tab) = self.tabs.get(index) {
                    let websocket = tab.websocket.clone();
                    websocket.update(cx, |view, cx| view.load_request(request, cx));
                }
                let config = self.prepare_ws_config(&WsConfig::from_request(request));
                self.connect_websocket(index, config, cx);
                return;
            }
            RequestKind::Grpc => {
                let index = self.active_tab;
                if let Some(tab) = self.tabs.get(index) {
                    let grpc = tab.grpc.clone();
                    grpc.update(cx, |view, cx| view.load_request(request, cx));
                    let mut config = grpc.read(cx).config();
                    let prepared = usecases::prepare_collection_request(
                        request,
                        &self.active_environment(),
                        Some(&self.collection_auth),
                    );
                    config.auth = prepared.auth;
                    if prepared.url.contains("://") {
                        config.url = prepared.url;
                    }
                    if config.proto_path.trim().is_empty() {
                        if let Some(proto) = self
                            .collection_context
                            .as_ref()
                            .and_then(|collection| collection.protobuf.first_proto())
                        {
                            config.proto_path = proto.to_string();
                        }
                    }
                    self.grpc_call(index, &config, false, cx);
                }
                return;
            }
            RequestKind::Http | RequestKind::GraphQl => {}
        }
        // Jalur scripting: pre/post/tests script + assertion +
        // scope variabel lewat ScriptedRunner (core). Prompt
        // variable diambil dari field GUI Settings.
        let collection = self.collection_context.clone();
        let settings = collection.as_ref().map_or_else(
            || self.settings.clone(),
            |c| c.effective_settings(&self.settings),
        );
        let workspace_vars = self.workspace_variables();
        let runner = self.container.scripted_runner.clone();
        let env = self.active_environment();
        let request = request.clone();
        let prompt_values: BTreeMap<String, String> = settings
            .prompt_variables
            .iter()
            .map(|var| (var.name.clone(), var.value.clone()))
            .collect();
        self.status_left = "mengirim...".into();
        if let Some(tab) = self.tabs.get(self.active_tab) {
            let view = tab.response.clone();
            view.update(cx, |view, cx| view.set_loading(true, cx));
            let entry = TimelineEntry {
                label: format!("kirim {} {}", request.method, request.name),
                detail: request.url.clone(),
                at_ms: self.started_at.elapsed().as_millis(),
            };
            view.update(cx, |view, cx| view.append_timeline(entry, cx));
        }
        cx.notify();

        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let mut state = runner.initial_state_with_workspace(
                        &settings,
                        &env,
                        collection.as_ref(),
                        "",
                        &workspace_vars,
                    );
                    let prompt: PromptFn = Rc::new(move |name| prompt_values.get(name).cloned());
                    runner.run_single(
                        &request,
                        collection.as_ref(),
                        &settings,
                        &mut state,
                        &prompt,
                    )
                })
                .await;
            let () = entity.update(cx, |this, cx| {
                let passed = result.tests.iter().filter(|test| test.passed).count();
                if let Some(response) = &result.response {
                    this.send_timings.push(format!(
                        "{} {} {} -> {} ({} ms, {} byte)",
                        nyawit_core::now_timestamp(),
                        result.request.method,
                        result.request.name,
                        response.status,
                        response.duration_ms,
                        response.size_bytes
                    ));
                    if this.send_timings.len() > 100 {
                        this.send_timings.drain(..this.send_timings.len() - 100);
                    }
                    this.push_log(&format!(
                        "kirim {} {} -> {} ({} ms)",
                        result.request.method,
                        result.request.name,
                        response.status,
                        response.duration_ms
                    ));
                    this.status_left = format!(
                        "status {} · test {passed}/{}",
                        response.status,
                        result.tests.len()
                    )
                    .into();
                    this.status_right =
                        format!("{} ms · {} byte", response.duration_ms, response.size_bytes)
                            .into();
                    if let Some(uc) = &this.container.manage_history {
                        let _ = uc.execute_record(
                            nyawit_core::now_timestamp(),
                            result.request.clone(),
                            response,
                        );
                    }
                    if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                        tab.last_response = Some(response.clone());
                        let view = tab.response.clone();
                        let entry = TimelineEntry {
                            label: format!("response {}", response.status),
                            detail: format!(
                                "{} ms · {} byte",
                                response.duration_ms, response.size_bytes
                            ),
                            at_ms: this.started_at.elapsed().as_millis(),
                        };
                        view.update(cx, |view, cx| {
                            view.set_response(response, cx);
                            view.append_timeline(entry, cx);
                            view.set_script_results(
                                result.tests.clone(),
                                result.logs.clone(),
                                result.visualize_html.clone(),
                                cx,
                            );
                        });
                    }
                    this.refresh_history(cx);
                    this.refresh_cookies(cx);
                } else {
                    this.status_left = if result.skipped {
                        "dilewati oleh bru.skipRequest()".into()
                    } else {
                        format!("gagal: {}", result.error.clone().unwrap_or_default()).into()
                    };
                    if let Some(tab) = this.tabs.get(this.active_tab) {
                        let view = tab.response.clone();
                        let error = result.error.clone().unwrap_or_default();
                        let entry = TimelineEntry {
                            label: "gagal".to_string(),
                            detail: error.clone(),
                            at_ms: this.started_at.elapsed().as_millis(),
                        };
                        view.update(cx, |view, cx| {
                            view.clear(cx);
                            if !error.is_empty() {
                                view.set_error(error, cx);
                            }
                            view.append_timeline(entry, cx);
                            view.set_script_results(
                                result.tests.clone(),
                                result.logs.clone(),
                                result.visualize_html.clone(),
                                cx,
                            );
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn save_request(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        // Gabungkan konfigurasi panel WebSocket/gRPC ke request.
        let mut merged = request.clone();
        if let Some(tab) = self.tabs.get(self.active_tab) {
            match tab.kind {
                RequestKind::WebSocket => {
                    let config = tab.websocket.read(cx).config();
                    merged.url = config.url;
                    merged.headers = config.headers;
                }
                RequestKind::Grpc => {
                    let config = tab.grpc.read(cx).config();
                    merged.url = config.url;
                    merged.headers = config.metadata;
                    merged.grpc = Some(tab.grpc.read(cx).grpc_config());
                    merged.body = RequestBody::Json(config.data_text);
                }
                RequestKind::Http | RequestKind::GraphQl => {}
            }
        }
        let request = &merged;
        let Some(uc) = &self.container.manage_collections else {
            self.status_left = "storage tidak tersedia".into();
            cx.notify();
            return;
        };
        let mut collections = uc.execute_list().unwrap_or_default();
        let target = collections
            .iter_mut()
            .find(|c| c.name == "Tersimpan")
            .map_or_else(
                || Collection {
                    name: "Tersimpan".to_string(),
                    auth: self.collection_auth.clone(),
                    requests: vec![request.clone()],
                    ..Collection::default()
                },
                |c| {
                    if let Some(existing) = c
                        .requests
                        .iter_mut()
                        .find(|r| r.name == request.name && r.url == request.url)
                    {
                        *existing = request.clone();
                    } else {
                        c.requests.push(request.clone());
                    }
                    c.clone()
                },
            );
        let _ = uc.execute_save(&target);
        if let Some(tab) = self.tabs.get(self.active_tab) {
            let editor = tab.editor.clone();
            editor.update(cx, feature_editor::EditorView::mark_saved);
        }
        self.refresh_collections(cx);
        self.status_left = "request tersimpan ke collection Tersimpan".into();
        cx.notify();
    }

    /// Import auto-detect (Postman/Bruno folder/OpenAPI/Insomnia/
    /// WSDL/YAML/cURL) lewat `pkg/migration`; hasil disimpan
    /// sebagai YAML `*.nyawit.yaml` + environment ikut terbawa.
    fn import_collection(&mut self, path: &str, cx: &mut Context<Self>) {
        self.import_loading = true;
        self.import_error = None;
        self.last_import_path = path.to_string();
        self.status_left = format!("mengimport {path}...").into();
        cx.notify();
        let path_ref = std::path::Path::new(path);
        let result = match &self.container.import_collection {
            Some(uc) => uc.execute_path_and_save(path_ref),
            None => migration::import_path(path_ref),
        };
        match result {
            Ok(mut imported) => {
                if imported.format == migration::ImportFormat::OpenApi {
                    if let Some(sync) = &mut imported.collection.openapi {
                        sync.source = path.to_string();
                        sync.last_synced = nyawit_core::now_timestamp();
                    }
                    if let Some(storage) = &self.container.storage {
                        let _ = storage.save_collection(&imported.collection);
                    }
                }
                let count = imported.collection.requests.len();
                let env_count = imported.environments.len();
                self.refresh_collections(cx);
                self.refresh_environments(cx);
                self.status_left = format!(
                    "import {} {}: {count} request, {env_count} environment",
                    imported.format.label(),
                    imported.collection.name
                )
                .into();
            }
            Err(error) => {
                self.import_error = Some(format!("Import gagal: {error}"));
                self.status_left = format!("import gagal: {error}").into();
            }
        }
        self.import_loading = false;
        cx.notify();
    }

    /// Export collection ke YAML di folder data
    /// `exports/<slug>.nyawit.yaml` (format simpan kita).
    fn export_collection(&mut self, name: &str, cx: &mut Context<Self>) {
        let result = (|| -> Result<String, String> {
            let collections = self
                .container
                .manage_collections
                .as_ref()
                .ok_or("storage tidak tersedia")?
                .execute_list()
                .map_err(|e| e.to_string())?;
            let collection = collections
                .iter()
                .find(|collection| collection.name == name)
                .ok_or_else(|| format!("collection {name} tidak ditemukan"))?;
            let text = self
                .container
                .export_collection
                .execute(collection, migration::ExportFormat::Yaml)?;
            let storage = self
                .container
                .storage
                .as_ref()
                .ok_or("storage tidak tersedia")?;
            let dir = storage.root().join("exports");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let slug: String = name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() {
                        c.to_ascii_lowercase()
                    } else {
                        '-'
                    }
                })
                .collect();
            let path = dir.join(format!("{slug}.nyawit.yaml"));
            std::fs::write(&path, text).map_err(|e| e.to_string())?;
            Ok(path.display().to_string())
        })();
        self.status_left = match result {
            Ok(path) => format!("export YAML ditulis ke {path}").into(),
            Err(error) => format!("export gagal: {error}").into(),
        };
        cx.notify();
    }

    /// Snapshot sesi (tab aktif/tertutup/recent/runner config) ke
    /// `session.yaml` untuk restore saat aplikasi dibuka lagi.
    fn persist_session(&mut self, cx: &mut Context<Self>) {
        self.session.tabs = self
            .tabs
            .iter()
            .map(|tab| tab.editor.read(cx).build_request())
            .collect();
        self.session.active_tab = self.active_tab;
        if let Some(storage) = &self.container.storage {
            let _ = storage.save_session(&self.session);
        }
    }

    /// Muat `.env` folder data sebagai variabel global (tidak
    /// menimpa settings tersimpan; secret dimask di log).
    fn apply_dotenv(&mut self, _cx: &mut Context<Self>) {
        let Some(storage) = &self.container.storage else {
            return;
        };
        let vars = nyawit_core::load_dotenv(&storage.dotenv_path());
        if vars.is_empty() {
            return;
        }
        for (name, value) in &vars {
            if let Some(existing) = self
                .settings
                .global_variables
                .iter_mut()
                .find(|var| &var.name == name)
            {
                existing.value.clone_from(value);
            } else {
                self.settings.global_variables.push(Variable {
                    name: name.clone(),
                    value: value.clone(),
                    secret: true,
                    enabled: true,
                });
            }
        }
        self.status_left = format!(".env dimuat: {} variabel", vars.len()).into();
    }

    /// Poll watcher notify tiap detik: collection berubah di disk
    /// -> auto-refresh sidebar+runner; `.env` berubah -> muat ulang.
    /// Loop detik shell: watcher file, log mock, auto-save,
    /// hasil terminal, hasil cek pembaruan.
    fn start_watcher_loop(cx: &mut Context<Self>) {
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            entity.update(cx, |this, cx| {
                let mut changed = false;
                let event = this
                    .watcher
                    .as_ref()
                    .map_or_default(nyawit_core::DataWatcher::poll);
                if event.collections_changed {
                    this.refresh_collections(cx);
                    this.status_left = "collection berubah di disk — dimuat ulang".into();
                    changed = true;
                }
                if event.dotenv_changed {
                    this.apply_dotenv(cx);
                    changed = true;
                }
                // Log mock server yang jalan -> dashboard.
                let logs: Vec<(String, Vec<domain::mock::MockLogEntry>)> = this
                    .mock_servers
                    .iter()
                    .map(|(name, server)| (name.clone(), server.log()))
                    .collect();
                if !logs.is_empty() {
                    let view = this.mock.clone();
                    view.update(cx, |view, cx| {
                        for (name, log) in logs {
                            view.set_log(name, log, cx);
                        }
                    });
                }
                // Auto-save tab kotor sesuai delay preferences.
                if this.settings.auto_save
                    && this.last_autosave.elapsed()
                        >= Duration::from_secs(this.settings.auto_save_delay_secs.max(5))
                {
                    this.last_autosave = std::time::Instant::now();
                    let dirty = this.tabs.iter().any(|tab| tab.editor.read(cx).is_dirty());
                    if dirty {
                        this.save_all_tabs(cx);
                        this.status_left = "auto-save: tab tersimpan".into();
                        changed = true;
                    }
                }
                if let Some(rx) = &this.terminal_rx {
                    if let Ok(result) = rx.try_recv() {
                        this.terminal_output.push(format!("$ {}", result.command));
                        if !result.output.trim().is_empty() {
                            this.terminal_output.push(result.output);
                        }
                        if let Some(code) = result.exit_code {
                            if code != 0 {
                                this.terminal_output.push(format!("[exit {code}]"));
                            }
                        }
                        this.terminal_rx = None;
                        changed = true;
                    }
                }
                if let Some(rx) = &this.update_rx {
                    if let Ok(result) = rx.try_recv() {
                        this.update_rx = None;
                        match result {
                            Ok(info) if info.newer => {
                                this.notify_user(&format!(
                                    "Pembaruan tersedia: {} ({}) — pasang manual dari {}",
                                    info.tag, info.name, info.url
                                ));
                                this.status_left =
                                    format!("pembaruan tersedia: {}", info.tag).into();
                            }
                            Ok(info) => {
                                this.status_left =
                                    format!("sudah versi terbaru ({})", info.tag).into();
                            }
                            Err(error) => {
                                this.status_left = error.into();
                            }
                        }
                        changed = true;
                    }
                }
                if changed || event.any() {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn notify_user(&mut self, message: &str) {
        self.push_log(message);
        if self.settings.notifications_enabled {
            self.notifications.push(message.to_string());
            if self.notifications.len() > 50 {
                self.notifications.drain(..self.notifications.len() - 50);
            }
        }
    }

    /// Catat log aplikasi (devtools console); API key AI selalu
    /// diredaksi sebelum masuk.
    fn push_log(&mut self, message: &str) {
        let safe = domain::redact_secret(message, &self.settings.ai_api_key);
        self.app_logs
            .push(format!("{} {safe}", nyawit_core::now_timestamp()));
        if self.app_logs.len() > 200 {
            self.app_logs.drain(..self.app_logs.len() - 200);
        }
    }

    fn sync_workspace_texts(&mut self) {
        let workspace = self.registry.active_workspace().clone();
        self.workspace_docs_text.clone_from(&workspace.docs);
        self.workspace_vars_text = workspace
            .variables
            .iter()
            .map(|var| {
                format!(
                    "{}{}={}",
                    if var.secret { "!" } else { "" },
                    var.name,
                    var.value
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
    }

    fn workspace_variables(&self) -> Vec<Variable> {
        self.registry.active_workspace().variables.clone()
    }

    fn persist_registry(&mut self) {
        if let Some(storage) = &self.container.storage {
            if let Ok(registry) = storage.load_registry() {
                // Pertahankan docs/variabel yang sedang diedit.
                let mut merged = registry;
                for workspace in &mut merged.workspaces {
                    if let Some(local) = self.registry.get(&workspace.name) {
                        workspace.docs.clone_from(&local.docs);
                        workspace.variables.clone_from(&local.variables);
                    }
                }
                merged.active.clone_from(&self.registry.active);
                self.registry = merged;
            }
            let _ = storage.save_registry(&self.registry);
        }
    }

    fn switch_workspace(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(storage) = self.container.storage.clone() else {
            self.status_left = "storage tidak tersedia".into();
            cx.notify();
            return;
        };
        match self.registry.switch(name) {
            Ok(active) => {
                let _ = storage.save_registry(&self.registry);
                match storage.workspace_storage(&active) {
                    Ok((registry, ws_storage)) => {
                        self.registry = registry;
                        self.container = AppContainer::with_storage(Some(ws_storage.clone()));
                        self.session = ws_storage.load_session().unwrap_or_default();
                        self.watcher = nyawit_core::DataWatcher::new(
                            &ws_storage.collections_dir(),
                            &ws_storage.dotenv_path(),
                        )
                        .ok();
                        self.collection_context = None;
                        self.collection_auth = Auth::None;
                        self.sync_workspace_texts();
                        self.refresh_collections(cx);
                        self.refresh_environments(cx);
                        self.refresh_history(cx);
                        self.refresh_cookies(cx);
                        let mocks = ws_storage.load_mocks().unwrap_or_default();
                        let view = self.mock.clone();
                        view.update(cx, |view, cx| view.set_mocks(mocks, cx));
                        self.push_log(&format!("pindah workspace ke {active}"));
                        self.status_left = format!("workspace aktif: {active}").into();
                    }
                    Err(error) => {
                        self.status_left = format!("pindah workspace gagal: {error}").into();
                    }
                }
            }
            Err(error) => self.status_left = error.into(),
        }
        cx.notify();
    }

    fn create_workspace(&mut self, cx: &mut Context<Self>) {
        let name = self.workspace_name_text.trim().to_string();
        match self.registry.create(&name) {
            Ok(created) => {
                self.persist_registry();
                if let Some(storage) = &self.container.storage {
                    let _ = storage.workspace_storage(&created);
                }
                self.workspace_name_text.clear();
                self.push_log(&format!("workspace {created} dibuat"));
                self.status_left = format!("workspace {created} dibuat").into();
            }
            Err(error) => self.status_left = error.into(),
        }
        cx.notify();
    }

    fn save_workspace_overview(&mut self, cx: &mut Context<Self>) {
        let docs = self.workspace_docs_text.clone();
        let variables: Vec<Variable> = self
            .workspace_vars_text
            .lines()
            .filter_map(|line| {
                let (key, value) = line.trim().split_once('=')?;
                let (secret, key) = match key.trim().strip_prefix('!') {
                    Some(stripped) => (true, stripped.trim()),
                    None => (false, key.trim()),
                };
                if key.is_empty() {
                    None
                } else {
                    Some(Variable {
                        name: key.to_string(),
                        value: value.trim().to_string(),
                        secret,
                        enabled: true,
                    })
                }
            })
            .collect();
        let active = self.registry.active.clone();
        if let Some(workspace) = self.registry.get_mut(&active) {
            workspace.docs = docs;
            workspace.variables = variables;
        }
        self.persist_registry();
        self.status_left = format!("overview workspace {active} tersimpan").into();
        cx.notify();
    }

    fn move_collection_workspace(
        &mut self,
        collection: &str,
        target: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(storage) = self.container.storage.clone() else {
            return;
        };
        let from = self.registry.active.clone();
        let result = (|| -> Result<String, String> {
            let (_, target_storage) = storage
                .workspace_storage(target)
                .map_err(|e| e.to_string())?;
            let moved = storage
                .move_collection_to(collection, &target_storage)
                .map_err(|e| e.to_string())?;
            self.registry.move_collection(&moved.name, &from, target)?;
            storage
                .save_registry(&self.registry)
                .map_err(|e| e.to_string())?;
            Ok(moved.name)
        })();
        match result {
            Ok(name) => {
                self.push_log(&format!("collection {name} pindah {from} -> {target}"));
                self.status_left = format!("collection {name} pindah ke {target}").into();
                self.refresh_collections(cx);
            }
            Err(error) => self.status_left = format!("pindah collection gagal: {error}").into(),
        }
        cx.notify();
    }

    /// Jalankan perintah Git Studio di thread latar.
    fn run_git(&mut self, dir: &str, command: GitCommand, cx: &mut Context<Self>) {
        let dir = if dir.trim().is_empty() {
            self.container
                .storage
                .as_ref()
                .map_or_else(|| ".".to_string(), |s| s.root().display().to_string())
        } else {
            dir.trim().to_string()
        };
        self.push_log(&format!("git {command:?} di {dir}"));
        self.status_left = "git berjalan...".into();
        cx.notify();
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let repo = nyawit_core::GitRepo::new(&dir);
                    let output = match &command {
                        GitCommand::Refresh => repo.status().map(|status| status.summary()),
                        GitCommand::Init => repo.init(),
                        GitCommand::StageAll => repo.stage(&[]).map(|_| "semua ter-stage".into()),
                        GitCommand::Stage(path) => repo
                            .stage(std::slice::from_ref(path))
                            .map(|_| format!("{path} ter-stage")),
                        GitCommand::UnstageAll => repo.unstage(&[]).map(|_| "semua unstage".into()),
                        GitCommand::Commit(message) => repo.commit(message),
                        GitCommand::SwitchBranch(name) => repo.switch_branch(name),
                        GitCommand::CreateBranch(name) => repo.create_branch(name),
                        GitCommand::Pull => repo.pull(),
                        GitCommand::Push => repo.push(),
                        GitCommand::Stash => repo.stash(""),
                        GitCommand::StashPop => repo.stash_pop(),
                        GitCommand::StashList => repo.stash_list(),
                        GitCommand::Log => repo.log(30).map(|commits| {
                            commits
                                .iter()
                                .map(domain::GitCommit::label)
                                .collect::<Vec<_>>()
                                .join("\n")
                        }),
                        GitCommand::Diff(path, staged) => {
                            repo.diff(path.as_deref(), *staged).map(|diff| {
                                if diff.trim().is_empty() {
                                    "(tidak ada diff)".to_string()
                                } else {
                                    diff
                                }
                            })
                        }
                        GitCommand::Clone(url) => {
                            nyawit_core::GitRepo::clone(url, std::path::Path::new(&dir))
                        }
                    };
                    let status = repo.status().ok();
                    let branches = repo.branches().unwrap_or_default();
                    (output, status, branches)
                })
                .await;
            let () = entity.update(cx, |this, cx| {
                let (output, status, branches) = result;
                let text = match &output {
                    Ok(text) if text.trim().is_empty() => "(selesai)".to_string(),
                    Ok(text) => text.clone(),
                    Err(error) => format!("git gagal: {error}"),
                };
                this.push_log(text.lines().next().unwrap_or_default());
                this.status_left = text.lines().next().unwrap_or_default().to_string().into();
                let view = this.git.clone();
                view.update(cx, |view, cx| view.set_result(status, branches, &text, cx));
                this.refresh_collections(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn open_collection_app(&mut self, title: &str, html: &str, cx: &mut Context<Self>) {
        if html.trim().is_empty() {
            self.status_left = "Collection App kosong; isi HTML di settings Lanjutan".into();
        } else {
            match nyawit_core::open_html_in_browser(html, title) {
                Ok(path) => {
                    self.push_log(&format!(
                        "Collection App {title} dibuka di browser ({path})"
                    ));
                    self.status_left = format!("app {title} dibuka di browser sistem").into();
                }
                Err(error) => self.status_left = error.into(),
            }
        }
        cx.notify();
    }

    /// Cek/sinkron `OpenAPI` collection (fetch URL/file di latar).
    fn openapi_check(&mut self, name: &str, sync: bool, cx: &mut Context<Self>) {
        let name = name.to_string();
        let Some(storage) = self.container.storage.clone() else {
            return;
        };
        let collection = storage
            .load_collections()
            .unwrap_or_default()
            .into_iter()
            .find(|collection| collection.name == name);
        let Some(mut collection) = collection else {
            self.status_left = format!("collection {name} tidak ditemukan").into();
            cx.notify();
            return;
        };
        let source = collection
            .openapi
            .as_ref()
            .map_or_else(String::new, |sync| sync.source.clone());
        if source.trim().is_empty() {
            self.status_left =
                "sumber OpenAPI kosong; isi openapi=<url|file> di settings Lanjutan".into();
            self.sidebar_section = SidebarSection::Specs;
            cx.notify();
            return;
        }
        self.status_left = format!("memeriksa spec {source}...").into();
        cx.notify();
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let text = if source.starts_with("http://") || source.starts_with("https://") {
                        nyawit_core::fetch_text_blocking(&source)?
                    } else {
                        std::fs::read_to_string(&source)
                            .map_err(|e| format!("baca spec {source}: {e}"))?
                    };
                    if sync {
                        let diff = migration::sync_collection_from_openapi(
                            &mut collection,
                            &text,
                            &source,
                            &nyawit_core::now_timestamp(),
                        )?;
                        storage
                            .save_collection(&collection)
                            .map_err(|e| e.to_string())?;
                        Ok::<Vec<String>, String>(diff.lines())
                    } else {
                        let endpoints = migration::spec_endpoints(&text)?;
                        let old = collection
                            .openapi
                            .as_ref()
                            .map_or_else(Vec::new, |sync| sync.endpoints.clone());
                        let mut lines = domain::diff_endpoints(&old, &endpoints).lines();
                        lines.push("Endpoint spec saat ini:".to_string());
                        lines.extend(endpoints.iter().map(domain::SpecEndpoint::label));
                        Ok(lines)
                    }
                })
                .await;
            let () = entity.update(cx, |this, cx| {
                match result {
                    Ok(lines) => {
                        this.spec_lines = lines;
                        this.sidebar_section = SidebarSection::Specs;
                        this.status_left =
                            this.spec_lines.first().cloned().unwrap_or_default().into();
                        this.push_log(&format!(
                            "OpenAPI {} {name}: {}",
                            if sync { "sync" } else { "check" },
                            this.spec_lines.first().cloned().unwrap_or_default()
                        ));
                        this.refresh_collections(cx);
                    }
                    Err(error) => {
                        this.spec_lines = vec![format!("gagal: {error}")];
                        this.status_left = format!("OpenAPI gagal: {error}").into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Viewer spec mandiri dari field sumber (file/URL).
    fn view_spec_source(&mut self, cx: &mut Context<Self>) {
        let source = self.spec_source_text.trim().to_string();
        if source.is_empty() {
            self.status_left = "isi path/URL spec dulu".into();
            cx.notify();
            return;
        }
        self.status_left = format!("memuat spec {source}...").into();
        cx.notify();
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let text = if source.starts_with("http://") || source.starts_with("https://") {
                        nyawit_core::fetch_text_blocking(&source)?
                    } else {
                        std::fs::read_to_string(&source)
                            .map_err(|e| format!("baca spec {source}: {e}"))?
                    };
                    let (title, version) = migration::spec_info(&text)?;
                    let endpoints = migration::spec_endpoints(&text)?;
                    let mut lines =
                        vec![format!("{title} {version} — {} endpoint", endpoints.len())];
                    lines.extend(endpoints.iter().map(domain::SpecEndpoint::label));
                    Ok::<Vec<String>, String>(lines)
                })
                .await;
            let () = entity.update(cx, |this, cx| {
                match result {
                    Ok(lines) => {
                        this.status_left = lines.first().cloned().unwrap_or_default().into();
                        this.spec_lines = lines;
                    }
                    Err(error) => {
                        this.spec_lines = vec![format!("gagal: {error}")];
                        this.status_left = format!("spec gagal: {error}").into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn ai_provider(&self) -> domain::AiProvider {
        domain::AiProvider {
            endpoint: self.ai_endpoint_text.trim().to_string(),
            model: self.ai_model_text.trim().to_string(),
            api_key: self.ai_api_key_text.trim().to_string(),
        }
    }

    fn ai_test(&mut self, cx: &mut Context<Self>) {
        self.apply_settings_texts();
        let provider = self.ai_provider();
        self.ai_status = "menguji koneksi AI...".to_string();
        cx.notify();
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { nyawit_core::test_connection_blocking(&provider) })
                .await;
            let () = entity.update(cx, |this, cx| {
                this.ai_status = match result {
                    Ok(count) => format!(
                        "koneksi AI ok ({} model dilaporkan, key {})",
                        count,
                        domain::mask_secret(&this.settings.ai_api_key)
                    ),
                    Err(error) => format!("tes AI gagal: {error}"),
                };
                this.push_log(&this.ai_status.clone());
                cx.notify();
            });
        })
        .detach();
    }

    /// Chat/generate/inline-assist AI di thread latar.
    /// `kind`: chat | generate | explain | fix.
    #[allow(clippy::too_many_lines)]
    fn ai_send(&mut self, kind: &str, cx: &mut Context<Self>) {
        self.apply_settings_texts();
        let provider = self.ai_provider();
        if !provider.is_configured() {
            self.ai_status = "isi endpoint + model AI di Preferences > AI dulu".to_string();
            self.settings_open = true;
            self.pref_section = PrefSection::Ai;
            cx.notify();
            return;
        }
        let input = self.ai_input.trim().to_string();
        let active_request = self
            .tabs
            .get(self.active_tab)
            .map(|tab| tab.editor.read(cx).build_request());
        let script = active_request.as_ref().map_or_else(String::new, |request| {
            if !request.tests_script.trim().is_empty() {
                request.tests_script.clone()
            } else if !request.post_response_script.trim().is_empty() {
                request.post_response_script.clone()
            } else {
                request.pre_request_script.clone()
            }
        });
        let messages = match kind {
            "generate" => {
                if input.is_empty() {
                    self.ai_status = "tulis prompt generate script dulu".to_string();
                    cx.notify();
                    return;
                }
                self.ai_chat
                    .push(domain::AiMessage::user(format!("Generate script: {input}")));
                let context = active_request.as_ref().map_or_else(String::new, |request| {
                    format!("{} {} {}", request.method, request.url, request.name)
                });
                domain::generate_script_messages(&input, &context)
            }
            "explain" => {
                if script.trim().is_empty() {
                    self.ai_status = "script tab aktif kosong".to_string();
                    cx.notify();
                    return;
                }
                self.ai_chat
                    .push(domain::AiMessage::user("Jelaskan script tab aktif"));
                domain::explain_script_messages(&script)
            }
            "fix" => {
                if script.trim().is_empty() {
                    self.ai_status = "script tab aktif kosong".to_string();
                    cx.notify();
                    return;
                }
                self.ai_chat
                    .push(domain::AiMessage::user("Perbaiki script tab aktif"));
                domain::fix_script_messages(
                    &script,
                    if input.is_empty() {
                        "perbaiki agar jalan"
                    } else {
                        &input
                    },
                )
            }
            _ => {
                if input.is_empty() {
                    return;
                }
                let history = self.ai_chat.clone();
                self.ai_chat.push(domain::AiMessage::user(input.clone()));
                domain::chat_messages(&history, &input)
            }
        };
        self.ai_input.clear();
        self.ai_status = "AI berpikir...".to_string();
        self.push_log(&format!(
            "AI {kind} ke {} model {}",
            provider.endpoint, provider.model
        ));
        cx.notify();
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { nyawit_core::chat_completion_blocking(&provider, &messages) })
                .await;
            let () = entity.update(cx, |this, cx| {
                match result {
                    Ok(reply) => {
                        this.ai_chat.push(domain::AiMessage::assistant(reply));
                        this.ai_status = "selesai".to_string();
                    }
                    Err(error) => {
                        this.ai_status = format!("AI gagal: {error}");
                        this.push_log(&this.ai_status.clone());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Terapkan blok kode balasan AI terakhir ke script
    /// post-response tab aktif (generate/fix).
    fn ai_apply_code(&mut self, cx: &mut Context<Self>) {
        let Some(reply) = self
            .ai_chat
            .iter()
            .rev()
            .find(|message| message.role == domain::AiRole::Assistant)
            .map(|message| message.content.clone())
        else {
            self.ai_status = "belum ada balasan AI".to_string();
            cx.notify();
            return;
        };
        let code = domain::extract_code_block(&reply);
        if let Some(tab) = self.tabs.get(self.active_tab) {
            let editor = tab.editor.clone();
            let mut request = editor.read(cx).build_request();
            request.post_response_script = code;
            editor.update(cx, |editor, cx| editor.load_request(&request, cx));
            self.ai_status = "kode AI diterapkan ke post-response script tab aktif".to_string();
            self.push_log("kode AI diterapkan ke script tab aktif");
        }
        cx.notify();
    }

    /// Cek rilis GitHub di thread latar (notifikasi saja,
    /// tidak pernah memasang diam-diam).
    fn check_updates(&mut self, _cx: &mut Context<Self>) {
        if self.update_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel::<Result<nyawit_core::UpdateInfo, String>>();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let result = match runtime {
                Ok(runtime) => runtime.block_on(nyawit_core::check_latest_release(
                    "nyawit-dev/nyawit-api-rust",
                    env!("CARGO_PKG_VERSION"),
                )),
                Err(error) => Err(error.to_string()),
            };
            let _ = tx.send(result);
        });
        self.status_left = "mengecek pembaruan…".into();
    }

    fn refresh_monitor(&mut self) {
        let stats = nyawit_core::process_stats();
        let (last_cpu, last_at) = self.last_cpu;
        let elapsed = last_at.elapsed().as_secs_f64();
        let cpu_percent = if elapsed > 0.1 && stats.cpu_seconds >= last_cpu {
            ((stats.cpu_seconds - last_cpu) / elapsed * 100.0).min(999.0)
        } else {
            0.0
        };
        self.last_cpu = (stats.cpu_seconds, std::time::Instant::now());
        self.monitor_text = format!(
            "pid {} · CPU {:.1}% · RAM {:.1} MiB · {} thread",
            stats.pid, cpu_percent, stats.memory_mib, stats.threads
        );
        self.status_right = format!("CPU {:.0}% · {:.0} MiB", cpu_percent, stats.memory_mib).into();
    }

    fn run_terminal(&mut self, cx: &mut Context<Self>) {
        let command = self.terminal_input.trim().to_string();
        if command.is_empty() || self.terminal_rx.is_some() {
            return;
        }
        self.terminal_input.clear();
        let (tx, rx) = std::sync::mpsc::channel();
        self.terminal_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(nyawit_core::run_shell_command(&command));
        });
        cx.notify();
    }

    // ---------------------------------------------------------
    // Mock server (shell menjalankan server core)
    // ---------------------------------------------------------

    fn sync_mock_running(&self, cx: &mut Context<Self>) {
        let running: BTreeMap<String, u16> = self
            .mock_servers
            .iter()
            .map(|(name, server)| (name.clone(), server.port))
            .collect();
        let view = self.mock.clone();
        view.update(cx, |view, cx| view.set_running(running, cx));
    }

    fn start_mock(&mut self, config: &MockServerConfig, cx: &mut Context<Self>) {
        if let Some(old) = self.mock_servers.remove(&config.name) {
            old.stop();
        }
        match nyawit_core::start_mock_server(config.clone(), "127.0.0.1") {
            Ok(server) => {
                let url = server.url();
                self.mock_servers.insert(config.name.clone(), server);
                self.status_left = format!("mock {} jalan di {url}", config.name).into();
                self.notify_user(&format!("Mock {} jalan di {url}", config.name));
            }
            Err(error) => {
                self.status_left = error.clone().into();
                let view = self.mock.clone();
                view.update(cx, |view, cx| view.set_status(error, cx));
            }
        }
        self.sync_mock_running(cx);
        cx.notify();
    }

    fn stop_mock(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(server) = self.mock_servers.remove(name) {
            server.stop();
            self.status_left = format!("mock {name} berhenti").into();
        }
        self.sync_mock_running(cx);
        cx.notify();
    }

    fn push_mock(&mut self, mock: MockServerConfig, cx: &mut Context<Self>) {
        let Some(storage) = &self.container.storage else {
            self.status_left = "storage tidak tersedia".into();
            cx.notify();
            return;
        };
        let mut mocks = storage.load_mocks().unwrap_or_default();
        mocks.retain(|existing| existing.name != mock.name);
        let name = mock.name.clone();
        let routes = mock.routes.len();
        mocks.push(mock);
        let _ = storage.save_mocks(&mocks);
        let view = self.mock.clone();
        view.update(cx, |view, cx| view.set_mocks(mocks, cx));
        self.sidebar_section = SidebarSection::Mock;
        self.status_left = format!("mock {name} dibuat ({routes} route)").into();
        cx.notify();
    }

    fn create_mock_from_collection(&mut self, name: &str, cx: &mut Context<Self>) {
        let collections = self
            .container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        if let Some(collection) = collections.iter().find(|c| c.name == name) {
            let mock = domain::mock_from_collection(collection, 4010);
            self.push_mock(mock, cx);
        } else {
            self.status_left = format!("collection {name} tidak ditemukan").into();
            cx.notify();
        }
    }

    fn create_mock_from_openapi(&mut self, path: &str, cx: &mut Context<Self>) {
        let result = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| migration::mock_from_openapi(&text, 4010));
        match result {
            Ok(mock) => self.push_mock(mock, cx),
            Err(error) => {
                self.status_left = format!("mock dari OpenAPI gagal: {error}").into();
                cx.notify();
            }
        }
    }

    // ---------------------------------------------------------
    // Command palette + shortcut global
    // ---------------------------------------------------------

    fn palette_items(&self, cx: &Context<Self>) -> Vec<PaletteItem> {
        let bindings = effective_keybindings(&self.settings.keybindings);
        let chord_of = |action: AppAction| {
            bindings
                .iter()
                .find(|binding| binding.action == action)
                .map_or_default(|binding| binding.chord.clone())
        };
        let mut items: Vec<PaletteItem> = AppAction::all()
            .into_iter()
            .filter(|action| !matches!(action, AppAction::GoToTab(_)))
            .map(|action| {
                PaletteItem::new(
                    action.label(),
                    chord_of(action),
                    "Aksi",
                    PaletteAction::App(action),
                )
            })
            .collect();
        for section in PrefSection::all() {
            items.push(PaletteItem::new(
                format!("Preferences: {}", section.label()),
                "settings",
                "Settings",
                PaletteAction::OpenSettingsSection(section.label().to_string()),
            ));
        }
        let collections = self
            .container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        for collection in &collections {
            items.push(PaletteItem::new(
                collection.name.clone(),
                format!("{} request", collection.requests.len()),
                "Collection",
                PaletteAction::OpenCollection(collection.name.clone()),
            ));
            for request in &collection.requests {
                items.push(PaletteItem::new(
                    request.name.clone(),
                    format!("{} {}", request.method, request.url),
                    collection.name.clone(),
                    PaletteAction::OpenRequest {
                        collection: collection.name.clone(),
                        request: request.name.clone(),
                    },
                ));
            }
        }
        let envs = self
            .container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        for env in envs {
            items.push(PaletteItem::new(
                format!("Environment: {}", env.name),
                format!("{} variabel", env.variables.len()),
                "Environment",
                PaletteAction::ActivateEnvironment(env.name),
            ));
        }
        let _ = cx;
        items
    }

    fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = true;
        self.palette_query.clear();
        self.palette_selected = 0;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn execute_palette_item(
        &mut self,
        item: PaletteItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.palette_open = false;
        match item.action {
            PaletteAction::App(action) => self.execute_action(action, window, cx),
            PaletteAction::OpenSettingsSection(label) => {
                self.pref_section = PrefSection::from_label(&label);
                self.settings_open = true;
                cx.notify();
            }
            PaletteAction::OpenCollection(name) => {
                self.sidebar_section = SidebarSection::Collections;
                self.session.push_recent(&name);
                self.status_left = format!("collection {name}").into();
                cx.notify();
            }
            PaletteAction::OpenRequest {
                collection,
                request,
            } => {
                let collections = self
                    .container
                    .manage_collections
                    .as_ref()
                    .and_then(|uc| uc.execute_list().ok())
                    .unwrap_or_default();
                if let Some(found) = collections.iter().find(|c| c.name == collection) {
                    if let Some(found_request) = found.requests.iter().find(|r| r.name == request) {
                        self.collection_auth = found.auth.clone();
                        self.collection_context = Some(found.clone());
                        let request = found_request.clone();
                        self.load_into_active_tab(&request, cx);
                        self.status_left = format!("membuka {}", request.name).into();
                    }
                }
                cx.notify();
            }
            PaletteAction::ActivateEnvironment(name) => {
                self.settings.active_environment = Some(name.clone());
                self.persist_settings();
                self.refresh_environments(cx);
                self.status_left = format!("environment aktif: {name}").into();
                cx.notify();
            }
        }
    }

    fn cycle_environment(&mut self, cx: &mut Context<Self>) {
        let envs = self
            .container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        if envs.is_empty() {
            self.sidebar_section = SidebarSection::Environments;
            self.status_left = "belum ada environment".into();
            cx.notify();
            return;
        }
        let current = self
            .settings
            .active_environment
            .as_ref()
            .and_then(|name| envs.iter().position(|env| &env.name == name));
        let next = match current {
            Some(index) if index + 1 < envs.len() => Some(envs[index + 1].name.clone()),
            Some(_) => None,
            None => Some(envs[0].name.clone()),
        };
        self.settings.active_environment.clone_from(&next);
        self.persist_settings();
        self.refresh_environments(cx);
        self.status_left = match next {
            Some(name) => format!("environment aktif: {name}").into(),
            None => "tanpa environment".into(),
        };
        cx.notify();
    }

    /// Export collection konteks/pertama ke format batch 6
    /// (HTML docs / ZIP / `OpenCollection`) di folder exports.
    fn export_current_collection(
        &mut self,
        format: migration::ExportFormat,
        cx: &mut Context<Self>,
    ) {
        let result = (|| -> Result<String, String> {
            let collection = match &self.collection_context {
                Some(collection) => collection.clone(),
                None => self
                    .container
                    .manage_collections
                    .as_ref()
                    .ok_or("storage tidak tersedia")?
                    .execute_list()
                    .map_err(|e| e.to_string())?
                    .into_iter()
                    .next()
                    .ok_or("belum ada collection")?,
            };
            let storage = self
                .container
                .storage
                .as_ref()
                .ok_or("storage tidak tersedia")?;
            let dir = storage.root().join("exports");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let slug: String = collection
                .name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() {
                        c.to_ascii_lowercase()
                    } else {
                        '-'
                    }
                })
                .collect();
            let path = dir.join(format!("{slug}.{}", format.extension()));
            if format == migration::ExportFormat::Zip {
                let bytes = migration::export_collection_zip(&collection)?;
                std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
            } else {
                let text = self
                    .container
                    .export_collection
                    .execute(&collection, format)?;
                std::fs::write(&path, text).map_err(|e| e.to_string())?;
            }
            Ok(path.display().to_string())
        })();
        self.status_left = match result {
            Ok(path) => format!("export {} ditulis ke {path}", format.label()).into(),
            Err(error) => format!("export gagal: {error}").into(),
        };
        cx.notify();
    }

    #[allow(clippy::too_many_lines)]
    fn execute_action(&mut self, action: AppAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            AppAction::SendRequest => {
                if let Some(tab) = self.tabs.get(self.active_tab) {
                    let request = tab.editor.read(cx).build_request();
                    self.send_request(&request, cx);
                }
            }
            AppAction::SaveRequest => {
                if let Some(tab) = self.tabs.get(self.active_tab) {
                    let request = tab.editor.read(cx).build_request();
                    self.save_request(&request, cx);
                }
            }
            AppAction::SaveAll => self.save_all_tabs(cx),
            AppAction::NewTab | AppAction::NewRequest => {
                self.add_tab(cx);
                self.active_tab = self.tabs.len() - 1;
                self.persist_session(cx);
                cx.notify();
            }
            AppAction::CloseTab => self.close_tab(self.active_tab, cx),
            AppAction::CloseOtherTabs => {
                while self.tabs.len() > 1 {
                    let index = usize::from(self.active_tab == 0);
                    let before = self.tabs.len();
                    self.close_tab(index, cx);
                    if self.tabs.len() == before {
                        break;
                    }
                }
                self.active_tab = 0;
                cx.notify();
            }
            AppAction::ReopenClosedTab => self.reopen_closed_tab(cx),
            AppAction::NextTab => {
                if !self.tabs.is_empty() {
                    self.active_tab = (self.active_tab + 1) % self.tabs.len();
                }
                cx.notify();
            }
            AppAction::PreviousTab => {
                if !self.tabs.is_empty() {
                    self.active_tab = (self.active_tab + self.tabs.len() - 1) % self.tabs.len();
                }
                cx.notify();
            }
            AppAction::GoToTab(index) => {
                let index = usize::from(index).saturating_sub(1);
                if index < self.tabs.len() {
                    self.active_tab = index;
                }
                cx.notify();
            }
            AppAction::CommandPalette => self.open_palette(window, cx),
            AppAction::SidebarSearch => {
                self.sidebar_section = SidebarSection::Collections;
                let view = self.collections.clone();
                view.update(cx, |view, cx| view.focus_search(window, cx));
                cx.notify();
            }
            AppAction::Import => {
                self.sidebar_section = SidebarSection::Collections;
                let view = self.collections.clone();
                view.update(cx, |view, cx| view.focus_import(window, cx));
                self.status_left = "tulis path file/folder import lalu Enter".into();
                cx.notify();
            }
            AppAction::CycleEnvironment => self.cycle_environment(cx),
            AppAction::Environments => {
                self.sidebar_section = SidebarSection::Environments;
                cx.notify();
            }
            AppAction::Collections => {
                self.sidebar_section = SidebarSection::Collections;
                cx.notify();
            }
            AppAction::Runner => {
                self.sidebar_section = SidebarSection::Runner;
                cx.notify();
            }
            AppAction::MockServer => {
                self.sidebar_section = SidebarSection::Mock;
                cx.notify();
            }
            AppAction::Cookies => {
                self.sidebar_section = SidebarSection::Cookies;
                cx.notify();
            }
            AppAction::History => {
                self.sidebar_section = SidebarSection::History;
                cx.notify();
            }
            AppAction::Preferences => {
                self.settings_open = !self.settings_open;
                cx.notify();
            }
            AppAction::ZoomIn => {
                self.settings.zoom_percent = (self.settings.zoom_percent + 10).min(200);
                self.persist_settings();
                self.refresh_theme_scale(cx);
                self.status_left = format!("zoom {}%", self.settings.zoom_percent).into();
                cx.notify();
            }
            AppAction::ZoomOut => {
                self.settings.zoom_percent = self.settings.zoom_percent.saturating_sub(10).max(50);
                self.persist_settings();
                self.refresh_theme_scale(cx);
                self.status_left = format!("zoom {}%", self.settings.zoom_percent).into();
                cx.notify();
            }
            AppAction::ZoomReset => {
                self.settings.zoom_percent = 100;
                self.persist_settings();
                self.refresh_theme_scale(cx);
                self.status_left = "zoom 100%".into();
                cx.notify();
            }
            AppAction::Prettify => {
                if let Some(tab) = self.tabs.get(self.active_tab) {
                    let editor = tab.editor.clone();
                    editor.update(cx, feature_editor::EditorView::prettify_body);
                }
                self.status_left = "body di-prettify".into();
                cx.notify();
            }
            AppAction::Terminal => {
                self.terminal_open = !self.terminal_open;
                if self.terminal_open {
                    self.active_setting = Some(SettingField::TerminalInput);
                    window.focus(&self.focus, cx);
                }
                cx.notify();
            }
            AppAction::Changelog => {
                self.changelog_open = !self.changelog_open;
                cx.notify();
            }
            AppAction::Notifications => {
                self.notifications_open = !self.notifications_open;
                cx.notify();
            }
            AppAction::CheckUpdates => self.check_updates(cx),
            AppAction::ExportDocs => {
                self.export_current_collection(migration::ExportFormat::HtmlDocs, cx);
            }
            AppAction::ExportZip => {
                self.export_current_collection(migration::ExportFormat::Zip, cx);
            }
            AppAction::ExportOpenCollection => {
                self.export_current_collection(migration::ExportFormat::OpenCollection, cx);
            }
            AppAction::WorkspaceHome => {
                self.sidebar_section = SidebarSection::Home;
                cx.notify();
            }
            AppAction::GitStudio => {
                self.sidebar_section = SidebarSection::Git;
                cx.notify();
            }
            AppAction::ApiSpecs => {
                self.sidebar_section = SidebarSection::Specs;
                cx.notify();
            }
            AppAction::AiAssistant => {
                self.sidebar_section = SidebarSection::Ai;
                cx.notify();
            }
            AppAction::Devtools => {
                self.sidebar_section = SidebarSection::Devtools;
                cx.notify();
            }
            AppAction::About => {
                self.about_open = !self.about_open;
                cx.notify();
            }
            AppAction::Quit => cx.quit(),
        }
    }

    /// Handler keyboard akar jendela: palette terbuka =
    /// navigasi palette; selain itu chord -> aksi keybinding.
    #[allow(clippy::too_many_lines)]
    fn on_root_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        if self.palette_open {
            match event.keystroke.key.as_str() {
                "escape" => {
                    self.palette_open = false;
                    cx.notify();
                }
                "down" => {
                    self.palette_selected = self.palette_selected.saturating_add(1);
                    cx.notify();
                }
                "up" => {
                    self.palette_selected = self.palette_selected.saturating_sub(1);
                    cx.notify();
                }
                "backspace" => {
                    self.palette_query.pop();
                    self.palette_selected = 0;
                    cx.notify();
                }
                "enter" => {
                    let items = search_palette(&self.palette_items(cx), &self.palette_query, 12);
                    if let Some(item) = items
                        .get(self.palette_selected.min(items.len().saturating_sub(1)))
                        .cloned()
                    {
                        self.execute_palette_item(item, window, cx);
                    }
                }
                _ => {
                    if !modifiers.control && !modifiers.platform {
                        if let Some(text) = &event.keystroke.key_char {
                            self.palette_query.push_str(text);
                            self.palette_selected = 0;
                            cx.notify();
                        }
                    }
                }
            }
            cx.stop_propagation();
            return;
        }
        // D7: Ctrl+Shift+1..9 navigasi halaman/panel (registry).
        if modifiers.control && modifiers.shift && !modifiers.alt {
            if let Some(digit) = event
                .keystroke
                .key
                .chars()
                .next()
                .filter(char::is_ascii_digit)
            {
                if let Some(mode) = SidebarSection::from_shortcut(digit) {
                    self.navigate(mode, cx);
                    cx.stop_propagation();
                    return;
                }
            }
        }
        // F6: siklus fokus editor -> collections -> response
        // -> history (urutan Tab antar panel, putaran poles A).
        if event.keystroke.key == "f6" {
            self.focus_cycle = (self.focus_cycle + 1) % 4;
            let handle = match self.focus_cycle {
                0 => self
                    .tabs
                    .get(self.active_tab)
                    .map(|tab| tab.editor.read(cx).focus_handle()),
                1 => Some(self.collections.read(cx).focus_handle()),
                2 => self
                    .tabs
                    .get(self.active_tab)
                    .map(|tab| tab.response.read(cx).focus_handle()),
                _ => Some(self.history.read(cx).focus_handle()),
            };
            if let Some(handle) = handle {
                window.focus(&handle, cx);
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // Esc menutup dialog/panel teratas (putaran poles A).
        if event.keystroke.key == "escape" && !modifiers.control && !modifiers.platform {
            if self.env_menu_open {
                self.env_menu_open = false;
            } else if self.style_menu_open {
                self.style_menu_open = false;
            } else if self.about_open {
                self.about_open = false;
            } else if self.changelog_open {
                self.changelog_open = false;
            } else if self.notifications_open {
                self.notifications_open = false;
            } else if self.terminal_open {
                self.terminal_open = false;
            } else if self.settings_open {
                self.settings_open = false;
            } else if self.active_setting.is_some() {
                self.active_setting = None;
            } else {
                return;
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // Field settings/terminal yang aktif ditangani
        // on_settings_key; chord modifier tetap global.
        let Some(chord) = chord_from_parts(
            modifiers.control,
            modifiers.platform,
            modifiers.alt,
            modifiers.shift,
            &event.keystroke.key,
        ) else {
            return;
        };
        if !chord.contains('+') {
            return;
        }
        let bindings = effective_keybindings(&self.settings.keybindings);
        if let Some(action) = action_for_chord(&bindings, &chord) {
            self.execute_action(action, window, cx);
            cx.stop_propagation();
        }
    }

    fn save_example(&mut self, index: usize, name: String, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let Some(response) = tab.last_response.clone() else {
            self.status_left = "belum ada response untuk disimpan".into();
            cx.notify();
            return;
        };
        let example = ResponseExample::from_response(name, &response, nyawit_core::now_timestamp());
        let editor = tab.editor.clone();
        editor.update(cx, |editor, cx| editor.add_example(example, cx));
        let request = editor.read(cx).build_request();
        let examples = request.examples.clone();
        let view = tab.response.clone();
        view.update(cx, |view, cx| view.set_examples(examples, cx));
        // Persist ke collection konteks bila request ada di sana,
        // selain itu ke collection Tersimpan (jalur save biasa).
        let persisted = self.persist_request_examples(&request);
        self.status_left = if persisted {
            "example tersimpan ke collection".into()
        } else {
            "example tersimpan di tab (Ctrl+S untuk persist)".into()
        };
        self.persist_session(cx);
        cx.notify();
    }

    fn persist_request_examples(&mut self, request: &ApiRequest) -> bool {
        let Some(storage) = &self.container.storage else {
            return false;
        };
        let Ok(mut collections) = storage.load_collections() else {
            return false;
        };
        for collection in &mut collections {
            if let Some(existing) = collection
                .requests
                .iter_mut()
                .find(|candidate| candidate.name == request.name)
            {
                existing.examples.clone_from(&request.examples);
                let _ = storage.save_collection(collection);
                self.collection_context = Some(collection.clone());
                return true;
            }
        }
        false
    }

    fn download_response(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let Some(response) = tab.last_response.clone() else {
            self.status_left = "belum ada response untuk didownload".into();
            cx.notify();
            return;
        };
        let result = (|| -> Result<String, String> {
            let storage = self
                .container
                .storage
                .as_ref()
                .ok_or("storage tidak tersedia")?;
            let dir = storage.root().join("exports");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let extension = if response.is_json() { "json" } else { "txt" };
            let path = dir.join(format!("response-{}.{extension}", response.status));
            std::fs::write(&path, &response.body).map_err(|e| e.to_string())?;
            Ok(path.display().to_string())
        })();
        self.status_left = match result {
            Ok(path) => format!("response ditulis ke {path}").into(),
            Err(error) => format!("download gagal: {error}").into(),
        };
        cx.notify();
    }

    /// Jalankan runner GUI di thread latar: hasil live + timeline
    /// dijembatani per request, stop lewat `AtomicBool`.
    #[allow(clippy::too_many_lines)]
    fn start_runner(&mut self, config: &domain::RunnerConfig, cx: &mut Context<Self>) {
        self.runner_running = true;
        let collections = self
            .container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let Some(collection) = collections
            .into_iter()
            .find(|collection| collection.name == config.collection_name)
        else {
            self.status_left = "collection runner tidak ditemukan".into();
            cx.notify();
            return;
        };
        let data_rows = if config.data_file.trim().is_empty() {
            Vec::new()
        } else {
            match std::fs::read_to_string(config.data_file.trim())
                .map_err(|e| e.to_string())
                .and_then(|text| {
                    domain::parse_data_file(
                        &text,
                        config.data_file.to_ascii_lowercase().ends_with(".json"),
                    )
                }) {
                Ok(rows) => rows,
                Err(error) => {
                    self.status_left = format!("data file gagal: {error}").into();
                    cx.notify();
                    return;
                }
            }
        };
        let plan = domain::plan_runs(&collection, config, &data_rows);
        if plan.is_empty() {
            self.status_left = "runner: tidak ada request terpilih".into();
            cx.notify();
            return;
        }
        self.runner_stop.store(false, Ordering::Relaxed);
        let stop = self.runner_stop.clone();
        let runner = self.container.scripted_runner.clone();
        let settings = collection.effective_settings(&self.settings);
        let workspace_vars = self.workspace_variables();
        let env = self.active_environment();
        let config = config.clone();
        let prompt_values: BTreeMap<String, String> = settings
            .prompt_variables
            .iter()
            .map(|var| (var.name.clone(), var.value.clone()))
            .collect();
        let view = self.runner.clone();
        view.update(cx, |view, cx| {
            view.clear_results(cx);
            view.set_running(true, cx);
        });
        self.session.push_recent(&collection.name);
        self.status_left = format!("runner {}: {} langkah", collection.name, plan.len()).into();
        cx.notify();

        let (sender, receiver) = std::sync::mpsc::channel::<RunnerBridge>();
        let started = std::time::Instant::now();
        std::thread::spawn(move || {
            let mut state = runner.initial_state_with_workspace(
                &settings,
                &env,
                Some(&collection),
                "",
                &workspace_vars,
            );
            let prompt: PromptFn = Rc::new(move |name| prompt_values.get(name).cloned());
            let report = runner.run_plan(
                &collection,
                &config,
                &plan,
                &settings,
                &mut state,
                &prompt,
                &stop,
                |result, planned| {
                    let status = result
                        .response
                        .as_ref()
                        .map_or_else(|| "-".to_string(), |r| r.status.to_string());
                    let verdict = if result.skipped {
                        "DILEWATI"
                    } else if result.all_passed() {
                        "LULUS"
                    } else {
                        "GAGAL"
                    };
                    let _ = sender.send(RunnerBridge::Line(
                        format!(
                            "[{}] iterasi {} {} {} -> {} (test {}/{})",
                            verdict,
                            planned.iteration + 1,
                            result.request.method,
                            result.request.name,
                            status,
                            result.tests.iter().filter(|t| t.passed).count(),
                            result.tests.len()
                        ),
                        TimelineEntry {
                            label: result.request.name.clone(),
                            detail: format!("{verdict} status {status}"),
                            at_ms: started.elapsed().as_millis(),
                        },
                    ));
                },
            );
            let _ = sender.send(RunnerBridge::Done(report.summary_line()));
        });
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            let mut done = false;
            let mut lines = Vec::new();
            loop {
                match receiver.try_recv() {
                    Ok(RunnerBridge::Line(line, entry)) => lines.push((line, entry)),
                    Ok(RunnerBridge::Done(summary)) => {
                        lines.push((
                            summary,
                            TimelineEntry {
                                label: "runner selesai".to_string(),
                                detail: String::new(),
                                at_ms: started.elapsed().as_millis(),
                            },
                        ));
                        done = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        done = true;
                        break;
                    }
                }
            }
            entity.update(cx, |this, cx| {
                let view = this.runner.clone();
                for (line, entry) in lines {
                    let line_clone = line.clone();
                    view.update(cx, |view, cx| {
                        view.append_result(line_clone, cx);
                        view.append_timeline(entry, cx);
                    });
                    this.status_left = line.into();
                }
                if done {
                    this.runner_running = false;
                    view.update(cx, |view, cx| view.set_running(false, cx));
                    this.refresh_history(cx);
                }
                cx.notify();
            });
            if done {
                break;
            }
        })
        .detach();
    }

    /// Simpan semua tab ke collection Tersimpan + sesi.
    fn save_all_tabs(&mut self, cx: &mut Context<Self>) {
        let requests: Vec<ApiRequest> = self
            .tabs
            .iter()
            .map(|tab| tab.editor.read(cx).build_request())
            .collect();
        let count = requests.len();
        for request in &requests {
            self.save_request(request, cx);
        }
        self.persist_session(cx);
        self.status_left = format!("{count} tab tersimpan (save all)").into();
        cx.notify();
    }

    fn reopen_closed_tab(&mut self, cx: &mut Context<Self>) {
        match self.session.reopen_closed() {
            Some(request) => {
                self.add_tab(cx);
                self.active_tab = self.tabs.len() - 1;
                self.load_into_active_tab(&request, cx);
                self.persist_session(cx);
                self.status_left = format!("tab {} dibuka lagi", request.name).into();
            }
            None => {
                self.status_left = "tidak ada tab tertutup".into();
            }
        }
        cx.notify();
    }

    fn refresh_collections(&mut self, cx: &mut Context<Self>) {
        let collections = self
            .container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let view = self.collections.clone();
        let runner_view = self.runner.clone();
        view.update(cx, |view, cx| view.set_collections(collections.clone(), cx));
        runner_view.update(cx, |view, cx| view.set_collections(collections.clone(), cx));
        let mock_view = self.mock.clone();
        mock_view.update(cx, |view, cx| view.set_collections(collections, cx));
    }

    fn refresh_environments(&mut self, cx: &mut Context<Self>) {
        let envs = self
            .container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let active = self.settings.active_environment.clone();
        let view = self.environments.clone();
        view.update(cx, |view, cx| view.set_environments(envs, active, cx));
    }

    fn refresh_history(&mut self, cx: &mut Context<Self>) {
        let entries = self
            .container
            .manage_history
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let view = self.history.clone();
        view.update(cx, |view, cx| view.set_entries(entries, cx));
    }

    fn refresh_cookies(&mut self, cx: &mut Context<Self>) {
        let jar = self
            .container
            .manage_cookies
            .as_ref()
            .and_then(|uc| uc.load().ok())
            .unwrap_or_default();
        let view = self.cookies.clone();
        view.update(cx, |view, cx| view.set_jar(jar, cx));
    }

    fn setting_text_mut(&mut self, field: SettingField) -> &mut String {
        match field {
            SettingField::ProxyUrl => &mut self.proxy_url_text,
            SettingField::ProxyBypass => &mut self.proxy_bypass_text,
            SettingField::ProxyPac => &mut self.proxy_pac_text,
            SettingField::DotEnv => &mut self.dotenv_text,
            SettingField::CustomCa => &mut self.custom_ca_text,
            SettingField::ClientCerts => &mut self.client_certs_text,
            SettingField::GlobalVars => &mut self.global_vars_text,
            SettingField::PromptVars => &mut self.prompt_vars_text,
            SettingField::Keybindings => &mut self.keybindings_text,
            SettingField::AiEndpoint => &mut self.ai_endpoint_text,
            SettingField::AiModel => &mut self.ai_model_text,
            SettingField::AiApiKey => &mut self.ai_api_key_text,
            SettingField::AiChat => &mut self.ai_input,
            SettingField::WorkspaceName => &mut self.workspace_name_text,
            SettingField::WorkspaceDocs => &mut self.workspace_docs_text,
            SettingField::WorkspaceVars => &mut self.workspace_vars_text,
            SettingField::SpecSource => &mut self.spec_source_text,
            SettingField::TerminalInput => &mut self.terminal_input,
        }
    }

    fn on_settings_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = self.active_setting else {
            return;
        };
        if (event.keystroke.modifiers.control || event.keystroke.modifiers.platform)
            && event.keystroke.key == "v"
        {
            if let Some(pasted) = cx.read_from_clipboard().and_then(|item| item.text()) {
                self.setting_text_mut(field).push_str(&pasted);
            }
            cx.notify();
            return;
        }
        match event.keystroke.key.as_str() {
            "backspace" => {
                self.setting_text_mut(field).pop();
            }
            "enter" => {
                if field == SettingField::TerminalInput {
                    self.run_terminal(cx);
                } else if field == SettingField::AiChat {
                    self.ai_send("chat", cx);
                } else if field == SettingField::WorkspaceName {
                    self.create_workspace(cx);
                } else if field == SettingField::SpecSource {
                    self.view_spec_source(cx);
                } else if matches!(
                    field,
                    SettingField::ClientCerts
                        | SettingField::GlobalVars
                        | SettingField::PromptVars
                        | SettingField::Keybindings
                        | SettingField::WorkspaceDocs
                        | SettingField::WorkspaceVars
                        | SettingField::DotEnv
                ) {
                    self.setting_text_mut(field).push('\n');
                } else {
                    self.apply_settings_texts();
                }
            }
            "escape" => self.active_setting = None,
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    if !event.keystroke.modifiers.control && !event.keystroke.modifiers.platform {
                        self.setting_text_mut(field).push_str(text);
                    }
                }
            }
        }
        cx.notify();
    }

    /// Terapkan field teks settings (proxy/CA/client cert) + simpan.
    fn apply_settings_texts(&mut self) {
        self.settings.proxy_url = self.proxy_url_text.trim().to_string();
        self.settings.proxy_bypass = self.proxy_bypass_text.trim().to_string();
        self.settings.proxy_pac_url = self.proxy_pac_text.trim().to_string();
        self.settings.custom_ca_path = self.custom_ca_text.trim().to_string();
        self.settings.client_certs = self
            .client_certs_text
            .lines()
            .filter_map(|line| {
                let (host, rest) = line.trim().split_once('=')?;
                if host.trim().is_empty() || rest.trim().is_empty() {
                    return None;
                }
                let (path, passphrase) = match rest.split_once('|') {
                    Some((path, passphrase)) => (path.trim(), passphrase.trim()),
                    None => (rest.trim(), ""),
                };
                Some(ClientCert {
                    host: host.trim().to_string(),
                    cert_path: path.to_string(),
                    passphrase: passphrase.to_string(),
                })
            })
            .collect();
        let parse_variables = |text: &str| -> Vec<Variable> {
            text.lines()
                .filter_map(|line| {
                    let (key, value) = line.trim().split_once('=')?;
                    let (secret, key) = match key.trim().strip_prefix('!') {
                        Some(stripped) => (true, stripped.trim()),
                        None => (false, key.trim()),
                    };
                    if key.is_empty() {
                        return None;
                    }
                    Some(Variable {
                        name: key.to_string(),
                        value: value.trim().to_string(),
                        secret,
                        enabled: true,
                    })
                })
                .collect()
        };
        self.settings.global_variables = parse_variables(&self.global_vars_text);
        self.settings.prompt_variables = parse_variables(&self.prompt_vars_text);
        self.settings.ai_endpoint = self.ai_endpoint_text.trim().to_string();
        self.settings.ai_model = self.ai_model_text.trim().to_string();
        self.settings.ai_api_key = self.ai_api_key_text.trim().to_string();
        match parse_keybindings_text(&self.keybindings_text) {
            Ok(bindings) => {
                // Simpan hanya yang beda dari bawaan.
                let defaults = domain::default_keybindings();
                self.settings.keybindings = bindings
                    .into_iter()
                    .filter(|binding| {
                        !defaults.iter().any(|default| {
                            default.action == binding.action && default.chord == binding.chord
                        })
                    })
                    .collect();
                let conflicts =
                    keybinding_conflicts(&effective_keybindings(&self.settings.keybindings));
                if !conflicts.is_empty() {
                    self.status_left =
                        format!("peringatan konflik keybinding: {}", conflicts.join(", ")).into();
                }
            }
            Err(error) => {
                self.status_left = format!("keybinding tidak valid: {error}").into();
            }
        }
        self.persist_settings();
        self.status_left = "settings tersimpan".into();
    }

    /// Ganti style tema live: shell + semua fitur (termasuk tab)
    /// menerima tema baru, pilihan tersimpan ke settings.yaml.
    fn apply_style(&mut self, id: StyleId, cx: &mut Context<Self>) {
        self.settings.theme_style = theme_style_of(id);
        self.theme =
            Theme::for_style(id).with_scale(self.settings.font_size, self.settings.zoom_percent);
        let theme = self.theme;
        self.collections
            .update(cx, |view, cx| view.set_theme(theme, cx));
        self.runner.update(cx, |view, cx| view.set_theme(theme, cx));
        self.mock.update(cx, |view, cx| view.set_theme(theme, cx));
        self.git.update(cx, |view, cx| view.set_theme(theme, cx));
        self.environments
            .update(cx, |view, cx| view.set_theme(theme, cx));
        self.history
            .update(cx, |view, cx| view.set_theme(theme, cx));
        self.cookies
            .update(cx, |view, cx| view.set_theme(theme, cx));
        for tab in &self.tabs {
            tab.editor.update(cx, |view, cx| view.set_theme(theme, cx));
            tab.response
                .update(cx, |view, cx| view.set_theme(theme, cx));
            tab.websocket
                .update(cx, |view, cx| view.set_theme(theme, cx));
            tab.grpc.update(cx, |view, cx| view.set_theme(theme, cx));
        }
        self.persist_settings();
        self.status_left = format!("style tema: {}", id.label()).into();
        cx.notify();
    }

    fn persist_settings(&self) {
        if let Some(uc) = &self.container.manage_settings {
            let _ = uc.execute_save(&self.settings);
        }
    }

    /// Hubungkan sesi WebSocket tab: thread latar menjalankan
    /// runtime tokio + sesi core, log dijembatani ke GPUI.
    #[allow(clippy::too_many_lines)]
    /// Settings efektif: proxy/certs/CA collection konteks
    /// menimpa global (dipakai HTTP/WS/gRPC/runner).
    fn effective_settings(&self) -> Settings {
        self.collection_context.as_ref().map_or_else(
            || self.settings.clone(),
            |collection| collection.effective_settings(&self.settings),
        )
    }

    /// Pemilih file native GPUI (`prompt_for_paths`, dialog OS —
    /// setara rfd tanpa dependensi tambahan). Hasil pertama
    /// diteruskan ke `apply`.
    fn pick_path(
        directories: bool,
        prompt: &'static str,
        cx: &mut Context<Self>,
        apply: impl FnOnce(&mut Self, String, &mut Context<Self>) + 'static,
    ) {
        let receiver = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let picked = receiver.await;
            let () = entity.update(cx, |this, cx| match picked {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        apply(this, path.display().to_string(), cx);
                    }
                }
                Ok(Ok(None)) => {
                    this.status_left = "pemilihan file dibatalkan".into();
                    cx.notify();
                }
                Ok(Err(error)) => {
                    this.status_left = format!("pemilih file gagal: {error}").into();
                    cx.notify();
                }
                Err(_) => {}
            });
        })
        .detach();
    }

    fn pick_import_file(cx: &mut Context<Self>) {
        Self::pick_path(true, "Import collection", cx, |this, path, cx| {
            this.import_collection(&path, cx);
        });
    }

    fn pick_body_file(index: usize, cx: &mut Context<Self>) {
        Self::pick_path(false, "Pilih file upload", cx, move |this, path, cx| {
            if let Some(tab) = this.tabs.get(index) {
                let editor = tab.editor.clone();
                editor.update(cx, |view, cx| view.set_body_file_path(path, cx));
            }
            cx.notify();
        });
    }

    fn pick_proto_file(index: usize, cx: &mut Context<Self>) {
        Self::pick_path(false, "Pilih file .proto", cx, move |this, path, cx| {
            if let Some(tab) = this.tabs.get(index) {
                let grpc = tab.grpc.clone();
                grpc.update(cx, |view, cx| view.set_proto_path(path, cx));
            }
            cx.notify();
        });
    }

    /// Pilih file CA kustom / sertifikat klien dari Preferences.
    fn pick_cert_file(ca: bool, cx: &mut Context<Self>) {
        Self::pick_path(false, "Pilih file sertifikat", cx, move |this, path, cx| {
            if ca {
                this.custom_ca_text = path;
            } else if this.client_certs_text.trim().is_empty() {
                this.client_certs_text = format!("*={path}");
            } else {
                this.client_certs_text.push_str("\n*=");
                this.client_certs_text.push_str(&path);
            }
            this.apply_settings_texts();
            cx.notify();
        });
    }

    /// Simpan editor .env ke folder data + muat ulang variabel.
    fn save_dotenv(&mut self, cx: &mut Context<Self>) {
        let document = domain::DotEnvDocument::parse(&self.dotenv_text);
        let problems = document.problems();
        let Some(storage) = &self.container.storage else {
            self.status_left = "storage tidak tersedia untuk .env".into();
            cx.notify();
            return;
        };
        match std::fs::write(storage.dotenv_path(), document.render()) {
            Ok(()) => {
                self.dotenv_text = document.render();
                self.apply_dotenv(cx);
                self.status_left = if problems.is_empty() {
                    format!(".env tersimpan ({} variabel)", document.entries().len()).into()
                } else {
                    format!(".env tersimpan; peringatan: {}", problems.join("; ")).into()
                };
            }
            Err(error) => {
                self.status_left = format!("gagal menulis .env: {error}").into();
            }
        }
        cx.notify();
    }

    /// Terapkan ulang skala teks tema (zoom/font) ke semua fitur.
    fn refresh_theme_scale(&mut self, cx: &mut Context<Self>) {
        let id = self.theme.style_id;
        self.theme =
            Theme::for_style(id).with_scale(self.settings.font_size, self.settings.zoom_percent);
        let theme = self.theme;
        self.collections
            .update(cx, |view, cx| view.set_theme(theme, cx));
        self.runner.update(cx, |view, cx| view.set_theme(theme, cx));
        self.mock.update(cx, |view, cx| view.set_theme(theme, cx));
        self.git.update(cx, |view, cx| view.set_theme(theme, cx));
        self.environments
            .update(cx, |view, cx| view.set_theme(theme, cx));
        self.history
            .update(cx, |view, cx| view.set_theme(theme, cx));
        self.cookies
            .update(cx, |view, cx| view.set_theme(theme, cx));
        for tab in &self.tabs {
            tab.editor.update(cx, |view, cx| view.set_theme(theme, cx));
            tab.response
                .update(cx, |view, cx| view.set_theme(theme, cx));
            tab.websocket
                .update(cx, |view, cx| view.set_theme(theme, cx));
            tab.grpc.update(cx, |view, cx| view.set_theme(theme, cx));
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)]
    fn connect_websocket(&mut self, index: usize, config: WsConfig, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        if let Some(handle) = tab.ws_handle.take() {
            handle.close();
        }
        let websocket = tab.websocket.clone();
        websocket.update(cx, |view, cx| view.set_state(WsState::Connecting, cx));
        self.status_left = format!("menghubungkan WebSocket {}...", config.url).into();
        cx.notify();

        let (bridge_tx, bridge_rx) = std::sync::mpsc::channel::<WsBridge>();
        let websocket_transport = self.container.websocket_transport;
        let settings = self.effective_settings();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().expect("runtime tokio");
            runtime.block_on(async move {
                match websocket_transport.connect(&config, &settings).await {
                    Ok((handle, mut log_rx)) => {
                        if bridge_tx.send(WsBridge::Connected(handle)).is_err() {
                            return;
                        }
                        while let Some(entry) = log_rx.recv().await {
                            if bridge_tx.send(WsBridge::Log(entry)).is_err() {
                                return;
                            }
                        }
                        let _ = bridge_tx.send(WsBridge::Ended);
                    }
                    Err(error) => {
                        let _ = bridge_tx.send(WsBridge::Error(error.to_string()));
                    }
                }
            });
        });

        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| loop {
            let mut ended = false;
            loop {
                match bridge_rx.try_recv() {
                    Ok(WsBridge::Connected(handle)) => {
                        let websocket = websocket.clone();
                        entity.update(cx, |this, cx| {
                            if let Some(tab) = this
                                .tabs
                                .iter_mut()
                                .find(|tab| tab.websocket.entity_id() == websocket.entity_id())
                            {
                                tab.ws_handle = Some(handle);
                            }
                            websocket.update(cx, |view, cx| {
                                view.set_state(WsState::Connected, cx);
                            });
                            this.status_left = "WebSocket terhubung".into();
                            cx.notify();
                        });
                    }
                    Ok(WsBridge::Log(entry)) => {
                        let websocket = websocket.clone();
                        entity.update(cx, |_, cx| {
                            websocket.update(cx, |view, cx| view.push_log(entry, cx));
                        });
                    }
                    Ok(WsBridge::Error(error)) => {
                        let websocket = websocket.clone();
                        entity.update(cx, |this, cx| {
                            websocket.update(cx, |view, cx| {
                                view.push_log(WsLogEntry::system(error.clone()), cx);
                                view.set_state(
                                    WsState::Error {
                                        message: error.clone(),
                                    },
                                    cx,
                                );
                            });
                            this.status_left = format!("WebSocket gagal: {error}").into();
                            cx.notify();
                        });
                        ended = true;
                    }
                    Ok(WsBridge::Ended) => {
                        let websocket = websocket.clone();
                        entity.update(cx, |this, cx| {
                            if let Some(tab) = this
                                .tabs
                                .iter_mut()
                                .find(|tab| tab.websocket.entity_id() == websocket.entity_id())
                            {
                                tab.ws_handle = None;
                            }
                            websocket.update(cx, |view, cx| {
                                view.set_state(WsState::Closed, cx);
                            });
                            cx.notify();
                        });
                        ended = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        ended = true;
                        break;
                    }
                }
            }
            if ended {
                break;
            }
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
        })
        .detach();
    }

    /// Mulai stream SSE memakai request editor tab aktif.
    fn start_sse(&mut self, index: usize, cx: &mut Context<Self>) {
        let environment = self.active_environment();
        let collection_auth = self.collection_auth.clone();
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        if tab.sse_stop.is_some() {
            return;
        }
        let request = tab.editor.read(cx).build_request();
        let prepared =
            usecases::prepare_collection_request(&request, &environment, Some(&collection_auth));
        let settings = self.settings.clone();
        let stop = Arc::new(AtomicBool::new(false));
        tab.sse_stop = Some(stop.clone());
        let response = tab.response.clone();
        response.update(cx, |view, cx| {
            view.clear_stream(cx);
            view.set_streaming(true, cx);
            view.append_stream_line(format!("stream SSE {}", prepared.url), cx);
        });
        self.status_left = "stream SSE berjalan".into();
        cx.notify();

        let (bridge_tx, bridge_rx) = std::sync::mpsc::channel::<SseBridge>();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().expect("runtime tokio");
            let result = runtime.block_on(nyawit_core::stream_sse_cancellable(
                &prepared,
                &settings,
                None,
                Some(stop),
                |event| {
                    let _ = bridge_tx.send(SseBridge::Line(event.render()));
                },
            ));
            let _ = bridge_tx.send(SseBridge::Done(result));
        });

        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| loop {
            let mut ended = false;
            loop {
                match bridge_rx.try_recv() {
                    Ok(SseBridge::Line(line)) => {
                        let response = response.clone();
                        entity.update(cx, |_, cx| {
                            response.update(cx, |view, cx| {
                                view.append_stream_line(line, cx);
                            });
                        });
                    }
                    Ok(SseBridge::Done(result)) => {
                        let response = response.clone();
                        entity.update(cx, |this, cx| {
                            if let Some(tab) = this
                                .tabs
                                .iter_mut()
                                .find(|tab| tab.response.entity_id() == response.entity_id())
                            {
                                tab.sse_stop = None;
                            }
                            response.update(cx, |view, cx| {
                                view.set_streaming(false, cx);
                                match &result {
                                    Ok(count) => view.append_stream_line(
                                        format!("stream selesai ({count} event)"),
                                        cx,
                                    ),
                                    Err(error) => {
                                        view.append_stream_line(format!("error: {error}"), cx);
                                    }
                                }
                            });
                            this.status_left = "stream SSE selesai".into();
                            cx.notify();
                        });
                        ended = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        ended = true;
                        break;
                    }
                }
            }
            if ended {
                break;
            }
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
        })
        .detach();
    }

    fn stop_sse(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(index) {
            if let Some(stop) = tab.sse_stop.take() {
                stop.store(true, Ordering::Relaxed);
            }
            let response = tab.response.clone();
            response.update(cx, |view, cx| view.set_streaming(false, cx));
        }
        self.status_left = "stream SSE dihentikan".into();
        cx.notify();
    }

    /// Ambil introspection GraphQL untuk editor tab.
    fn graphql_introspect(
        &mut self,
        editor: Entity<EditorView>,
        request: &ApiRequest,
        cx: &mut Context<Self>,
    ) {
        let prepared = usecases::prepare_collection_request(
            request,
            &self.active_environment(),
            Some(&self.collection_auth),
        );
        let settings = self.settings.clone();
        self.status_left = "mengambil introspection GraphQL...".into();
        cx.notify();
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Runtime::new().expect("runtime tokio");
                    runtime.block_on(nyawit_core::graphql_introspect(&prepared, &settings))
                })
                .await;
            entity.update(cx, |this, cx| {
                match result {
                    Ok(schema) => {
                        this.status_left = "skema GraphQL dimuat".into();
                        editor.update(cx, |editor, cx| {
                            editor.set_graphql_schema(schema, cx);
                        });
                    }
                    Err(error) => {
                        this.status_left = format!("introspection gagal: {error}").into();
                        editor.update(cx, |editor, cx| {
                            editor.set_graphql_status(format!("gagal: {error}"), cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Panggil gRPC atau daftar method dari panel tab.
    #[allow(clippy::too_many_lines)]
    fn grpc_call(
        &mut self,
        index: usize,
        config: &GrpcCallConfig,
        list_only: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let grpc_view = tab.grpc.clone();
        let mut config = config.clone();
        // Environment + inherit auth untuk metadata/auth panel.
        let mut probe = ApiRequest::new("grpc", domain::models::Method::Post, config.url.clone());
        probe.headers.clone_from(&config.metadata);
        probe.auth = config.auth.clone();
        let prepared = usecases::prepare_collection_request(
            &probe,
            &self.active_environment(),
            Some(&self.collection_auth),
        );
        config.url = prepared.url;
        config.metadata = prepared.headers;
        config.auth = prepared.auth;
        grpc_view.update(cx, |view, cx| {
            view.set_status(
                if list_only {
                    "memuat skema gRPC...".to_string()
                } else {
                    "memanggil gRPC...".to_string()
                },
                cx,
            );
        });
        self.status_left = "gRPC berjalan...".into();
        cx.notify();
        let grpc_transport = self.container.grpc_transport;
        let settings = self.effective_settings();

        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Runtime::new().expect("runtime tokio");
                    runtime.block_on(async move {
                        let timeout = Duration::from_secs(30);
                        let schema = if config.use_reflection {
                            let symbol = if config.method.is_empty() {
                                None
                            } else {
                                config
                                    .method
                                    .rsplit_once('/')
                                    .map(|(service, _)| service.to_string())
                            };
                            nyawit_core::grpc::grpc_reflection_schema(
                                &config.url,
                                symbol.as_deref(),
                                &config.metadata,
                                &config.auth,
                                timeout,
                                &settings,
                            )
                            .await?
                        } else {
                            if config.proto_path.is_empty() {
                                return Err("isi file .proto atau aktifkan reflection".to_string());
                            }
                            nyawit_core::grpc::GrpcSchema::from_proto_file(std::path::Path::new(
                                &config.proto_path,
                            ))?
                        };
                        let methods = schema
                            .methods()
                            .iter()
                            .map(nyawit_core::grpc::GrpcMethodInfo::spec)
                            .collect::<Vec<_>>();
                        if list_only {
                            return Ok((methods, schema.summary_lines().join("\n")));
                        }
                        if config.method.is_empty() {
                            return Err(
                                "method kosong — tekan Daftar method lalu klik method".to_string()
                            );
                        }
                        let inputs: Vec<serde_json::Value> = if config.data_text.trim().is_empty() {
                            vec![serde_json::json!({})]
                        } else {
                            let parsed: serde_json::Value = serde_json::from_str(&config.data_text)
                                .map_err(|error| format!("data bukan JSON valid: {error}"))?;
                            match parsed {
                                serde_json::Value::Array(items) => items,
                                other => vec![other],
                            }
                        };
                        match grpc_transport
                            .call(
                                &config.url,
                                &schema,
                                &config.method,
                                &inputs,
                                &config.metadata,
                                &config.auth,
                                timeout,
                                &settings,
                            )
                            .await
                        {
                            Ok(result) => {
                                use std::fmt::Write as _;
                                let mut text = String::new();
                                for header in &result.metadata {
                                    let _ = writeln!(
                                        text,
                                        "metadata {}: {}",
                                        header.name, header.value
                                    );
                                }
                                for message in &result.messages {
                                    text.push_str(
                                        &serde_json::to_string_pretty(message)
                                            .unwrap_or_else(|_| message.to_string()),
                                    );
                                    text.push('\n');
                                }
                                for header in &result.trailers {
                                    let _ =
                                        writeln!(text, "trailer {}: {}", header.name, header.value);
                                }
                                Ok((methods, text))
                            }
                            Err(error) => Err(error.to_string()),
                        }
                    })
                })
                .await;
            entity.update(cx, |this, cx| {
                match result {
                    Ok((methods, text)) => {
                        this.status_left = "gRPC selesai".into();
                        grpc_view.update(cx, |view, cx| {
                            view.set_methods(methods, cx);
                            view.set_result(text, cx);
                            view.set_status("selesai".to_string(), cx);
                        });
                    }
                    Err(error) => {
                        this.status_left = format!("gRPC gagal: {error}").into();
                        grpc_view.update(cx, |view, cx| {
                            view.set_result(error.clone(), cx);
                            view.set_status("gagal".to_string(), cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Lebar viewport < 1100: drawer sidebar otomatis ciut
    /// (rail saja) supaya panel utama tetap lega di 1024px.
    fn sidebar_collapsed(&self) -> bool {
        self.sidebar_pref.unwrap_or(self.viewport.0 < 1100.)
    }

    /// Jendela sempit: aksi tab bar jadi icon-only + tooltip,
    /// padding konten lebih rapat.
    fn compact(&self) -> bool {
        self.viewport.0 < 1280.
    }

    /// Lebar drawer efektif: pilihan pengguna dibatasi proporsi
    /// viewport (maks 38%, 220..420) agar tak menelan layar kecil.
    fn drawer_width(&self) -> f32 {
        let cap = (self.viewport.0 * 0.38).clamp(220., 420.);
        f32::from(self.settings.sidebar_width).clamp(220., cap)
    }

    /// Tinggi panel response efektif dibatasi 60% viewport.
    fn response_height(&self) -> f32 {
        let cap = (self.viewport.1 * 0.6).clamp(160., 720.);
        f32::from(self.settings.response_height).clamp(140., cap)
    }

    /// Bungkus panel overlay: `deferred` + `anchored` (absolute,
    /// snap ke tepi jendela) di atas scrim selebar viewport.
    /// Membuka overlay tidak pernah menggeser layout di bawahnya;
    /// klik di scrim (luar panel) menutup lewat `on_close`,
    /// klik di panel berhenti propagasinya. Panel masuk dengan
    /// fade+geser halus (menghormati reduce-motion GPUI).
    #[allow(clippy::too_many_arguments)] // spesifikasi overlay shell
    fn overlay(
        &self,
        id: &'static str,
        modal: bool,
        align_end: bool,
        top: f32,
        panel: gpui::Div,
        on_close: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Deferred {
        let theme = self.theme;
        let (vw, vh) = self.viewport;
        let scrim = if modal {
            theme.scrim.opacity(0.45)
        } else {
            theme.scrim.opacity(0.)
        };
        let panel = panel
            .id((id, 1usize))
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .with_animation(
                (id, 2usize),
                Animation::new(Duration::from_millis(140)).with_easing(gpui::ease_out_quint()),
                |el, delta| el.opacity(0.3 + 0.7 * delta).mt(px((1. - delta) * 8.)),
            );
        let mut layer = div()
            .id((id, 3usize))
            .w(px(vw))
            .h(px(vh))
            .flex()
            .items_start()
            .pt(px(top))
            .px_4()
            .pb_4()
            .bg(scrim)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| on_close(this, cx)),
            )
            .child(panel);
        layer = if align_end {
            layer.justify_end()
        } else {
            layer.justify_center()
        };
        deferred(
            anchored()
                .anchor(Anchor::TopLeft)
                .position(point(px(0.), px(0.)))
                .snap_to_window()
                .child(layer),
        )
        .with_priority(10)
    }

    /// Pindah mode rail lewat registry (satu pintu navigasi).
    fn navigate(&mut self, mode: SidebarSection, cx: &mut Context<Self>) {
        self.sidebar_section = mode;
        self.status_left = format!("{} · Ctrl+Shift+1..9 pindah halaman", mode.info().label).into();
        cx.notify();
    }

    fn gate_enabled(&self, gate: BetaGate) -> bool {
        match gate {
            BetaGate::AiAssistant => self.settings.beta_ai_assistant,
            BetaGate::MockServer => self.settings.beta_mock_server,
        }
    }

    /// Halaman eksplisit saat gate beta mati (D3): tidak lagi
    /// diam-diam jatuh ke editor.
    fn render_beta_disabled(&self, route: Route, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let gate = route.gate().expect("halaman beta punya gate");
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .p_6()
            .child(icon(Icon::Plug, icon_size::LARGE, theme.text_muted))
            .child(
                div()
                    .text_lg()
                    .text_color(theme.on_surface)
                    .child(format!("{} — fitur nonaktif", route.label())),
            )
            .child(div().text_sm().text_color(theme.text_muted).child(format!(
                "Fitur beta ini sedang dimatikan. Aktifkan di {}.",
                gate.setting_label()
            )))
            .child(
                components::button(
                    &theme,
                    "beta-open-settings",
                    ButtonVariant::Tonal,
                    Some(Icon::Settings),
                    "Buka Preferences > Beta",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.pref_section = PrefSection::Beta;
                        this.settings_open = true;
                        cx.notify();
                    }),
                ),
            )
            .child(
                components::button(
                    &theme,
                    "beta-back-workbench",
                    ButtonVariant::Text,
                    Some(Icon::Folder),
                    "Kembali ke workbench",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.navigate(SidebarSection::All, cx)),
                ),
            )
    }

    #[allow(clippy::too_many_lines)]
    fn render_home(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let workspace = self.registry.active_workspace().clone();
        let collections = self
            .container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let envs = self
            .container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let mut panel = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key))
            .child(components::section_title(
                &theme,
                Icon::Layers,
                &format!("Workspace: {}", workspace.name),
            ))
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(SharedString::from(format!(
                        "{} collection · {} environment (workspace+global) · folder {}",
                        collections.len(),
                        envs.len(),
                        if workspace.dir.is_empty() {
                            "data akar".to_string()
                        } else {
                            workspace.dir.clone()
                        }
                    ))),
            );
        for block in domain::response_tools::markdown_blocks(&workspace.docs) {
            panel = panel.child(feature_collections::render_md_block(&theme, &block));
        }
        panel = panel
            .child(self.setting_field(
                cx,
                "workspace-docs",
                "Overview workspace (Markdown)",
                &self.workspace_docs_text.clone(),
                SettingField::WorkspaceDocs,
            ))
            .child(self.setting_field(
                cx,
                "workspace-vars",
                "Variabel workspace (kunci=nilai, !kunci = secret)",
                &self.workspace_vars_text.clone(),
                SettingField::WorkspaceVars,
            ))
            .child(
                components::button(
                    &theme,
                    "workspace-save-overview",
                    ButtonVariant::Filled,
                    Some(Icon::Save),
                    "Simpan overview + variabel",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.save_workspace_overview(cx)),
                ),
            )
            .child(components::section_title(
                &theme,
                Icon::Folder,
                "Collection di workspace ini (pindah ke workspace lain)",
            ));
        for (index, collection) in collections.iter().enumerate() {
            let mut row = div().flex().flex_wrap().items_center().gap_1().child(
                div()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(format!(
                        "{} ({} request)",
                        collection.name,
                        collection.requests.len()
                    ))),
            );
            for (target_index, target) in self.registry.workspaces.iter().enumerate() {
                if target.name == workspace.name {
                    continue;
                }
                let collection_name = collection.name.clone();
                let target_name = target.name.clone();
                row = row.child(
                    components::button(
                        &theme,
                        format!("move-{index}-{target_index}"),
                        ButtonVariant::Text,
                        Some(Icon::Export),
                        format!("→ {}", target.name),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.move_collection_workspace(&collection_name, &target_name, cx);
                        }),
                    ),
                );
            }
            panel = panel.child(row);
        }
        panel
    }

    #[allow(clippy::too_many_lines)]
    fn render_specs(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let collections = self
            .container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let mut panel = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key))
            .child(components::section_title(
                &theme,
                Icon::Globe,
                "API specs (OpenAPI)",
            ))
            .child(self.setting_field(
                cx,
                "spec-source",
                "Lihat spec dari file/URL (Enter)",
                &self.spec_source_text.clone(),
                SettingField::SpecSource,
            ))
            .child(
                components::button(
                    &theme,
                    "spec-view",
                    ButtonVariant::Outlined,
                    Some(Icon::Search),
                    "Lihat endpoint spec",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.view_spec_source(cx)),
                ),
            );
        for (index, collection) in collections.iter().enumerate() {
            let sync = collection.openapi.clone().unwrap_or_default();
            let name = collection.name.clone();
            let check_name = name.clone();
            let sync_name = name.clone();
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.text)
                            .child(SharedString::from(format!(
                                "{} — sumber: {} · {} endpoint tersimpan{}",
                                collection.name,
                                if sync.source.is_empty() {
                                    "(belum ada; isi openapi= di settings Lanjutan)"
                                } else {
                                    &sync.source
                                },
                                sync.endpoints.len(),
                                if sync.last_synced.is_empty() {
                                    String::new()
                                } else {
                                    format!(" · sync {}", sync.last_synced)
                                }
                            ))),
                    )
                    .child(
                        components::button(
                            &theme,
                            format!("spec-check-{index}"),
                            ButtonVariant::Text,
                            Some(Icon::Search),
                            "Cek update",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.openapi_check(&check_name, false, cx);
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            format!("spec-sync-{index}"),
                            ButtonVariant::Text,
                            Some(Icon::Refresh),
                            "Sinkron",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.openapi_check(&sync_name, true, cx);
                            }),
                        ),
                    ),
            );
            for endpoint in sync.endpoints.iter().take(20) {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(theme.text_muted)
                        .child(SharedString::from(format!("  {}", endpoint.label()))),
                );
            }
        }
        if !self.spec_lines.is_empty() {
            panel = panel.child(components::section_title(
                &theme,
                Icon::Code,
                "Hasil cek / viewer spec",
            ));
            for line in self.spec_lines.iter().take(60) {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(theme.text)
                        .child(SharedString::from(line.clone())),
                );
            }
        }
        panel
    }

    #[allow(clippy::too_many_lines)]
    fn render_ai(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut panel = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key))
            .child(components::section_title(
                &theme,
                Icon::Bolt,
                "Asisten AI (beta)",
            ))
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(SharedString::from(format!(
                        "Penyedia: {} · model {} · key {} (Preferences > AI untuk mengubah)",
                        if self.ai_endpoint_text.trim().is_empty() {
                            "(endpoint kosong)"
                        } else {
                            self.ai_endpoint_text.trim()
                        },
                        if self.ai_model_text.trim().is_empty() {
                            "(model kosong)"
                        } else {
                            self.ai_model_text.trim()
                        },
                        domain::mask_secret(&self.ai_api_key_text)
                    ))),
            );
        if self.ai_chat.is_empty() {
            panel = panel.child(components::empty_state(
                &theme,
                Icon::Bolt,
                "Belum ada percakapan AI",
                "Tanya AI, generate script, atau jelaskan script tab aktif.",
            ));
        }
        if self.ai_status.contains("berpikir") || self.ai_status.contains("menguji") {
            panel = panel.child(components::loading_state(&theme, &self.ai_status.clone()));
        } else if self.ai_status.contains("gagal") {
            panel = panel.child(
                components::error_banner(&theme, "ai-error-retry", &self.ai_status.clone(), true)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.ai_send("chat", cx)),
                    ),
            );
        }
        for message in self.ai_chat.iter().rev().take(12).rev() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(if message.role == domain::AiRole::User {
                        theme.primary
                    } else {
                        theme.text
                    })
                    .child(SharedString::from(format!(
                        "{}: {}",
                        if message.role == domain::AiRole::User {
                            "Kamu"
                        } else {
                            "AI"
                        },
                        message.content
                    ))),
            );
        }
        panel = panel
            .child(self.setting_field(
                cx,
                "ai-chat-input",
                "Tanya AI / prompt generate script (Enter = chat)",
                &self.ai_input.clone(),
                SettingField::AiChat,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(
                        components::button(
                            &theme,
                            "ai-chat-send",
                            ButtonVariant::Filled,
                            Some(Icon::Send),
                            "Chat",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.ai_send("chat", cx)),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ai-generate",
                            ButtonVariant::Tonal,
                            Some(Icon::Code),
                            "Generate script",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.ai_send("generate", cx)),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ai-explain",
                            ButtonVariant::Outlined,
                            Some(Icon::Search),
                            "Jelaskan script tab",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.ai_send("explain", cx)),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ai-fix",
                            ButtonVariant::Outlined,
                            Some(Icon::Check),
                            "Perbaiki script tab",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.ai_send("fix", cx)),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ai-apply",
                            ButtonVariant::Outlined,
                            Some(Icon::Save),
                            "Terapkan kode ke script",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.ai_apply_code(cx)),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ai-test-2",
                            ButtonVariant::Text,
                            Some(Icon::Plug),
                            "Tes koneksi",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.ai_test(cx)),
                        ),
                    ),
            );
        if !self.ai_status.is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(SharedString::from(self.ai_status.clone())),
            );
        }
        panel
    }

    fn render_devtools(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let frame_summary = if self.frame_ms.is_empty() {
            "frame: belum terukur".to_string()
        } else {
            let mut sorted = self.frame_ms.clone();
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let median = sorted[sorted.len() / 2];
            let max = sorted.last().copied().unwrap_or_default();
            format!(
                "frame render terakhir: median {median:.1} ms · maks {max:.1} ms ({} sampel)",
                sorted.len()
            )
        };
        let mut panel = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Terminal,
                "Devtools: console + performa",
            ))
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(frame_summary)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(format!(
                        "Monitor: {}",
                        self.monitor_text
                    ))),
            )
            .child(components::section_title(
                &theme,
                Icon::Clock,
                "Waktu kirim request",
            ));
        if self.send_timings.is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("(belum ada request terkirim sesi ini)"),
            );
        }
        for line in self.send_timings.iter().rev().take(15) {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(line.clone())),
            );
        }
        panel = panel
            .child(components::section_title(
                &theme,
                Icon::Code,
                "Console log aplikasi",
            ))
            .child(
                components::button(
                    &theme,
                    "devtools-clear-log",
                    ButtonVariant::Text,
                    Some(Icon::Trash),
                    "Bersihkan log",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.app_logs.clear();
                        cx.notify();
                    }),
                ),
            );
        for line in self.app_logs.iter().rev().take(30).rev() {
            panel = panel.child(
                div()
                    .font_family(theme.tokens().label_font())
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(line.clone())),
            );
        }
        panel
    }

    fn render_about(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w(px(540f32.min(self.viewport.0 - 32.).max(280.)))
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Star,
                "Tentang Nyawit API (Golden/support)",
            ))
            .child(div().text_sm().text_color(theme.text).child(SharedString::from(
                format!(
                    "Nyawit API v{} — penguji API local-first (Rust + GPUI), lisensi MIT.\n\
                     Repositori: https://github.com/nyawit-dev/nyawit-api-rust\n\
                     Edisi Golden aplikasi asli adalah dukungan berbayar; di sini semua fitur \
                     (termasuk Git Studio, AI, mock, Collection Apps) terbuka tanpa kunci lisensi. \
                     Dukungan terbaik: laporkan bug, kirim PR, atau traktir kopi pengembang Nyawit Dev.",
                    env!("CARGO_PKG_VERSION")
                ),
            )))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(
                        components::button(
                            &theme,
                            "about-updates",
                            ButtonVariant::Outlined,
                            Some(Icon::Refresh),
                            "Cek pembaruan",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.check_updates(cx)),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "about-changelog",
                            ButtonVariant::Text,
                            Some(Icon::History),
                            "Changelog",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.changelog_open = !this.changelog_open;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "about-close",
                            ButtonVariant::Text,
                            Some(Icon::Close),
                            "Tutup",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.about_open = false;
                                cx.notify();
                            }),
                        ),
                    ),
            )
    }

    /// Navigation rail M3 (kiri) + drawer (seksi terpilih).
    /// Rail "Semua" menampilkan seluruh seksi seperti sebelumnya.
    #[allow(clippy::too_many_lines)]
    fn render_sidebar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let section = self.sidebar_section;
        let panel = section.panel();
        let collapsed = self.sidebar_collapsed();
        // Rail: sempit + bisa di-scroll vertikal, jadi 13 item
        // tetap terjangkau di jendela 600px tingginya.
        let mut rail = div()
            .id("nav-rail")
            .w(px(if self.compact() { 64. } else { 76. }))
            .flex_none()
            .h_full()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .py_3()
            .bg(theme.surface_container_low)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(44.))
                    .rounded(px(theme.tokens().radius_card))
                    .bg(theme.primary_container)
                    .child(icon(
                        Icon::Bolt,
                        icon_size::LARGE,
                        theme.on_primary_container,
                    )),
            )
            .child(
                components::icon_button_tooltip(
                    &theme,
                    "sidebar-toggle",
                    Icon::ChevronRight,
                    if collapsed {
                        "Tampilkan sidebar"
                    } else {
                        "Ciutkan sidebar"
                    },
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.sidebar_pref = Some(!collapsed);
                        cx.notify();
                    }),
                ),
            );
        rail = bordered_right(
            rail,
            theme.tokens().border_width.max(1.),
            theme.outline_variant,
        );
        for info in MODE_TABLE {
            let candidate = info.mode;
            rail = rail.child(
                components::navigation_rail_item(
                    &theme,
                    format!("rail-{}", info.id),
                    info.icon,
                    info.label,
                    section == candidate,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.navigate(candidate, cx);
                        if this.sidebar_collapsed() {
                            this.sidebar_pref = Some(false);
                            cx.notify();
                        }
                    }),
                ),
            );
        }
        rail = rail.child(components::divider(&theme)).child(
            components::navigation_rail_item(
                &theme,
                "rail-settings",
                Icon::Settings,
                "Settings",
                self.settings_open,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.settings_open = !this.settings_open;
                    cx.notify();
                }),
            ),
        );
        if collapsed {
            return div().flex().flex_none().h_full().child(rail);
        }
        // Drawer: header tetap, isi di-scroll; lebar dibatasi
        // proporsi viewport (lihat `drawer_width`).
        let mut body = div()
            .id("sidebar-drawer-scroll")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .pr_1();
        // Switcher multi-workspace + buat workspace baru.
        {
            let mut switcher = div().flex().flex_col().gap_1().min_w_0().child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Workspace"),
            );
            let mut chips = div().flex().flex_wrap().gap_1();
            for (index, workspace) in self.registry.workspaces.iter().enumerate() {
                let name = workspace.name.clone();
                chips = chips.child(
                    components::filter_chip(
                        &theme,
                        format!("workspace-{index}"),
                        short_label(&workspace.name, 24),
                        workspace.name == self.registry.active,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.switch_workspace(&name, cx);
                        }),
                    ),
                );
            }
            switcher = switcher.child(chips).child(self.setting_field(
                cx,
                "workspace-new",
                "Workspace baru (Enter)",
                &self.workspace_name_text.clone(),
                SettingField::WorkspaceName,
            ));
            body = body.child(switcher).child(components::divider(&theme));
        }
        if matches!(section, SidebarSection::Git) {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Git Studio di panel utama. Token push/pull: env NYAWIT_GIT_TOKEN."),
            );
        }
        if matches!(section, SidebarSection::Specs) {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("API specs + sinkron OpenAPI di panel utama."),
            );
        }
        if matches!(section, SidebarSection::Ai) {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Asisten AI di panel utama; penyedia di Preferences > AI."),
            );
        }
        if matches!(panel, PanelRoute::All | PanelRoute::Environments) {
            body = body.child(self.environments.clone()).child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .min_w_0()
                    .child(components::section_title(&theme, Icon::Code, "File .env"))
                    .child(self.setting_field(
                        cx,
                        "dotenv-editor",
                        ".env folder data (KUNCI=nilai per baris, # komentar)",
                        &self.dotenv_text.clone(),
                        SettingField::DotEnv,
                    ))
                    .child(
                        components::button(
                            &theme,
                            "dotenv-save",
                            ButtonVariant::Tonal,
                            Some(Icon::Save),
                            "Simpan .env",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.save_dotenv(cx)),
                        ),
                    ),
            );
        }
        if matches!(panel, PanelRoute::All | PanelRoute::Collections) {
            body = body.child(self.collections.clone());
        }
        if panel == PanelRoute::Runner {
            body = body.child(self.runner.clone());
        }
        if matches!(section, SidebarSection::Mock) {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Dashboard + editor route mock di panel utama. CLI: mock serve collection.yaml --port 4010"),
            );
        }
        if !self.session.recent_collections.is_empty()
            && matches!(panel, PanelRoute::All | PanelRoute::Collections)
        {
            body = body.child(div().text_sm().text_color(theme.text_muted).child(
                SharedString::from(format!(
                    "Terakhir dibuka: {}",
                    short_label(&self.session.recent_collections.join(", "), 90)
                )),
            ));
        }
        if matches!(panel, PanelRoute::All | PanelRoute::Cookies) {
            body = body.child(self.cookies.clone());
        }
        if matches!(panel, PanelRoute::All | PanelRoute::History) {
            body = body.child(self.history.clone());
        }
        let drawer = bordered_right(
            div()
                .w(px(self.drawer_width()))
                .flex_none()
                .h_full()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .bg(theme.surface_container_low)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(div().flex_none().child(icon(
                            Icon::Bolt,
                            icon_size::LARGE,
                            theme.primary,
                        )))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_family(theme.tokens().label_font())
                                .text_size(theme.text(typography::TITLE_LARGE))
                                .font_weight(theme.tokens().label_weight)
                                .text_color(theme.on_surface)
                                .child(SharedString::from(
                                    theme.tokens().transform_label("Nyawit API"),
                                )),
                        )
                        .child(
                            components::icon_button_tooltip(
                                &theme,
                                "sidebar-collapse",
                                Icon::ChevronRight,
                                "Ciutkan sidebar",
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.sidebar_pref = Some(true);
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .child(components::divider(&theme))
                .child(body),
            theme.tokens().border_width.max(1.),
            theme.outline_variant,
        );
        div()
            .flex()
            .flex_none()
            .h_full()
            .child(rail)
            .child(drawer)
            .child(
                components::splitter(&theme, "sidebar-splitter", true).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                        this.split_drag = Some((
                            SplitDrag::Sidebar,
                            f32::from(event.position.x),
                            this.settings.sidebar_width,
                        ));
                        cx.notify();
                    }),
                ),
            )
    }

    #[allow(clippy::too_many_lines)]
    fn render_tab_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let compact = self.compact();
        // Strip tab: scroll horizontal, tab tidak menyusut;
        // tombol aksi di kanan selalu terlihat (flex_none).
        let mut tabs = div()
            .id("tab-strip")
            .flex()
            .gap_1()
            .items_center()
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .pb_1();
        for (index, tab) in self.tabs.iter().enumerate() {
            let (title, dirty) = {
                let editor = tab.editor.read(cx);
                (editor.title(), editor.is_dirty())
            };
            tabs = tabs.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .child(
                        ui::request_tab(
                            &theme,
                            ("tab", index),
                            &title,
                            index == self.active_tab,
                            dirty,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.active_tab = index;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            ("tab-close", index),
                            Icon::Close,
                            "Tutup tab (Ctrl+W)",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| this.close_tab(index, cx)),
                        ),
                    ),
            );
        }
        tabs = tabs.child(
            components::icon_button_tooltip(&theme, "tab-new", Icon::Plus, "Tab baru (Ctrl+T)")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.add_tab(cx);
                        this.active_tab = this.tabs.len() - 1;
                        cx.notify();
                    }),
                ),
        );
        let env_label = match &self.settings.active_environment {
            Some(name) => format!("Env: {} ▾", short_label(name, 16)),
            None => "Env: — ▾".to_string(),
        };
        let mut actions = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .child(
                components::button(
                    &theme,
                    "env-selector",
                    if self.env_menu_open {
                        ButtonVariant::Tonal
                    } else {
                        ButtonVariant::Outlined
                    },
                    Some(Icon::Globe),
                    env_label,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.env_menu_open = !this.env_menu_open;
                        this.style_menu_open = false;
                        cx.notify();
                    }),
                ),
            )
            .child(
                components::button(
                    &theme,
                    "style-selector",
                    if self.style_menu_open {
                        ButtonVariant::Tonal
                    } else {
                        ButtonVariant::Outlined
                    },
                    Some(Icon::Palette),
                    if compact {
                        "▾".to_string()
                    } else {
                        format!("{} ▾", theme.style_id.label())
                    },
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.style_menu_open = !this.style_menu_open;
                        this.env_menu_open = false;
                        cx.notify();
                    }),
                ),
            );
        if compact {
            // Sempit: aksi sekunder icon-only + tooltip.
            actions = actions
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "save-all",
                        Icon::Save,
                        "Simpan semua tab",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.save_all_tabs(cx)),
                    ),
                )
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "reopen-closed",
                        Icon::History,
                        "Buka tab tertutup",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.reopen_closed_tab(cx)),
                    ),
                )
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "palette-open",
                        Icon::Search,
                        "Command palette (Ctrl+K)",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| this.open_palette(window, cx)),
                    ),
                )
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "terminal-toggle",
                        Icon::Terminal,
                        "Terminal",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.execute_action(AppAction::Terminal, window, cx);
                        }),
                    ),
                )
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "notifications-toggle",
                        Icon::Star,
                        format!("Notifikasi ({})", self.notifications.len()),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.notifications_open = !this.notifications_open;
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "settings-toggle",
                        Icon::Settings,
                        "Settings (Ctrl+,)",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.settings_open = !this.settings_open;
                            cx.notify();
                        }),
                    ),
                );
        } else {
            actions = actions
                .child(
                    components::button(
                        &theme,
                        "save-all",
                        ButtonVariant::Tonal,
                        Some(Icon::Save),
                        "Save all",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.save_all_tabs(cx)),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "reopen-closed",
                        ButtonVariant::Text,
                        Some(Icon::History),
                        "Buka tab tertutup",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.reopen_closed_tab(cx)),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "palette-open",
                        ButtonVariant::Outlined,
                        Some(Icon::Search),
                        "Ctrl+K",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| this.open_palette(window, cx)),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "terminal-toggle",
                        ButtonVariant::Text,
                        Some(Icon::Terminal),
                        "Terminal",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.execute_action(AppAction::Terminal, window, cx);
                        }),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "notifications-toggle",
                        ButtonVariant::Text,
                        Some(Icon::Star),
                        format!("Notifikasi ({})", self.notifications.len()),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.notifications_open = !this.notifications_open;
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "settings-toggle",
                        ButtonVariant::Outlined,
                        Some(Icon::Settings),
                        "Settings",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.settings_open = !this.settings_open;
                            cx.notify();
                        }),
                    ),
                );
        }
        div()
            .flex()
            .gap_2()
            .items_center()
            .w_full()
            .min_w_0()
            .flex_none()
            .child(tabs)
            .child(actions)
    }

    fn setting_field(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: SettingField,
    ) -> gpui::Div {
        let theme = self.theme;
        let mut spec = TextField::new(label, value, self.active_setting == Some(field));
        spec.leading = Some(match field {
            SettingField::ProxyUrl
            | SettingField::ProxyBypass
            | SettingField::ProxyPac
            | SettingField::SpecSource => Icon::Globe,
            SettingField::DotEnv => Icon::Code,
            SettingField::CustomCa | SettingField::ClientCerts => Icon::Key,
            SettingField::GlobalVars | SettingField::PromptVars | SettingField::Keybindings => {
                Icon::Code
            }
            SettingField::AiEndpoint
            | SettingField::AiModel
            | SettingField::AiApiKey
            | SettingField::AiChat => Icon::Bolt,
            SettingField::WorkspaceName
            | SettingField::WorkspaceDocs
            | SettingField::WorkspaceVars => Icon::Layers,
            SettingField::TerminalInput => Icon::Terminal,
        });
        div().w_full().min_w_0().child(
            components::outlined_text_field(&theme, id, &spec).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.active_setting = Some(field);
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
        )
    }

    #[allow(clippy::too_many_lines)]
    fn render_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        // Chip seksi Preferences: General/Display/Keybindings/
        // Proxy/Certs/AI/Beta/Cache.
        let mut section_chips = div().flex().flex_wrap().gap_2();
        for (index, section) in PrefSection::all().into_iter().enumerate() {
            section_chips = section_chips.child(
                components::filter_chip(
                    &theme,
                    ("pref-section", index),
                    section.label(),
                    self.pref_section == section,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.pref_section = section;
                        this.settings_open = true;
                        cx.notify();
                    }),
                ),
            );
        }
        let mut panel = ui::settings_panel(&theme, self.settings.timeout_secs)
            .child(section_chips)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key));
        match self.pref_section {
            PrefSection::General => {
                panel = panel
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                components::button(
                                    &theme,
                                    "timeout-minus",
                                    ButtonVariant::Tonal,
                                    Some(Icon::Clock),
                                    "Timeout -5s",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.timeout_secs =
                                            this.settings.timeout_secs.saturating_sub(5).max(1);
                                        this.persist_settings();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "timeout-plus",
                                    ButtonVariant::Tonal,
                                    Some(Icon::Clock),
                                    "Timeout +5s",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.timeout_secs += 5;
                                        this.persist_settings();
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-redirect",
                            "Ikuti redirect",
                            self.settings.follow_redirects,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.follow_redirects = !this.settings.follow_redirects;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-tls",
                            "Verifikasi TLS",
                            self.settings.verify_tls,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.verify_tls = !this.settings.verify_tls;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-cookies",
                            "Cookie jar otomatis",
                            self.settings.cookies_enabled,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.cookies_enabled = !this.settings.cookies_enabled;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-autosave",
                            format!(
                                "Auto-save tab (tiap {} detik)",
                                self.settings.auto_save_delay_secs
                            ),
                            self.settings.auto_save,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.auto_save = !this.settings.auto_save;
                                this.last_autosave = std::time::Instant::now();
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                components::button(
                                    &theme,
                                    "autosave-minus",
                                    ButtonVariant::Text,
                                    Some(Icon::Clock),
                                    "Delay auto-save -10s",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.auto_save_delay_secs = this
                                            .settings
                                            .auto_save_delay_secs
                                            .saturating_sub(10)
                                            .max(5);
                                        this.persist_settings();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "autosave-plus",
                                    ButtonVariant::Text,
                                    Some(Icon::Clock),
                                    "Delay auto-save +10s",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.auto_save_delay_secs += 10;
                                        this.persist_settings();
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-notifications",
                            "Notifikasi dalam aplikasi",
                            self.settings.notifications_enabled,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.notifications_enabled =
                                    !this.settings.notifications_enabled;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-update-check",
                            "Cek pembaruan saat dibuka (tanpa pasang otomatis)",
                            self.settings.check_updates_on_start,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.check_updates_on_start =
                                    !this.settings.check_updates_on_start;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                components::button(
                                    &theme,
                                    "check-updates",
                                    ButtonVariant::Outlined,
                                    Some(Icon::Refresh),
                                    "Cek pembaruan sekarang",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.check_updates(cx);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "show-changelog",
                                    ButtonVariant::Text,
                                    Some(Icon::History),
                                    "Changelog",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.changelog_open = !this.changelog_open;
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "show-onboarding",
                                    ButtonVariant::Text,
                                    Some(Icon::Star),
                                    "Tampilkan onboarding lagi",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.onboarding_done = false;
                                        this.persist_settings();
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "script-mode",
                            ButtonVariant::Outlined,
                            Some(Icon::Code),
                            format!(
                                "Script mode: {} (klik ganti safe/developer)",
                                self.settings.script_mode.label()
                            ),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.script_mode = this.settings.script_mode.next();
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(self.setting_field(
                        cx,
                        "global-vars",
                        "Variabel global per baris kunci=nilai (!kunci = secret)",
                        &self.global_vars_text.clone(),
                        SettingField::GlobalVars,
                    ))
                    .child(self.setting_field(
                        cx,
                        "prompt-vars",
                        "Prompt variable {{?nama}} per baris nama=nilai",
                        &self.prompt_vars_text.clone(),
                        SettingField::PromptVars,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().text_color(theme.text_muted).child(
                                SharedString::from(format!(
                                    "Monitor proses: {}",
                                    self.monitor_text
                                )),
                            ))
                            .child(
                                components::button(
                                    &theme,
                                    "monitor-refresh",
                                    ButtonVariant::Text,
                                    Some(Icon::Refresh),
                                    "Segarkan",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.refresh_monitor();
                                        cx.notify();
                                    }),
                                ),
                            ),
                    );
            }
            PrefSection::Display => {
                let mut style_chips = div().flex().flex_wrap().gap_2();
                for (index, id) in StyleId::ALL.into_iter().enumerate() {
                    style_chips = style_chips.child(
                        components::filter_chip(
                            &theme,
                            ("style-chip", index),
                            id.label(),
                            theme.style_id == id,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| this.apply_style(id, cx)),
                        ),
                    );
                }
                panel = panel
                    .child(components::section_title(
                        &theme,
                        Icon::Palette,
                        "Style tema",
                    ))
                    .child(style_chips)
                    .child(
                        div()
                            .font_family(theme.tokens().label_font())
                            .text_size(theme.text(typography::BODY_SMALL))
                            .text_color(theme.on_surface_variant)
                            .child(SharedString::from(theme.style_id.description())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                components::button(
                                    &theme,
                                    "font-minus",
                                    ButtonVariant::Tonal,
                                    Some(Icon::Edit),
                                    format!("Font {}px -", self.settings.font_size),
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.font_size =
                                            this.settings.font_size.saturating_sub(1).max(10);
                                        this.persist_settings();
                                        this.refresh_theme_scale(cx);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "font-plus",
                                    ButtonVariant::Tonal,
                                    Some(Icon::Edit),
                                    format!("Font {}px +", self.settings.font_size),
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.font_size =
                                            (this.settings.font_size + 1).min(24);
                                        this.persist_settings();
                                        this.refresh_theme_scale(cx);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "zoom-minus",
                                    ButtonVariant::Outlined,
                                    Some(Icon::Search),
                                    format!("Zoom {}% -", self.settings.zoom_percent),
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, window, cx| {
                                        this.execute_action(AppAction::ZoomOut, window, cx);
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "zoom-plus",
                                    ButtonVariant::Outlined,
                                    Some(Icon::Search),
                                    format!("Zoom {}% +", self.settings.zoom_percent),
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, window, cx| {
                                        this.execute_action(AppAction::ZoomIn, window, cx);
                                    }),
                                ),
                            ),
                    );
            }
            PrefSection::Keybindings => {
                let conflicts =
                    keybinding_conflicts(&effective_keybindings(&self.settings.keybindings));
                panel = panel
                    .child(div().text_sm().text_color(theme.text_muted).child(
                        "Satu baris per aksi: slug = chord (mis. send_request = ctrl+enter). \
                             Chord kosong mematikan shortcut. Simpan untuk menerapkan.",
                    ))
                    .child(self.setting_field(
                        cx,
                        "keybindings",
                        "Keybindings",
                        &self.keybindings_text.clone(),
                        SettingField::Keybindings,
                    ));
                if !conflicts.is_empty() {
                    panel = panel.child(div().text_sm().text_color(theme.error).child(
                        SharedString::from(format!("Konflik chord: {}", conflicts.join(", "))),
                    ));
                }
                panel = panel.child(
                    components::button(
                        &theme,
                        "keybindings-reset",
                        ButtonVariant::Text,
                        Some(Icon::Refresh),
                        "Kembalikan keybinding bawaan",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.settings.keybindings.clear();
                            this.keybindings_text = keybindings_to_text(&effective_keybindings(
                                &this.settings.keybindings,
                            ));
                            this.persist_settings();
                            cx.notify();
                        }),
                    ),
                );
            }
            PrefSection::Proxy => {
                panel = panel
                    .child(
                        components::button(
                            &theme,
                            "proxy-mode",
                            ButtonVariant::Outlined,
                            Some(Icon::Globe),
                            format!(
                                "Proxy: {} (klik ganti off/manual/system/pac)",
                                self.settings.proxy_mode.label()
                            ),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.proxy_mode = this.settings.proxy_mode.next();
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(self.setting_field(
                        cx,
                        "proxy-url",
                        "Proxy URL manual (http://host:port atau socks5://host:port)",
                        &self.proxy_url_text.clone(),
                        SettingField::ProxyUrl,
                    ))
                    .child(self.setting_field(
                        cx,
                        "proxy-bypass",
                        "Proxy bypass (koma: localhost,*.internal)",
                        &self.proxy_bypass_text.clone(),
                        SettingField::ProxyBypass,
                    ))
                    .child(self.setting_field(
                        cx,
                        "proxy-pac",
                        "Sumber PAC (path file .pac / URL http://...)",
                        &self.proxy_pac_text.clone(),
                        SettingField::ProxyPac,
                    ))
                    .child(
                        components::button(
                            &theme,
                            "proxy-pac-pick",
                            ButtonVariant::Text,
                            Some(Icon::FolderOpen),
                            "Pilih file .pac (native)...",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_this, _, _, cx| {
                                Shell::pick_path(false, "Pilih file PAC", cx, |this, path, cx| {
                                    this.proxy_pac_text = path;
                                    this.settings.proxy_mode = domain::models::ProxyMode::Pac;
                                    this.apply_settings_texts();
                                    cx.notify();
                                });
                            }),
                        ),
                    );
            }
            PrefSection::Certs => {
                panel = panel
                    .child(self.setting_field(
                        cx,
                        "custom-ca",
                        "CA kustom: path file PEM",
                        &self.custom_ca_text.clone(),
                        SettingField::CustomCa,
                    ))
                    .child(
                        components::button(
                            &theme,
                            "ca-pick",
                            ButtonVariant::Text,
                            Some(Icon::FolderOpen),
                            "Pilih file CA (native)...",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_this, _, _, cx| Shell::pick_cert_file(true, cx)),
                        ),
                    )
                    .child(self.setting_field(
                        cx,
                        "client-certs",
                        "Sertifikat klien mTLS per baris: host=path.pem|.p12|passphrase",
                        &self.client_certs_text.clone(),
                        SettingField::ClientCerts,
                    ))
                    .child(
                        components::button(
                            &theme,
                            "cert-pick",
                            ButtonVariant::Text,
                            Some(Icon::FolderOpen),
                            "Pilih sertifikat klien (native)...",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_this, _, _, cx| Shell::pick_cert_file(false, cx)),
                        ),
                    );
            }
            PrefSection::Ai => {
                let suggestions = domain::model_suggestions(&self.ai_model_text);
                let mut suggestion_row = div().flex().flex_wrap().gap_1();
                for (index, model) in suggestions.iter().take(8).enumerate() {
                    let model = (*model).to_string();
                    suggestion_row = suggestion_row.child(
                        components::filter_chip(
                            &theme,
                            format!("ai-model-suggest-{index}"),
                            model.clone(),
                            self.ai_model_text.trim() == model,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.ai_model_text.clone_from(&model);
                                this.apply_settings_texts();
                                cx.notify();
                            }),
                        ),
                    );
                }
                panel = panel
                    .child(div().text_sm().text_color(theme.text_muted).child(
                        "Asisten AI (beta): penyedia OpenAI-compatible. API key hanya di                          settings.yaml lokal, dimask di UI/log, tidak ikut export.                          Chat/generate/inline-assist di rail AI.",
                    ))
                    .child(self.setting_field(
                        cx,
                        "ai-endpoint",
                        "Endpoint AI (https://…/v1)",
                        &self.ai_endpoint_text.clone(),
                        SettingField::AiEndpoint,
                    ))
                    .child(self.setting_field(
                        cx,
                        "ai-model",
                        "Model AI (autocomplete di bawah)",
                        &self.ai_model_text.clone(),
                        SettingField::AiModel,
                    ))
                    .child(suggestion_row)
                    .child(self.setting_field(
                        cx,
                        "ai-api-key",
                        &format!(
                            "API key AI (tersimpan: {})",
                            domain::mask_secret(&self.settings.ai_api_key)
                        ),
                        &self.ai_api_key_text.clone(),
                        SettingField::AiApiKey,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                components::button(
                                    &theme,
                                    "ai-test",
                                    ButtonVariant::Outlined,
                                    Some(Icon::Plug),
                                    "Tes koneksi AI",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| this.ai_test(cx)),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "ai-open-panel",
                                    ButtonVariant::Tonal,
                                    Some(Icon::Bolt),
                                    "Buka panel AI",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.sidebar_section = SidebarSection::Ai;
                                        this.settings_open = false;
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-beta-ai",
                            "Aktifkan asisten AI (beta)",
                            self.settings.beta_ai_assistant,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.beta_ai_assistant = !this.settings.beta_ai_assistant;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    );
                if !self.ai_status.is_empty() {
                    panel = panel.child(
                        div()
                            .text_sm()
                            .text_color(theme.text_muted)
                            .child(SharedString::from(self.ai_status.clone())),
                    );
                }
            }
            PrefSection::Beta => {
                panel = panel
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-beta-mock",
                            "Mock server (beta)",
                            self.settings.beta_mock_server,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.beta_mock_server = !this.settings.beta_mock_server;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-beta-ai-2",
                            "Asisten AI (beta)",
                            self.settings.beta_ai_assistant,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.beta_ai_assistant = !this.settings.beta_ai_assistant;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-beta-apps",
                            "Collection Apps HTML/JS (beta)",
                            self.settings.beta_collection_apps,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.beta_collection_apps =
                                    !this.settings.beta_collection_apps;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    );
            }
            PrefSection::Cache => {
                let size = self
                    .container
                    .storage
                    .as_ref()
                    .map_or(0, nyawit_core::Storage::cache_size_bytes);
                panel =
                    panel
                        .child(div().text_sm().text_color(theme.text_muted).child(
                            SharedString::from(format!(
                                "Cache + exports: {:.1} KiB (collection/settings tidak disentuh)",
                                f64::from(u32::try_from(size).unwrap_or(u32::MAX)) / 1024.0
                            )),
                        ))
                        .child(
                            components::button(
                                &theme,
                                "cache-clear",
                                ButtonVariant::Outlined,
                                Some(Icon::Trash),
                                "Bersihkan cache + exports",
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    let result = this
                                        .container
                                        .storage
                                        .as_ref()
                                        .map(nyawit_core::Storage::clear_cache);
                                    this.status_left = match result {
                                        Some(Ok(bytes)) => {
                                            format!("cache dibersihkan ({bytes} byte bebas)").into()
                                        }
                                        Some(Err(error)) => {
                                            format!("bersihkan cache gagal: {error}").into()
                                        }
                                        None => "storage tidak tersedia".into(),
                                    };
                                    cx.notify();
                                }),
                            ),
                        );
            }
            PrefSection::About => {
                panel = panel.child(self.render_about(cx));
            }
        }
        panel.child(
            components::button(
                &theme,
                "settings-save",
                ButtonVariant::Filled,
                Some(Icon::Save),
                "Simpan settings",
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.apply_settings_texts();
                    cx.notify();
                }),
            ),
        )
    }

    /// Menu dropdown pemilih environment (overlay, lihat
    /// `overlay`): tidak menggeser layout, klik luar/Esc tutup.
    #[allow(clippy::too_many_lines)]
    fn render_env_menu(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let envs = self
            .container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let mut list = div()
            .id("env-menu-list")
            .flex()
            .flex_col()
            .gap_1()
            .min_h_0()
            .max_h(px((self.viewport.1 - 220.).clamp(120., 400.)))
            .overflow_y_scroll()
            .pr_1()
            .child(
                components::navigation_drawer_item(
                    &theme,
                    "env-none",
                    Icon::Close,
                    "Tanpa environment",
                    self.settings.active_environment.is_none(),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.active_environment = None;
                        this.env_menu_open = false;
                        this.persist_settings();
                        this.refresh_environments(cx);
                        this.status_left = "tanpa environment".into();
                        cx.notify();
                    }),
                ),
            );
        if envs.is_empty() {
            list = list.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .px_2()
                    .py_1()
                    .child("(belum ada environment)"),
            );
        }
        for (index, env) in envs.iter().enumerate() {
            let name = env.name.clone();
            let active = self.settings.active_environment.as_deref() == Some(env.name.as_str());
            list = list.child(
                components::navigation_drawer_item(
                    &theme,
                    format!("env-menu-{index}"),
                    if active { Icon::Check } else { Icon::Globe },
                    format!(
                        "{}  ·  {} variabel",
                        short_label(&env.name, 28),
                        env.variables.len()
                    ),
                    active,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.settings.active_environment = Some(name.clone());
                        this.env_menu_open = false;
                        this.persist_settings();
                        this.refresh_environments(cx);
                        this.status_left = format!("environment aktif: {name}").into();
                        cx.notify();
                    }),
                ),
            );
        }
        components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w(px(320f32.min(self.viewport.0 - 32.).max(240.)))
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Globe,
                "Environment aktif",
            ))
            .child(list)
            .child(
                components::button(
                    &theme,
                    "env-manage",
                    ButtonVariant::Text,
                    Some(Icon::Settings),
                    "Kelola environment…",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.env_menu_open = false;
                        this.sidebar_section = SidebarSection::Environments;
                        if this.sidebar_collapsed() {
                            this.sidebar_pref = Some(false);
                        }
                        cx.notify();
                    }),
                ),
            )
    }

    /// Menu dropdown pemilih style tema (overlay).
    fn render_style_menu(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut list = div().id("style-menu-list").flex().flex_col().gap_1();
        for (index, id) in StyleId::ALL.into_iter().enumerate() {
            let active = theme.style_id == id;
            list = list.child(
                components::navigation_drawer_item(
                    &theme,
                    format!("style-menu-{index}"),
                    if active { Icon::Check } else { Icon::Palette },
                    format!("{}  ·  {}", id.label(), short_label(id.description(), 44)),
                    active,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.style_menu_open = false;
                        this.apply_style(id, cx);
                    }),
                ),
            );
        }
        components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w(px(360f32.min(self.viewport.0 - 32.).max(260.)))
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Palette,
                "Style tema",
            ))
            .child(list)
    }

    fn render_palette(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let items = search_palette(&self.palette_items(cx), &self.palette_query, 12);
        let selected = self.palette_selected.min(items.len().saturating_sub(1));
        let mut list = div()
            .id("palette-list")
            .flex()
            .flex_col()
            .gap_1()
            .min_h_0()
            .max_h(px((self.viewport.1 - 220.).clamp(160., 520.)))
            .overflow_y_scroll()
            .pr_1();
        let column = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w(px(560f32.min(self.viewport.0 - 32.).max(280.)))
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Search,
                "Command palette",
            ))
            .child(
                div()
                    .text_size(px(f32::from(self.settings.font_size)))
                    .text_color(theme.on_surface)
                    .truncate()
                    .child(SharedString::from(format!("> {}▌", self.palette_query))),
            );
        if items.is_empty() {
            list = list.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("(tidak ada hasil — Esc untuk tutup)"),
            );
        }
        for (index, item) in items.into_iter().enumerate() {
            let item_clone = item.clone();
            list = list.child(
                components::navigation_drawer_item(
                    &theme,
                    format!("palette-{index}"),
                    Icon::Bolt,
                    format!("{}  ·  {}  ·  {}", item.title, item.category, item.subtitle),
                    index == selected,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.execute_palette_item(item_clone.clone(), window, cx);
                    }),
                ),
            );
        }
        column.child(list)
    }

    fn render_onboarding(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        components::panel(&theme)
            .flex()
            .flex_col()
            .gap_3()
            .w(px(520f32.min(self.viewport.0 - 32.).max(280.)))
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Bolt,
                "Selamat datang di Nyawit API",
            ))
            .child(div().text_sm().text_color(theme.text).child(
                "1. Buat/import collection di sidebar (Ctrl+O import, Ctrl+F cari).\n\
                         2. Ctrl+Enter kirim request, Ctrl+S simpan, Ctrl+T tab baru.\n\
                         3. Ctrl+K command palette: aksi, request, collection, settings.\n\
                         4. Mock server dari examples collection/OpenAPI di rail Mock.\n\
                         5. Preferences Ctrl+, : style tema, keybinding, proxy, certs, beta.",
            ))
            .child(
                components::button(
                    &theme,
                    "onboarding-done",
                    ButtonVariant::Filled,
                    Some(Icon::Check),
                    "Mulai",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.onboarding_done = true;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
    }

    fn render_terminal(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut output = div()
            .id("terminal-output")
            .flex()
            .flex_col()
            .gap_1()
            .min_h_0()
            .max_h(px((self.viewport.1 * 0.32).clamp(80., 260.)))
            .overflow_y_scroll()
            .pr_1();
        for line in self.terminal_output.iter().rev().take(60).rev() {
            output = output.child(
                div()
                    .font_family(theme.tokens().label_font())
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(line.clone())),
            );
        }
        let column = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key))
            .child(components::section_title(
                &theme,
                Icon::Terminal,
                "Terminal",
            ))
            .child(output);
        column
            .child(self.setting_field(
                cx,
                "terminal-input",
                "Perintah shell (Enter untuk jalan)",
                &self.terminal_input.clone(),
                SettingField::TerminalInput,
            ))
            .child(
                components::button(
                    &theme,
                    "terminal-run",
                    ButtonVariant::Tonal,
                    Some(Icon::Play),
                    "Jalankan",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.run_terminal(cx)),
                ),
            )
    }

    fn render_notifications(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut list = div()
            .id("notifications-list")
            .flex()
            .flex_col()
            .gap_1()
            .min_h_0()
            .max_h(px((self.viewport.1 - 240.).clamp(120., 420.)))
            .overflow_y_scroll()
            .pr_1();
        let column = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w(px(380f32.min(self.viewport.0 - 32.).max(260.)))
            .min_w_0()
            .child(components::section_title(&theme, Icon::Star, "Notifikasi"));
        if self.notifications.is_empty() {
            list = list.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("(belum ada notifikasi)"),
            );
        }
        for note in self.notifications.iter().rev().take(30) {
            list = list.child(
                div()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(note.clone())),
            );
        }
        column.child(list).child(
            components::button(
                &theme,
                "notifications-clear",
                ButtonVariant::Text,
                Some(Icon::Trash),
                "Bersihkan",
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.notifications.clear();
                    cx.notify();
                }),
            ),
        )
    }

    fn render_changelog(&self, _cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let changelog = include_str!("../../CHANGELOG.md");
        let mut list = div()
            .id("changelog-list")
            .flex()
            .flex_col()
            .gap_1()
            .min_h_0()
            .max_h(px((self.viewport.1 - 200.).clamp(160., 560.)))
            .overflow_y_scroll()
            .pr_1();
        let column = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w(px(640f32.min(self.viewport.0 - 32.).max(280.)))
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::History,
                "Changelog",
            ));
        for line in changelog.lines().take(120) {
            if line.trim().is_empty() {
                continue;
            }
            list = list.child(
                div()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(line.to_string())),
            );
        }
        column.child(list)
    }
}

impl Render for Shell {
    #[allow(clippy::too_many_lines)] // rakitan shell: rail+drawer+main+overlay
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame_started = std::time::Instant::now();
        let theme = self.theme;
        // Breakpoint responsif dari ukuran jendela aktual.
        let viewport = window.viewport_size();
        self.viewport = (f32::from(viewport.width), f32::from(viewport.height));
        let compact = self.compact();
        // Konten utama di-scroll vertikal: panel panjang tidak
        // lagi terpotong/terdorong keluar jendela pendek.
        let mut content = div()
            .id("main-scroll")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .pr_1();
        if self.import_loading {
            content = content.child(components::loading_state(
                &theme,
                "Mengimport collection...",
            ));
        }
        if let Some(error) = &self.import_error {
            content = content.child(
                components::error_banner(&theme, "import-error-retry", error, true).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        let path = this.last_import_path.clone();
                        if !path.is_empty() {
                            this.import_collection(&path, cx);
                        }
                    }),
                ),
            );
        }
        if self.runner_running {
            content = content.child(components::loading_state(&theme, "Runner berjalan..."));
        }
        let surface = self.sidebar_section.surface();
        if let Surface::Page(route) = surface {
            if let Some(gate) = self
                .sidebar_section
                .info()
                .gate
                .filter(|gate| !self.gate_enabled(*gate))
            {
                let _ = gate;
                content = content.child(self.render_beta_disabled(route, cx));
            } else {
                content = content.child(match route {
                    Route::Home => self.render_home(cx),
                    Route::Git => div().child(self.git.clone()),
                    Route::Specs => self.render_specs(cx),
                    Route::Ai => self.render_ai(cx),
                    Route::Devtools => self.render_devtools(cx),
                    Route::Mock => div().child(self.mock.clone()),
                });
            }
        } else if let Some(tab) = self.tabs.get(self.active_tab) {
            content = content
                .child(div().w_full().min_w_0().child(tab.editor.clone()))
                .child(
                    components::splitter(&theme, "response-splitter", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                            this.split_drag = Some((
                                SplitDrag::Response,
                                f32::from(event.position.y),
                                this.settings.response_height,
                            ));
                            cx.notify();
                        }),
                    ),
                );
            let panel = match tab.kind {
                RequestKind::WebSocket => div().child(tab.websocket.clone()),
                RequestKind::Grpc => div().child(tab.grpc.clone()),
                RequestKind::Http | RequestKind::GraphQl => div().child(tab.response.clone()),
            };
            content = content.child(
                panel
                    .w_full()
                    .min_w_0()
                    .flex_none()
                    .h(px(self.response_height())),
            );
        }
        let mut main_column = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .p(if compact { px(12.) } else { px(16.) });
        // D4: tab bar hanya di workbench; halaman penuh tanpa
        // strip tab inert.
        if surface == Surface::Workbench {
            main_column = main_column.child(self.render_tab_bar(cx));
        }
        main_column = main_column.child(content);
        if self.terminal_open {
            // Terminal = dock bawah berukuran terbatas, bukan
            // panel yang mendorong editor keluar layar.
            main_column = main_column.child(
                div()
                    .flex_none()
                    .w_full()
                    .min_w_0()
                    .child(self.render_terminal(cx)),
            );
        }
        // Overlay (deferred+anchored): palette, menu env/style,
        // settings, notifikasi, changelog, about, onboarding.
        // Semuanya melayang di atas layout, tidak menggesernya.
        let mut overlays: Vec<Deferred> = Vec::new();
        if self.env_menu_open {
            overlays.push(self.overlay(
                "env-menu-overlay",
                false,
                true,
                60.,
                self.render_env_menu(cx),
                |this, cx| {
                    this.env_menu_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if self.style_menu_open {
            overlays.push(self.overlay(
                "style-menu-overlay",
                false,
                true,
                60.,
                self.render_style_menu(cx),
                |this, cx| {
                    this.style_menu_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if self.settings_open {
            let sheet = div()
                .id("settings-scroll")
                .w(px(680f32.min(self.viewport.0 - 32.).max(300.)))
                .max_h(px((self.viewport.1 - 84.).max(240.)))
                .overflow_y_scroll()
                .pr_1()
                .child(self.render_settings(cx));
            let sheet = div().child(sheet);
            overlays.push(self.overlay(
                "settings-overlay",
                false,
                true,
                60.,
                sheet,
                |this, cx| {
                    this.settings_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if self.notifications_open {
            overlays.push(self.overlay(
                "notifications-overlay",
                false,
                true,
                60.,
                self.render_notifications(cx),
                |this, cx| {
                    this.notifications_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if self.changelog_open {
            overlays.push(self.overlay(
                "changelog-overlay",
                true,
                false,
                64.,
                self.render_changelog(cx),
                |this, cx| {
                    this.changelog_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if self.about_open {
            overlays.push(self.overlay(
                "about-overlay",
                true,
                false,
                80.,
                self.render_about(cx),
                |this, cx| {
                    this.about_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if !self.settings.onboarding_done {
            overlays.push(self.overlay(
                "onboarding-overlay",
                true,
                false,
                (self.viewport.1 * 0.16).clamp(48., 140.),
                self.render_onboarding(cx),
                |_, _| {},
                cx,
            ));
        }
        if self.palette_open {
            overlays.push(self.overlay(
                "palette-overlay",
                true,
                false,
                (self.viewport.1 * 0.1).clamp(48., 96.),
                self.render_palette(cx),
                |this, cx| {
                    this.palette_open = false;
                    cx.notify();
                },
                cx,
            ));
        }

        let frame_ms = frame_started.elapsed().as_secs_f32() * 1000.0;
        self.frame_ms.push(frame_ms);
        if self.frame_ms.len() > 120 {
            self.frame_ms.drain(..self.frame_ms.len() - 120);
        }
        self.last_frame = frame_started;
        // Akar jendela = backdrop style aktif (aurora/scanline/
        // kertas/wash/polos), isi ditambahkan sesudahnya.
        let mut root = theme
            .style()
            .backdrop(&theme)
            .text_size(px(f32::from(self.settings.font_size)
                * f32::from(self.settings.zoom_percent)
                / 100.0))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_root_key))
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                if let Some((drag, start, original)) = this.split_drag {
                    let delta = match drag {
                        SplitDrag::Sidebar => f32::from(event.position.x) - start,
                        // Seret splitter ke atas = panel response
                        // lebih tinggi.
                        SplitDrag::Response => start - f32::from(event.position.y),
                    };
                    let value = (f32::from(original) + delta).round();
                    match drag {
                        SplitDrag::Sidebar => {
                            #[allow(clippy::cast_sign_loss)]
                            {
                                this.settings.sidebar_width = value.clamp(220., 420.) as u16;
                            }
                        }
                        SplitDrag::Response => {
                            #[allow(clippy::cast_sign_loss)]
                            {
                                this.settings.response_height = value.clamp(140., 720.) as u16;
                            }
                        }
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.split_drag.take().is_some() {
                        this.persist_settings();
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .child(self.render_sidebar(cx))
                    .child(main_column),
            )
            .child(ui::status_bar(
                &theme,
                self.status_left.clone(),
                SharedString::from(format!(
                    "{} · env {} · {}",
                    self.status_right,
                    self.settings.active_environment.as_deref().unwrap_or("—"),
                    theme.style_id.label()
                )),
            ));
        for overlay in overlays {
            root = root.child(overlay);
        }
        root
    }
}

fn main() {
    nyawit_core::logging::init();
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(880.), px(540.))),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(Shell::new);
                let focus = view
                    .read(cx)
                    .tabs
                    .first()
                    .map(|tab| tab.editor.read(cx).focus_handle());
                if let Some(focus) = focus {
                    window.focus(&focus, cx);
                }
                view
            },
        )
        .detach();
        cx.activate(true);
    });
}
