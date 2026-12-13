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
use std::sync::Arc;
use std::time::Duration;

use domain::contract::{GrpcTransport, WebSocketTransport};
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
use feature_grpc::{GrpcCallConfig, GrpcEvent, GrpcView};
use feature_history::{HistoryEvent, HistoryView};
use feature_response::{ResponseEvent, ResponseView};
use feature_runner::{RunnerEvent, RunnerView};
use feature_websocket::{WebSocketEvent, WebSocketView};
use gpui::{
    div, prelude::*, px, size, App, Bounds, Context, Entity, FocusHandle, KeyDownEvent,
    MouseButton, SharedString, Subscription, Window, WindowBounds, WindowOptions,
};
use nyawit_core::WsSessionHandle;

use crate::di::AppContainer;

mod di;
mod ui;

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

/// Seksi sidebar yang dipilih lewat navigation rail M3.
#[derive(Clone, Copy, PartialEq)]
enum SidebarSection {
    All,
    Collections,
    Runner,
    Environments,
    Cookies,
    History,
}

#[derive(Clone, Copy, PartialEq)]
enum SettingField {
    ProxyUrl,
    ProxyBypass,
    CustomCa,
    ClientCerts,
    GlobalVars,
    PromptVars,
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

struct Shell {
    theme: Theme,
    container: AppContainer,
    collections: Entity<CollectionsView>,
    runner: Entity<RunnerView>,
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
    custom_ca_text: String,
    client_certs_text: String,
    active_setting: Option<SettingField>,
    focus: FocusHandle,
    tabs: Vec<Tab>,
    active_tab: usize,
    settings: Settings,
    settings_open: bool,
    sidebar_section: SidebarSection,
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
        let theme = Theme::for_style(style_id_of(settings.theme_style));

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
        let environments = cx.new(|cx| {
            EnvironmentsView::new(theme, stored_envs, settings.active_environment.clone(), cx)
        });
        let history = cx.new(|_| HistoryView::new(theme, stored_history));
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
        let global_vars_text = variables_to_text(&settings.global_variables);
        let prompt_vars_text = variables_to_text(&settings.prompt_variables);
        let mut shell = Self {
            theme,
            container,
            collections,
            runner,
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
            custom_ca_text: settings.custom_ca_path.clone(),
            client_certs_text,
            active_setting: None,
            focus: cx.focus_handle(),
            tabs: Vec::new(),
            active_tab: 0,
            settings,
            settings_open: false,
            sidebar_section: SidebarSection::All,
            status_left: "siap".into(),
            status_right: "local-first".into(),
            _subscriptions: vec![
                sub_collections,
                sub_runner,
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
        shell.apply_dotenv(cx);
        shell.start_watcher_loop(cx);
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
                    self.grpc_call(index, &config, false, cx);
                }
                return;
            }
            RequestKind::Http | RequestKind::GraphQl => {}
        }
        // Jalur scripting: pre/post/tests script + assertion +
        // scope variabel lewat ScriptedRunner (core). Prompt
        // variable diambil dari field GUI Settings.
        let settings = self.settings.clone();
        let runner = self.container.scripted_runner.clone();
        let collection = self.collection_context.clone();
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
                    let mut state = runner.initial_state(&settings, &env, collection.as_ref(), "");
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
        let path_ref = std::path::Path::new(path);
        let result = match &self.container.import_collection {
            Some(uc) => uc.execute_path_and_save(path_ref),
            None => migration::import_path(path_ref),
        };
        match result {
            Ok(imported) => {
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
                self.status_left = format!("import gagal: {error}").into();
            }
        }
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
    fn start_watcher_loop(&mut self, cx: &mut Context<Self>) {
        if self.watcher.is_none() {
            return;
        }
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            entity.update(cx, |this, cx| {
                let event = this
                    .watcher
                    .as_ref()
                    .map_or_default(nyawit_core::DataWatcher::poll);
                if event.collections_changed {
                    this.refresh_collections(cx);
                    this.status_left = "collection berubah di disk — dimuat ulang".into();
                }
                if event.dotenv_changed {
                    this.apply_dotenv(cx);
                }
                if event.any() {
                    cx.notify();
                }
            });
        })
        .detach();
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
        let settings = self.settings.clone();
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
            let mut state = runner.initial_state(&settings, &env, Some(&collection), "");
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
        runner_view.update(cx, |view, cx| view.set_collections(collections, cx));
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
            SettingField::CustomCa => &mut self.custom_ca_text,
            SettingField::ClientCerts => &mut self.client_certs_text,
            SettingField::GlobalVars => &mut self.global_vars_text,
            SettingField::PromptVars => &mut self.prompt_vars_text,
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
        match event.keystroke.key.as_str() {
            "backspace" => {
                self.setting_text_mut(field).pop();
            }
            "enter" => {
                if matches!(
                    field,
                    SettingField::ClientCerts | SettingField::GlobalVars | SettingField::PromptVars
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
        self.persist_settings();
        self.status_left = "settings tersimpan".into();
    }

    /// Ganti style tema live: shell + semua fitur (termasuk tab)
    /// menerima tema baru, pilihan tersimpan ke settings.yaml.
    fn apply_style(&mut self, id: StyleId, cx: &mut Context<Self>) {
        self.settings.theme_style = theme_style_of(id);
        self.theme = Theme::for_style(id);
        let theme = self.theme;
        self.collections
            .update(cx, |view, cx| view.set_theme(theme, cx));
        self.runner.update(cx, |view, cx| view.set_theme(theme, cx));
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
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().expect("runtime tokio");
            runtime.block_on(async move {
                match websocket_transport.connect(&config).await {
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

    /// Navigation rail M3 (kiri) + drawer (seksi terpilih).
    /// Rail "Semua" menampilkan seluruh seksi seperti sebelumnya.
    #[allow(clippy::too_many_lines)]
    fn render_sidebar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let section = self.sidebar_section;
        let mut rail = div()
            .w(px(80.))
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .py_4()
            .bg(theme.surface_container_low)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(48.))
                    .rounded(px(theme.tokens().radius_card))
                    .bg(theme.primary_container)
                    .child(icon(
                        Icon::Bolt,
                        icon_size::LARGE,
                        theme.on_primary_container,
                    )),
            );
        rail = bordered_right(
            rail,
            theme.tokens().border_width.max(1.),
            theme.outline_variant,
        );
        for (id, icon_kind, label, candidate) in [
            ("rail-all", Icon::Layers, "Semua", SidebarSection::All),
            (
                "rail-collections",
                Icon::Folder,
                "Koleksi",
                SidebarSection::Collections,
            ),
            ("rail-runner", Icon::Play, "Runner", SidebarSection::Runner),
            (
                "rail-environments",
                Icon::Globe,
                "Env",
                SidebarSection::Environments,
            ),
            (
                "rail-cookies",
                Icon::Cookie,
                "Cookie",
                SidebarSection::Cookies,
            ),
            (
                "rail-history",
                Icon::History,
                "Riwayat",
                SidebarSection::History,
            ),
        ] {
            rail = rail.child(
                components::navigation_rail_item(
                    &theme,
                    id,
                    icon_kind,
                    label,
                    section == candidate,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.sidebar_section = candidate;
                        cx.notify();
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
        let mut drawer = div()
            .w(px(300.))
            .h_full()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .bg(theme.surface_container_low)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon(Icon::Bolt, icon_size::LARGE, theme.primary))
                    .child(
                        div()
                            .font_family(theme.tokens().label_font())
                            .text_size(typography::TITLE_LARGE.size)
                            .font_weight(theme.tokens().label_weight)
                            .text_color(theme.on_surface)
                            .child(SharedString::from(
                                theme.tokens().transform_label("Nyawit API"),
                            )),
                    ),
            )
            .child(components::divider(&theme));
        drawer = bordered_right(
            drawer,
            theme.tokens().border_width.max(1.),
            theme.outline_variant,
        );
        if matches!(section, SidebarSection::All | SidebarSection::Environments) {
            drawer = drawer.child(self.environments.clone());
        }
        if matches!(section, SidebarSection::All | SidebarSection::Collections) {
            drawer = drawer.child(self.collections.clone());
        }
        if matches!(section, SidebarSection::Runner) {
            drawer = drawer.child(self.runner.clone());
        }
        if !self.session.recent_collections.is_empty()
            && matches!(section, SidebarSection::All | SidebarSection::Collections)
        {
            drawer = drawer.child(div().text_sm().text_color(theme.text_muted).child(format!(
                "Terakhir dibuka: {}",
                self.session.recent_collections.join(", ")
            )));
        }
        if matches!(section, SidebarSection::All | SidebarSection::Cookies) {
            drawer = drawer.child(self.cookies.clone());
        }
        if matches!(section, SidebarSection::All | SidebarSection::History) {
            drawer = drawer.child(self.history.clone());
        }
        div().flex().h_full().child(rail).child(drawer)
    }

    fn render_tab_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut bar = div().flex().gap_2().items_center();
        for (index, tab) in self.tabs.iter().enumerate() {
            let (title, dirty) = {
                let editor = tab.editor.read(cx);
                (editor.title(), editor.is_dirty())
            };
            bar = bar.child(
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
            );
            bar = bar.child(
                components::icon_button(&theme, ("tab-close", index), Icon::Close).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| this.close_tab(index, cx)),
                ),
            );
        }
        bar.child(
            components::button(
                &theme,
                "tab-new",
                ButtonVariant::Tonal,
                Some(Icon::Plus),
                "Tab",
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.add_tab(cx);
                    this.active_tab = this.tabs.len() - 1;
                    cx.notify();
                }),
            ),
        )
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
        )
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
            SettingField::ProxyUrl | SettingField::ProxyBypass => Icon::Globe,
            SettingField::CustomCa | SettingField::ClientCerts => Icon::Key,
            SettingField::GlobalVars | SettingField::PromptVars => Icon::Code,
        });
        div().child(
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
        // Pemilih style tema: chip per style, klik = ganti live
        // (komponen semua fitur berubah) + tersimpan settings.yaml.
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
        let style_picker = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(components::section_title(
                &theme,
                Icon::Palette,
                "Style tema",
            ))
            .child(style_chips)
            .child(
                div()
                    .font_family(theme.tokens().label_font())
                    .text_size(typography::BODY_SMALL.size)
                    .text_color(theme.on_surface_variant)
                    .child(SharedString::from(theme.style_id.description())),
            );
        ui::settings_panel(&theme, self.settings.timeout_secs)
            .child(style_picker)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key))
            .child(
                div()
                    .flex()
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
                components::button(
                    &theme,
                    "proxy-mode",
                    ButtonVariant::Outlined,
                    Some(Icon::Globe),
                    format!(
                        "Proxy: {} (klik ganti off/manual/system)",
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
                "custom-ca",
                "CA kustom: path file PEM",
                &self.custom_ca_text.clone(),
                SettingField::CustomCa,
            ))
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
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let mut main_column = div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(self.render_tab_bar(cx));
        if self.settings_open {
            main_column = main_column.child(self.render_settings(cx));
        }
        if let Some(tab) = self.tabs.get(self.active_tab) {
            main_column = main_column.child(tab.editor.clone());
            main_column = match tab.kind {
                RequestKind::WebSocket => main_column.child(tab.websocket.clone()),
                RequestKind::Grpc => main_column.child(tab.grpc.clone()),
                RequestKind::Http | RequestKind::GraphQl => main_column.child(tab.response.clone()),
            };
        }

        // Akar jendela = backdrop style aktif (aurora/scanline/
        // kertas/wash/polos), isi ditambahkan sesudahnya.
        theme
            .style()
            .backdrop(&theme)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .child(self.render_sidebar(cx))
                    .child(main_column),
            )
            .child(ui::status_bar(
                &theme,
                self.status_left.clone(),
                self.status_right.clone(),
            ))
    }
}

fn main() {
    nyawit_core::logging::init();
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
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
