//! feature-collections: sidebar pohon collection bersarang.
//!
//! Pohon collection -> folder (bersarang, expand/collapse) ->
//! request, CRUD + clone + copy/paste + geser naik/turun +
//! pindah folder (pengganti drag-drop GPUI), pencarian sidebar,
//! filter tag, dan panel settings collection/folder
//! (auth/headers/vars/script/tests/assertions/docs Markdown).
//! Mutasi memakai operasi murni `domain::tree`; shell menyimpan
//! hasil lewat event `Changed`.

use std::collections::BTreeSet;

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::Icon;
use ::ui::Theme;
use domain::auth::{auth_from_lines, auth_to_lines};
use domain::models::{
    folder_leaf, ApiRequest, Auth, ClientCert, Collection, CollectionProxy, Header, Method,
    ProtobufSettings, ProxyMode, RequestPreset,
};
use domain::response_tools::{
    headers_from_bulk, headers_to_bulk, html_to_text, markdown_blocks, MdBlock,
};
use domain::scripting::Variable;
use domain::tree::{self, request_matches, TreeClipboard};
use gpui::{
    div, prelude::*, px, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton,
    SharedString, Window,
};

mod ui;

pub enum CollectionsEvent {
    /// Request terpilih + collection-nya (inheritance untuk runner).
    Selected(Box<ApiRequest>, Box<Collection>),
    ImportCollection(String),
    /// Minta shell membuka pemilih file native untuk import.
    PickImportFile,
    ExportCollection(String),
    /// Collection berubah (CRUD/settings); `previous_name` terisi
    /// bila nama berubah agar shell menghapus file lama.
    Changed {
        collection: Box<Collection>,
        previous_name: Option<String>,
    },
    DeletedCollection(String),
    /// Buka Collection App HTML di browser sistem (judul, HTML).
    OpenCollectionApp(String, String),
    /// Periksa pembaruan spec `OpenAPI` collection ini (diff saja).
    OpenApiCheck(String),
    /// Sinkronkan collection ini dari sumber `OpenAPI`-nya.
    OpenApiSync(String),
}

#[derive(Clone, PartialEq)]
enum Node {
    Collection(usize),
    Folder(usize, String),
    Request(usize, usize),
}

#[derive(Clone, Copy, PartialEq)]
enum ActiveField {
    None,
    Search,
    Import,
    Rename,
    SettingsAuth,
    SettingsHeaders,
    SettingsVars,
    SettingsPre,
    SettingsPost,
    SettingsTests,
    SettingsAssertions,
    SettingsDocs,
    SettingsPresets,
    SettingsAdvanced,
    SettingsApp,
}

#[derive(Clone, Copy, PartialEq)]
enum SettingsTab {
    Auth,
    Headers,
    Vars,
    Script,
    Tests,
    Docs,
    Advanced,
}

struct SettingsState {
    collection: usize,
    folder: Option<String>,
    tab: SettingsTab,
    auth_text: String,
    headers_text: String,
    vars_text: String,
    pre_text: String,
    post_text: String,
    tests_text: String,
    assertions_text: String,
    docs_text: String,
    presets_text: String,
    advanced_text: String,
    app_text: String,
}

pub struct CollectionsView {
    theme: Theme,
    collections: Vec<Collection>,
    expanded: BTreeSet<String>,
    selected: Option<Node>,
    search: String,
    tag_filter: Option<String>,
    clipboard: Option<TreeClipboard>,
    import_path: String,
    rename_text: String,
    renaming: bool,
    settings: Option<SettingsState>,
    active: ActiveField,
    status: String,
    focus: FocusHandle,
}

impl CollectionsView {
    /// Ganti style tema live dari shell (Settings): tema baru
    /// membawa palet + kontrak komponen style terpilih.
    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    pub fn new(theme: Theme, collections: Vec<Collection>, cx: &mut Context<Self>) -> Self {
        let expanded = (0..collections.len())
            .map(|index| format!("{index}:"))
            .collect();
        Self {
            theme,
            collections,
            expanded,
            selected: None,
            search: String::new(),
            tag_filter: None,
            clipboard: None,
            import_path: String::new(),
            rename_text: String::new(),
            renaming: false,
            settings: None,
            active: ActiveField::None,
            status: String::new(),
            focus: cx.focus_handle(),
        }
    }

    pub fn set_collections(&mut self, collections: Vec<Collection>, cx: &mut Context<Self>) {
        self.collections = collections;
        for index in 0..self.collections.len() {
            self.expanded.insert(format!("{index}:"));
        }
        cx.notify();
    }

    pub fn focus_handle(&self) -> gpui::FocusHandle {
        self.focus.clone()
    }

    /// Fokus field pencarian sidebar (Ctrl+F dari shell).
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active = ActiveField::Search;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Fokus field import (Ctrl+O dari shell).
    pub fn focus_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active = ActiveField::Import;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn emit_changed(&self, index: usize, previous_name: Option<String>, cx: &mut Context<Self>) {
        if let Some(collection) = self.collections.get(index) {
            cx.emit(CollectionsEvent::Changed {
                collection: Box::new(collection.clone()),
                previous_name,
            });
        }
    }

    fn active_text_mut(&mut self) -> Option<&mut String> {
        match self.active {
            ActiveField::Search => Some(&mut self.search),
            ActiveField::Import => Some(&mut self.import_path),
            ActiveField::Rename => Some(&mut self.rename_text),
            ActiveField::SettingsAuth => self.settings.as_mut().map(|s| &mut s.auth_text),
            ActiveField::SettingsHeaders => self.settings.as_mut().map(|s| &mut s.headers_text),
            ActiveField::SettingsVars => self.settings.as_mut().map(|s| &mut s.vars_text),
            ActiveField::SettingsPre => self.settings.as_mut().map(|s| &mut s.pre_text),
            ActiveField::SettingsPost => self.settings.as_mut().map(|s| &mut s.post_text),
            ActiveField::SettingsTests => self.settings.as_mut().map(|s| &mut s.tests_text),
            ActiveField::SettingsAssertions => {
                self.settings.as_mut().map(|s| &mut s.assertions_text)
            }
            ActiveField::SettingsDocs => self.settings.as_mut().map(|s| &mut s.docs_text),
            ActiveField::SettingsPresets => self.settings.as_mut().map(|s| &mut s.presets_text),
            ActiveField::SettingsAdvanced => self.settings.as_mut().map(|s| &mut s.advanced_text),
            ActiveField::SettingsApp => self.settings.as_mut().map(|s| &mut s.app_text),
            ActiveField::None => None,
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        // Panah atas/bawah + Enter: navigasi daftar request
        // (putaran poles A); Ctrl+V tempel ke field aktif.
        if (event.keystroke.modifiers.control || event.keystroke.modifiers.platform) && key == "v" {
            if let Some(pasted) = cx.read_from_clipboard().and_then(|item| item.text()) {
                if let Some(text) = self.active_text_mut() {
                    text.push_str(&pasted);
                }
            }
            cx.notify();
            return;
        }
        if matches!(key, "up" | "down")
            && matches!(self.active, ActiveField::None | ActiveField::Search)
        {
            let nodes: Vec<Node> = self
                .collections
                .iter()
                .enumerate()
                .flat_map(|(index, collection)| {
                    (0..collection.requests.len()).map(move |request| Node::Request(index, request))
                })
                .collect();
            if !nodes.is_empty() {
                let current = self
                    .selected
                    .as_ref()
                    .and_then(|selected| nodes.iter().position(|node| node == selected));
                let next = match (key, current) {
                    ("down", Some(index)) => (index + 1).min(nodes.len() - 1),
                    ("down", None) => 0,
                    (_, Some(index)) => index.saturating_sub(1),
                    (_, None) => nodes.len() - 1,
                };
                self.selected = Some(nodes[next].clone());
            }
            cx.notify();
            return;
        }
        match key {
            "escape" => {
                self.active = ActiveField::None;
                self.renaming = false;
            }
            "backspace" => {
                if let Some(text) = self.active_text_mut() {
                    text.pop();
                }
            }
            "enter" => match self.active {
                ActiveField::Import => {
                    if !self.import_path.trim().is_empty() {
                        cx.emit(CollectionsEvent::ImportCollection(
                            self.import_path.trim().to_string(),
                        ));
                    }
                }
                ActiveField::Rename => self.apply_rename(cx),
                ActiveField::Search | ActiveField::None => {
                    if let Some(Node::Request(index, request_index)) = self.selected.clone() {
                        if let Some(collection) = self.collections.get(index).cloned() {
                            if let Some(request) = collection.requests.get(request_index).cloned() {
                                cx.emit(CollectionsEvent::Selected(
                                    Box::new(request),
                                    Box::new(collection),
                                ));
                            }
                        }
                    }
                }
                _ => {
                    if let Some(text) = self.active_text_mut() {
                        text.push('\n');
                    }
                }
            },
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    if !event.keystroke.modifiers.control && !event.keystroke.modifiers.platform {
                        if let Some(target) = self.active_text_mut() {
                            target.push_str(text);
                        }
                    }
                }
            }
        }
        cx.notify();
    }

    fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rename_text = match &self.selected {
            Some(Node::Collection(index)) => self
                .collections
                .get(*index)
                .map_or_default(|c| c.name.clone()),
            Some(Node::Folder(_, path)) => folder_leaf(path).to_string(),
            Some(Node::Request(index, request)) => self
                .collections
                .get(*index)
                .and_then(|c| c.requests.get(*request))
                .map_or_default(|r| r.name.clone()),
            None => String::new(),
        };
        self.renaming = true;
        self.active = ActiveField::Rename;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn apply_rename(&mut self, cx: &mut Context<Self>) {
        let name = self.rename_text.clone();
        match self.selected.clone() {
            Some(Node::Collection(index)) => {
                let previous = self.collections.get(index).map(|c| c.name.clone());
                match tree::rename_collection(&mut self.collections, index, &name) {
                    Ok(new_name) => {
                        self.status = format!("collection menjadi {new_name}");
                        self.emit_changed(index, previous, cx);
                    }
                    Err(error) => self.status = error,
                }
            }
            Some(Node::Folder(index, path)) => {
                if let Some(collection) = self.collections.get_mut(index) {
                    match collection.rename_folder(&path, &name) {
                        Ok(new_path) => {
                            self.selected = Some(Node::Folder(index, new_path));
                            self.emit_changed(index, None, cx);
                        }
                        Err(error) => self.status = error,
                    }
                }
            }
            Some(Node::Request(index, request)) => {
                if let Some(collection) = self.collections.get_mut(index) {
                    match collection.rename_request(request, &name) {
                        Ok(_) => self.emit_changed(index, None, cx),
                        Err(error) => self.status = error,
                    }
                }
            }
            None => {}
        }
        self.renaming = false;
        self.active = ActiveField::None;
        cx.notify();
    }

    fn open_settings(&mut self, index: usize, folder: Option<&str>, cx: &mut Context<Self>) {
        let Some(collection) = self.collections.get(index) else {
            return;
        };
        let state = match folder {
            None => SettingsState {
                collection: index,
                folder: None,
                tab: SettingsTab::Auth,
                auth_text: format!(
                    "type={}\n{}",
                    collection.auth.kind_name(),
                    auth_to_lines(&collection.auth)
                ),
                headers_text: headers_to_bulk(&collection.headers),
                vars_text: vars_to_text(&collection.variables),
                pre_text: collection.pre_request_script.clone(),
                post_text: collection.post_response_script.clone(),
                tests_text: collection.tests_script.clone(),
                assertions_text: domain::assertions_to_lines(&collection.assertions),
                docs_text: collection.docs.clone(),
                presets_text: presets_to_text(&collection.presets),
                advanced_text: advanced_to_text(collection),
                app_text: collection.app_html.clone(),
            },
            Some(path) => {
                let Some(folder) = collection.folders.iter().find(|f| f.name == path) else {
                    return;
                };
                SettingsState {
                    collection: index,
                    folder: Some(path.to_string()),
                    tab: SettingsTab::Auth,
                    auth_text: format!(
                        "type={}\n{}",
                        folder.auth.kind_name(),
                        auth_to_lines(&folder.auth)
                    ),
                    headers_text: headers_to_bulk(&folder.headers),
                    vars_text: vars_to_text(&folder.variables),
                    pre_text: folder.pre_request_script.clone(),
                    post_text: folder.post_response_script.clone(),
                    tests_text: folder.tests_script.clone(),
                    assertions_text: domain::assertions_to_lines(&folder.assertions),
                    docs_text: folder.docs.clone(),
                    presets_text: String::new(),
                    advanced_text: String::new(),
                    app_text: String::new(),
                }
            }
        };
        self.settings = Some(state);
        self.active = ActiveField::SettingsAuth;
        cx.notify();
    }

    fn save_settings(&mut self, cx: &mut Context<Self>) {
        let Some(state) = &self.settings else {
            return;
        };
        let index = state.collection;
        let folder_path = state.folder.clone();
        let mut lines = state.auth_text.lines();
        let kind = lines
            .next()
            .and_then(|line| line.split_once('='))
            .map_or("inherit", |(_, kind)| kind.trim())
            .to_string();
        let rest = lines.collect::<Vec<_>>().join("\n");
        let auth = auth_from_lines(&kind, &rest);
        let headers = headers_from_bulk(&state.headers_text);
        let variables = vars_from_text(&state.vars_text);
        let pre = state.pre_text.clone();
        let post = state.post_text.clone();
        let tests = state.tests_text.clone();
        let assertions = domain::assertions_from_lines(&state.assertions_text);
        let docs = state.docs_text.clone();
        let presets = presets_from_text(&state.presets_text);
        let advanced = state.advanced_text.clone();
        let app_html = state.app_text.clone();
        if let Some(collection) = self.collections.get_mut(index) {
            match &folder_path {
                None => {
                    collection.auth = auth;
                    collection.headers = headers;
                    collection.variables = variables;
                    collection.pre_request_script = pre;
                    collection.post_response_script = post;
                    collection.tests_script = tests;
                    collection.assertions = assertions;
                    collection.docs = docs;
                    collection.presets = presets;
                    apply_advanced_text(collection, &advanced);
                    collection.app_html = app_html;
                }
                Some(path) => {
                    if let Some(folder) = collection.folders.iter_mut().find(|f| &f.name == path) {
                        folder.auth = auth;
                        folder.headers = headers;
                        folder.variables = variables;
                        folder.pre_request_script = pre;
                        folder.post_response_script = post;
                        folder.tests_script = tests;
                        folder.assertions = assertions;
                        folder.docs = docs;
                    }
                }
            }
            self.status = "settings tersimpan".to_string();
            self.emit_changed(index, None, cx);
        }
        cx.notify();
    }

    fn use_first_preset(&mut self, cx: &mut Context<Self>) {
        // Preset dari teks yang sedang diedit (belum tentu tersimpan).
        let Some(state) = &self.settings else {
            return;
        };
        let presets = presets_from_text(&state.presets_text);
        let Some(preset) = presets.first() else {
            self.status = "belum ada preset; tulis satu baris preset dulu".to_string();
            cx.notify();
            return;
        };
        let request = preset.to_request();
        if let Some(collection) = self.collections.get(state.collection).cloned() {
            cx.emit(CollectionsEvent::Selected(
                Box::new(request),
                Box::new(collection),
            ));
        }
        cx.notify();
    }

    fn filtering(&self) -> bool {
        !self.search.trim().is_empty() || self.tag_filter.is_some()
    }
}

fn presets_to_text(presets: &[RequestPreset]) -> String {
    presets
        .iter()
        .map(|preset| {
            let headers = preset
                .headers
                .iter()
                .map(|header| format!("{}: {}", header.name, header.value))
                .collect::<Vec<_>>()
                .join("; ");
            format!(
                "{} | {} | {} | {}",
                preset.name,
                preset
                    .method
                    .map_or_else(|| "GET".to_string(), |m| m.to_string()),
                preset.url,
                headers
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn presets_from_text(text: &str) -> Vec<RequestPreset> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let mut parts = line.splitn(4, '|');
            let name = parts.next()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            let method = parts
                .next()
                .and_then(|part| part.trim().parse::<Method>().ok());
            let url = parts.next().map_or_default(|part| part.trim().to_string());
            let headers = parts.next().map_or_default(|part| {
                part.split(';')
                    .filter_map(|header| {
                        let (name, value) = header.split_once(':')?;
                        if name.trim().is_empty() {
                            None
                        } else {
                            Some(Header::new(name.trim(), value.trim()))
                        }
                    })
                    .collect()
            });
            Some(RequestPreset {
                name,
                method,
                url,
                headers,
                auth: Auth::Inherit,
                body: domain::models::RequestBody::None,
            })
        })
        .collect()
}

fn advanced_to_text(collection: &Collection) -> String {
    let mut lines = Vec::new();
    for path in &collection.protobuf.proto_paths {
        lines.push(format!("proto={path}"));
    }
    for dir in &collection.protobuf.import_dirs {
        lines.push(format!("proto-import={dir}"));
    }
    if let Some(proxy) = &collection.proxy {
        lines.push(format!("proxy-mode={}", proxy.mode.label()));
        if !proxy.url.is_empty() {
            lines.push(format!("proxy-url={}", proxy.url));
        }
        if !proxy.bypass.is_empty() {
            lines.push(format!("proxy-bypass={}", proxy.bypass));
        }
        if !proxy.pac_url.is_empty() {
            lines.push(format!("proxy-pac={}", proxy.pac_url));
        }
    }
    for cert in &collection.client_certs {
        if cert.passphrase.is_empty() {
            lines.push(format!("cert={}={}", cert.host, cert.cert_path));
        } else {
            lines.push(format!(
                "cert={}={}|{}",
                cert.host, cert.cert_path, cert.passphrase
            ));
        }
    }
    if !collection.custom_ca_path.is_empty() {
        lines.push(format!("ca={}", collection.custom_ca_path));
    }
    if let Some(sync) = &collection.openapi {
        if !sync.source.is_empty() {
            lines.push(format!("openapi={}", sync.source));
        }
    }
    lines.join("\n")
}

fn apply_advanced_text(collection: &mut Collection, text: &str) {
    let mut protobuf = ProtobufSettings::default();
    let mut proxy: Option<CollectionProxy> = None;
    let mut certs = Vec::new();
    let mut ca = String::new();
    let mut openapi_source: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "proto" if !value.is_empty() => protobuf.proto_paths.push(value.to_string()),
            "proto-import" if !value.is_empty() => {
                protobuf.import_dirs.push(value.to_string());
            }
            "proxy-mode" => {
                let mode = match value.to_ascii_lowercase().as_str() {
                    "manual" => ProxyMode::Manual,
                    "system" => ProxyMode::System,
                    "pac" => ProxyMode::Pac,
                    _ => ProxyMode::Off,
                };
                proxy.get_or_insert_with(CollectionProxy::default).mode = mode;
            }
            "proxy-url" => {
                proxy.get_or_insert_with(CollectionProxy::default).url = value.to_string();
            }
            "proxy-bypass" => {
                proxy.get_or_insert_with(CollectionProxy::default).bypass = value.to_string();
            }
            "proxy-pac" => {
                proxy.get_or_insert_with(CollectionProxy::default).pac_url = value.to_string();
            }
            "cert" => {
                if let Some((host, rest)) = value.split_once('=') {
                    let (path, passphrase) = match rest.split_once('|') {
                        Some((path, passphrase)) => (path.trim(), passphrase.trim()),
                        None => (rest.trim(), ""),
                    };
                    if !host.trim().is_empty() && !path.is_empty() {
                        certs.push(ClientCert {
                            host: host.trim().to_string(),
                            cert_path: path.to_string(),
                            passphrase: passphrase.to_string(),
                        });
                    }
                }
            }
            "ca" => ca = value.to_string(),
            "openapi" => openapi_source = Some(value.to_string()),
            _ => {}
        }
    }
    collection.protobuf = protobuf;
    collection.proxy = proxy;
    collection.client_certs = certs;
    collection.custom_ca_path = ca;
    if let Some(source) = openapi_source {
        match &mut collection.openapi {
            Some(sync) => sync.source = source,
            None => {
                collection.openapi = Some(domain::spec::OpenApiSync {
                    source,
                    ..domain::spec::OpenApiSync::default()
                });
            }
        }
    }
}

fn vars_to_text(vars: &[Variable]) -> String {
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
}

fn vars_from_text(text: &str) -> Vec<Variable> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (name, value) = line.split_once('=')?;
            let (secret, name) = match name.trim().strip_prefix('!') {
                Some(stripped) => (true, stripped),
                None => (false, name.trim()),
            };
            if name.is_empty() {
                return None;
            }
            Some(Variable {
                name: name.to_string(),
                value: value.trim().to_string(),
                secret,
                enabled: true,
            })
        })
        .collect()
}

impl EventEmitter<CollectionsEvent> for CollectionsView {}

impl CollectionsView {
    fn small_button(
        &self,
        id: String,
        icon_kind: Icon,
        label: impl Into<SharedString>,
    ) -> gpui::Stateful<gpui::Div> {
        components::button(&self.theme, id, ButtonVariant::Text, Some(icon_kind), label)
    }

    #[allow(clippy::too_many_lines)]
    fn render_actions(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let theme = self.theme;
        let selected = self.selected.clone()?;
        let mut row = div().flex().flex_wrap().gap_1().w_full().min_w_0();
        match selected {
            Node::Collection(index) => {
                row = row
                    .child(
                        self.small_button(format!("act-folder-{index}"), Icon::Folder, "+Folder")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(collection) = this.collections.get_mut(index) {
                                        if let Ok(path) =
                                            collection.create_folder(None, "Folder baru")
                                        {
                                            this.selected = Some(Node::Folder(index, path));
                                        }
                                        this.emit_changed(index, None, cx);
                                    }
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        self.small_button(format!("act-req-{index}"), Icon::Plus, "+Request")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(collection) = this.collections.get_mut(index) {
                                        let request =
                                            collection.create_request(None, "Request baru");
                                        this.selected = Some(Node::Request(index, request));
                                        this.emit_changed(index, None, cx);
                                    }
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        self.small_button(
                            format!("act-settings-{index}"),
                            Icon::Settings,
                            "Settings",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.open_settings(index, None, cx);
                                window.focus(&this.focus, cx);
                            }),
                        ),
                    )
                    .child(
                        self.small_button(format!("act-export-{index}"), Icon::Export, "Export")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(collection) = this.collections.get(index) {
                                        cx.emit(CollectionsEvent::ExportCollection(
                                            collection.name.clone(),
                                        ));
                                    }
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        self.small_button(format!("act-clone-{index}"), Icon::Copy, "Clone")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Ok(name) =
                                        tree::clone_collection(&mut this.collections, index)
                                    {
                                        let cloned = this.collections.len() - 1;
                                        this.status = format!("collection {name} dibuat");
                                        this.emit_changed(cloned, None, cx);
                                    }
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        self.small_button(format!("act-rename-{index}"), Icon::Edit, "Rename")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| this.start_rename(window, cx)),
                            ),
                    )
                    .child(
                        self.small_button(format!("act-delete-{index}"), Icon::Trash, "Hapus")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Ok(deleted) =
                                        tree::delete_collection(&mut this.collections, index)
                                    {
                                        this.selected = None;
                                        this.status =
                                            format!("collection {} dihapus", deleted.name);
                                        cx.emit(CollectionsEvent::DeletedCollection(deleted.name));
                                    }
                                    cx.notify();
                                }),
                            ),
                    );
                if self.clipboard.is_some() {
                    row = row.child(
                        self.small_button(format!("act-paste-{index}"), Icon::Copy, "Paste")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let (Some(clipboard), Some(collection)) =
                                        (this.clipboard.clone(), this.collections.get_mut(index))
                                    {
                                        let _ = collection.paste(&clipboard, None);
                                        this.emit_changed(index, None, cx);
                                    }
                                    cx.notify();
                                }),
                            ),
                    );
                }
            }
            Node::Folder(index, path) => {
                let path_add = path.clone();
                let path_req = path.clone();
                let path_settings = path.clone();
                let path_clone = path.clone();
                let path_copy = path.clone();
                let path_delete = path.clone();
                let path_up = path.clone();
                let path_down = path.clone();
                let path_paste = path.clone();
                row = row
                    .child(
                        self.small_button(
                            format!("act-sub-{index}-{path}"),
                            Icon::Folder,
                            "+Subfolder",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    if let Ok(created) =
                                        collection.create_folder(Some(&path_add), "Folder baru")
                                    {
                                        this.expanded.insert(format!("{index}:{path_add}"));
                                        this.selected = Some(Node::Folder(index, created));
                                    }
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-freq-{index}-{path}"),
                            Icon::Plus,
                            "+Request",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    let request =
                                        collection.create_request(Some(&path_req), "Request baru");
                                    this.expanded.insert(format!("{index}:{path_req}"));
                                    this.selected = Some(Node::Request(index, request));
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-fsettings-{index}-{path}"),
                            Icon::Settings,
                            "Settings",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.open_settings(index, Some(&path_settings), cx);
                                window.focus(&this.focus, cx);
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-fclone-{index}-{path}"),
                            Icon::Copy,
                            "Clone",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    let _ = collection.clone_folder(&path_clone);
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(format!("act-fcopy-{index}-{path}"), Icon::Copy, "Copy")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(collection) = this.collections.get(index) {
                                        this.clipboard = collection.copy_folder(&path_copy).ok();
                                        this.status = "folder disalin".to_string();
                                    }
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        self.small_button(
                            format!("act-fup-{index}-{path}"),
                            Icon::ChevronDown,
                            "Naik",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    collection.move_folder(&path_up, -1);
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-fdown-{index}-{path}"),
                            Icon::ChevronDown,
                            "Turun",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    collection.move_folder(&path_down, 1);
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-frename-{index}-{path}"),
                            Icon::Edit,
                            "Rename",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| this.start_rename(window, cx)),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-fdelete-{index}-{path}"),
                            Icon::Trash,
                            "Hapus",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    let (folders, moved) = collection.delete_folder(&path_delete);
                                    this.status = format!(
                                        "{folders} folder dihapus, {moved} request pindah ke induk"
                                    );
                                    this.selected = Some(Node::Collection(index));
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    );
                if self.clipboard.is_some() {
                    row = row.child(
                        self.small_button(
                            format!("act-fpaste-{index}-{path}"),
                            Icon::Copy,
                            "Paste",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let (Some(clipboard), Some(collection)) =
                                    (this.clipboard.clone(), this.collections.get_mut(index))
                                {
                                    let _ = collection.paste(&clipboard, Some(&path_paste));
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    );
                }
            }
            Node::Request(index, request) => {
                row = row
                    .child(
                        self.small_button(
                            format!("act-rclone-{index}-{request}"),
                            Icon::Copy,
                            "Clone",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    let _ = collection.clone_request(request);
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-rcopy-{index}-{request}"),
                            Icon::Copy,
                            "Copy",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get(index) {
                                    this.clipboard = collection.copy_request(request).ok();
                                    this.status = "request disalin".to_string();
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-rup-{index}-{request}"),
                            Icon::ChevronDown,
                            "Naik",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    collection.move_request(request, -1);
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-rdown-{index}-{request}"),
                            Icon::ChevronDown,
                            "Turun",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    collection.move_request(request, 1);
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-rrename-{index}-{request}"),
                            Icon::Edit,
                            "Rename",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| this.start_rename(window, cx)),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-rdelete-{index}-{request}"),
                            Icon::Trash,
                            "Hapus",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    let _ = collection.delete_request(request);
                                    this.selected = Some(Node::Collection(index));
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    );
                // Menu pindah folder: chip akar + semua folder.
                if let Some(collection) = self.collections.get(index) {
                    let mut move_row = div().flex().flex_wrap().gap_1().w_full().min_w_0().child(
                        div()
                            .text_sm()
                            .text_color(theme.text_muted)
                            .child("Pindah ke:"),
                    );
                    let mut targets: Vec<Option<String>> = vec![None];
                    targets.extend(collection.folder_paths_sorted().into_iter().map(Some));
                    for (target_index, target) in targets.into_iter().enumerate() {
                        let label = target.clone().unwrap_or_else(|| "(akar)".to_string());
                        move_row = move_row.child(
                            components::filter_chip(
                                &theme,
                                format!("move-{index}-{request}-{target_index}"),
                                label,
                                false,
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(collection) = this.collections.get_mut(index) {
                                        let _ = collection
                                            .move_request_to_folder(request, target.as_deref());
                                        this.selected = Some(Node::Collection(index));
                                        this.emit_changed(index, None, cx);
                                    }
                                    cx.notify();
                                }),
                            ),
                        );
                    }
                    row = row.child(move_row);
                }
            }
        }
        Some(row)
    }

    fn render_request_row(
        &self,
        cx: &mut Context<Self>,
        index: usize,
        request_index: usize,
        depth: usize,
    ) -> gpui::Div {
        let theme = self.theme;
        let Some(request) = self
            .collections
            .get(index)
            .and_then(|c| c.requests.get(request_index))
        else {
            return div();
        };
        let selected = self.selected == Some(Node::Request(index, request_index));
        let tags = if request.tags.is_empty() {
            String::new()
        } else {
            format!(
                " [{}]",
                request
                    .tags
                    .iter()
                    .map(|tag| format!("#{tag}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        };
        div()
            .w_full()
            .min_w_0()
            .pl(px(16.0
                * f32::from(
                    u16::try_from(depth.min(6)).unwrap_or(u16::MAX),
                )))
            .child(
                ui::tree_item(
                    &theme,
                    format!("request-{index}-{request_index}"),
                    Some(&request.method.to_string()),
                    format!("{}{tags}", request.name),
                    selected,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.selected = Some(Node::Request(index, request_index));
                        if let Some(collection) = this.collections.get(index).cloned() {
                            if let Some(request) = collection.requests.get(request_index).cloned() {
                                cx.emit(CollectionsEvent::Selected(
                                    Box::new(request),
                                    Box::new(collection),
                                ));
                            }
                        }
                        cx.notify();
                    }),
                ),
            )
    }

    fn render_folder(
        &self,
        cx: &mut Context<Self>,
        index: usize,
        parent: Option<&str>,
        depth: usize,
    ) -> gpui::Div {
        let theme = self.theme;
        let mut column = div().flex().flex_col().gap_1();
        let Some(collection) = self.collections.get(index) else {
            return column;
        };
        let folders: Vec<String> = collection
            .child_folders(parent)
            .iter()
            .map(|folder| folder.name.clone())
            .collect();
        for path in folders {
            let key = format!("{index}:{path}");
            let expanded = self.expanded.contains(&key);
            let selected = self.selected == Some(Node::Folder(index, path.clone()));
            let toggle_path = path.clone();
            let select_path = path.clone();
            column = column.child(
                div()
                    .w_full()
                    .min_w_0()
                    .pl(px(16.0
                        * f32::from(
                            u16::try_from(depth.min(6)).unwrap_or(u16::MAX),
                        )))
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            format!("toggle-{index}-{path}"),
                            if expanded {
                                Icon::ChevronDown
                            } else {
                                Icon::ChevronRight
                            },
                            "Buka/tutup",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                let key = format!("{index}:{toggle_path}");
                                if !this.expanded.remove(&key) {
                                    this.expanded.insert(key);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            ui::tree_item(
                                &theme,
                                format!("folder-{index}-{path}"),
                                None,
                                folder_leaf(&path).to_string(),
                                selected,
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.selected = Some(Node::Folder(index, select_path.clone()));
                                    cx.notify();
                                }),
                            ),
                        ),
                    ),
            );
            if expanded {
                column = column.child(self.render_folder(cx, index, Some(&path), depth + 1));
                let requests: Vec<usize> = collection
                    .requests_in(Some(&path))
                    .iter()
                    .map(|(request_index, _)| *request_index)
                    .collect();
                for request_index in requests {
                    column =
                        column.child(self.render_request_row(cx, index, request_index, depth + 1));
                }
            }
        }
        column
    }

    fn settings_field(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: ActiveField,
        supporting: &'static str,
    ) -> gpui::Div {
        let theme = self.theme;
        let mut spec = TextField::new(label, value, self.active == field);
        spec.leading = Some(Icon::Settings);
        spec.supporting = Some(supporting);
        div().w_full().min_w_0().child(
            components::outlined_text_field(&theme, id, &spec).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.active = field;
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
        )
    }

    #[allow(clippy::too_many_lines)]
    fn render_settings(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let theme = self.theme;
        let state = self.settings.as_ref()?;
        let title = match &state.folder {
            None => "Settings collection".to_string(),
            Some(path) => format!("Settings folder {path}"),
        };
        let mut panel = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .child(ui::section_title(&theme, &title));
        let mut tabs = div().flex().flex_wrap().gap_1();
        for (id, label, tab) in [
            ("set-tab-auth", "Auth", SettingsTab::Auth),
            ("set-tab-headers", "Headers", SettingsTab::Headers),
            ("set-tab-vars", "Vars", SettingsTab::Vars),
            ("set-tab-script", "Script", SettingsTab::Script),
            ("set-tab-tests", "Tests", SettingsTab::Tests),
            ("set-tab-docs", "Docs", SettingsTab::Docs),
            ("set-tab-advanced", "Lanjutan", SettingsTab::Advanced),
        ] {
            tabs = tabs.child(
                components::filter_chip(&theme, id, label, state.tab == tab).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        if let Some(settings) = &mut this.settings {
                            settings.tab = tab;
                        }
                        this.active = match tab {
                            SettingsTab::Auth => ActiveField::SettingsAuth,
                            SettingsTab::Headers => ActiveField::SettingsHeaders,
                            SettingsTab::Vars => ActiveField::SettingsVars,
                            SettingsTab::Script => ActiveField::SettingsPre,
                            SettingsTab::Tests => ActiveField::SettingsTests,
                            SettingsTab::Docs => ActiveField::SettingsDocs,
                            SettingsTab::Advanced => ActiveField::SettingsPresets,
                        };
                        window.focus(&this.focus, cx);
                        cx.notify();
                    }),
                ),
            );
        }
        panel = panel.child(tabs);
        panel = match state.tab {
            SettingsTab::Auth => panel.child(self.settings_field(
                cx,
                "set-auth",
                "Auth (type=inherit|none|bearer|basic|... lalu kunci=nilai)",
                &state.auth_text.clone(),
                ActiveField::SettingsAuth,
                "Inherit = ikut folder induk/collection",
            )),
            SettingsTab::Headers => panel.child(self.settings_field(
                cx,
                "set-headers",
                "Headers warisan (Nama: nilai per baris)",
                &state.headers_text.clone(),
                ActiveField::SettingsHeaders,
                "Header request menang bila nama sama",
            )),
            SettingsTab::Vars => panel.child(self.settings_field(
                cx,
                "set-vars",
                "Variabel (kunci=nilai, !kunci = secret)",
                &state.vars_text.clone(),
                ActiveField::SettingsVars,
                "Scope folder/collection untuk {{variabel}} + bru.*",
            )),
            SettingsTab::Script => panel
                .child(self.settings_field(
                    cx,
                    "set-pre",
                    "Pre-request script bru.*",
                    &state.pre_text.clone(),
                    ActiveField::SettingsPre,
                    "Jalan collection -> folder -> request",
                ))
                .child(self.settings_field(
                    cx,
                    "set-post",
                    "Post-response script bru.*",
                    &state.post_text.clone(),
                    ActiveField::SettingsPost,
                    "Jalan request -> folder -> collection",
                )),
            SettingsTab::Tests => panel
                .child(self.settings_field(
                    cx,
                    "set-tests",
                    "Tests script test/expect",
                    &state.tests_text.clone(),
                    ActiveField::SettingsTests,
                    "Diwarisi semua request di dalamnya",
                ))
                .child(self.settings_field(
                    cx,
                    "set-assertions",
                    "Assertions no-code (satu per baris)",
                    &state.assertions_text.clone(),
                    ActiveField::SettingsAssertions,
                    "status == 200 | body contains x | time < 1000",
                )),
            SettingsTab::Docs => {
                let mut docs_panel = panel.child(self.settings_field(
                    cx,
                    "set-docs",
                    "Docs Markdown",
                    &state.docs_text.clone(),
                    ActiveField::SettingsDocs,
                    "# Judul, - list, ```kode```, > kutip",
                ));
                for block in markdown_blocks(&state.docs_text) {
                    docs_panel = docs_panel.child(render_md_block(&theme, &block));
                }
                docs_panel
            }
            SettingsTab::Advanced => {
                if state.folder.is_some() {
                    panel.child(div().text_sm().text_color(theme.text_muted).child(
                        "Presets/protobuf/proxy/certs/OpenAPI/App hanya di settings collection.",
                    ))
                } else {
                    let collection_name = self
                        .collections
                        .get(state.collection)
                        .map_or_default(|collection| collection.name.clone());
                    let app_preview = html_to_text(&state.app_text);
                    let check_name = collection_name.clone();
                    let sync_name = collection_name.clone();
                    let app_title = collection_name.clone();
                    let app_html = state.app_text.clone();
                    panel
                        .child(self.settings_field(
                            cx,
                            "set-presets",
                            "Presets request: nama | METHOD | url | Header: nilai; Header2: nilai",
                            &state.presets_text.clone(),
                            ActiveField::SettingsPresets,
                            "Satu preset per baris; tombol Pakai preset membuat request darinya",
                        ))
                        .child(self.settings_field(
                            cx,
                            "set-advanced",
                            "Protobuf/proxy/certs/OpenAPI (kunci=nilai per baris)",
                            &state.advanced_text.clone(),
                            ActiveField::SettingsAdvanced,
                            "proto=path.proto, proto-import=dir, proxy-mode=off|manual|system|pac, proxy-url=, proxy-bypass=, proxy-pac=path|url, cert=host=path|pass, ca=path, openapi=url|file",
                        ))
                        .child(self.settings_field(
                            cx,
                            "set-app",
                            "Collection App HTML/JS (beta)",
                            &state.app_text.clone(),
                            ActiveField::SettingsApp,
                            "Preview teks di bawah; buka penuh di browser sistem (GPUI tanpa webview)",
                        ))
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.text_muted)
                                .child(SharedString::from(if app_preview.trim().is_empty() {
                                    "(preview app kosong)".to_string()
                                } else {
                                    app_preview.chars().take(600).collect::<String>()
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1()
                                .child(
                                    components::button(
                                        &theme,
                                        "set-use-preset",
                                        ButtonVariant::Tonal,
                                        Some(Icon::Plus),
                                        "Pakai preset pertama",
                                    )
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.use_first_preset(cx);
                                        }),
                                    ),
                                )
                                .child(
                                    components::button(
                                        &theme,
                                        "set-open-app",
                                        ButtonVariant::Outlined,
                                        Some(Icon::Globe),
                                        "Buka app di browser",
                                    )
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |_, _, _, cx| {
                                            cx.emit(CollectionsEvent::OpenCollectionApp(
                                                app_title.clone(),
                                                app_html.clone(),
                                            ));
                                        }),
                                    ),
                                )
                                .child(
                                    components::button(
                                        &theme,
                                        "set-openapi-check",
                                        ButtonVariant::Outlined,
                                        Some(Icon::Search),
                                        "Cek update OpenAPI",
                                    )
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |_, _, _, cx| {
                                            cx.emit(CollectionsEvent::OpenApiCheck(
                                                check_name.clone(),
                                            ));
                                        }),
                                    ),
                                )
                                .child(
                                    components::button(
                                        &theme,
                                        "set-openapi-sync",
                                        ButtonVariant::Outlined,
                                        Some(Icon::Refresh),
                                        "Sinkron OpenAPI",
                                    )
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |_, _, _, cx| {
                                            cx.emit(CollectionsEvent::OpenApiSync(
                                                sync_name.clone(),
                                            ));
                                        }),
                                    ),
                                ),
                        )
                }
            }
        };
        panel = panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    components::button(
                        &theme,
                        "set-save",
                        ButtonVariant::Filled,
                        Some(Icon::Save),
                        "Simpan settings",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.save_settings(cx)),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "set-close",
                        ButtonVariant::Text,
                        Some(Icon::Close),
                        "Tutup",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.settings = None;
                            this.active = ActiveField::None;
                            cx.notify();
                        }),
                    ),
                ),
        );
        Some(panel)
    }
}

pub fn render_md_block(theme: &Theme, block: &MdBlock) -> gpui::Div {
    match block {
        MdBlock::Heading(level, text) => div()
            .text_color(theme.primary)
            .font_weight(gpui::FontWeight::BOLD)
            .text_size(px(match level {
                1 => 20.0,
                2 => 17.0,
                _ => 15.0,
            }))
            .child(SharedString::from(text.clone())),
        MdBlock::Paragraph(text) => div()
            .text_sm()
            .text_color(theme.text)
            .child(SharedString::from(text.clone())),
        MdBlock::ListItem(text) => div()
            .text_sm()
            .text_color(theme.text)
            .child(SharedString::from(format!("• {text}"))),
        MdBlock::Code(text) => div().w_full().min_w_0().child(
            components::panel(theme)
                .id("collections-docs-code")
                .overflow_x_scroll()
                .whitespace_nowrap()
                .font_family(::ui::theme::font::MONO)
                .text_sm()
                .text_color(theme.success)
                .child(SharedString::from(text.clone())),
        ),
        MdBlock::Quote(text) => div()
            .text_sm()
            .text_color(theme.text_muted)
            .child(SharedString::from(format!("❝ {text}"))),
    }
}

impl Render for CollectionsView {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let mut sidebar = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(ui::section_title(&theme, "Collections"))
                    .child(
                        components::button(
                            &theme,
                            "collection-new",
                            ButtonVariant::Tonal,
                            Some(Icon::Plus),
                            "Baru",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                let name = tree::create_collection(
                                    &mut this.collections,
                                    "Collection baru",
                                );
                                let index = this.collections.len() - 1;
                                this.expanded.insert(format!("{index}:"));
                                this.selected = Some(Node::Collection(index));
                                this.status = format!("collection {name} dibuat");
                                this.emit_changed(index, None, cx);
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(
                components::filled_text_field(&theme, "sidebar-search", &{
                    let mut spec = TextField::new(
                        "Cari request/tag/folder",
                        &self.search,
                        self.active == ActiveField::Search,
                    );
                    spec.leading = Some(Icon::Search);
                    spec
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.active = ActiveField::Search;
                        window.focus(&this.focus, cx);
                        cx.notify();
                    }),
                ),
            );
        // Filter tag: chip semua tag unik.
        let mut all_tags: Vec<String> = Vec::new();
        for collection in &self.collections {
            for tag in collection.all_tags() {
                if !all_tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                    all_tags.push(tag);
                }
            }
        }
        if !all_tags.is_empty() {
            let mut tag_row = div().flex().flex_wrap().gap_1().child(
                components::filter_chip(&theme, "tag-all", "Semua tag", self.tag_filter.is_none())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.tag_filter = None;
                            cx.notify();
                        }),
                    ),
            );
            for (tag_index, tag) in all_tags.iter().enumerate() {
                let selected = self
                    .tag_filter
                    .as_deref()
                    .is_some_and(|filter| filter.eq_ignore_ascii_case(tag));
                let tag_value = tag.clone();
                tag_row = tag_row.child(
                    components::filter_chip(
                        &theme,
                        format!("tag-{tag_index}"),
                        format!("#{tag}"),
                        selected,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.tag_filter = Some(tag_value.clone());
                            cx.notify();
                        }),
                    ),
                );
            }
            sidebar = sidebar.child(tag_row);
        }
        if !self.status.is_empty() {
            sidebar = sidebar.child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(SharedString::from(self.status.clone())),
            );
        }
        if self.renaming {
            sidebar = sidebar
                .child(components::outlined_text_field(&theme, "rename-field", &{
                    let mut spec =
                        TextField::new("Nama baru (Enter simpan)", &self.rename_text, true);
                    spec.leading = Some(Icon::Edit);
                    spec
                }))
                .child(
                    components::button(
                        &theme,
                        "rename-save",
                        ButtonVariant::Filled,
                        Some(Icon::Save),
                        "Simpan nama",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.apply_rename(cx)),
                    ),
                );
        }
        if self.collections.is_empty() {
            sidebar = sidebar.child(components::empty_state(
                &theme,
                Icon::Folder,
                "Belum ada collection",
                "Buat collection baru atau import dari Postman/Bruno/OpenAPI.",
            ));
        }
        let filtering = self.filtering();
        for index in 0..self.collections.len() {
            let collection = &self.collections[index];
            let key = format!("{index}:");
            let expanded = filtering || self.expanded.contains(&key);
            let selected = self.selected == Some(Node::Collection(index));
            sidebar = sidebar.child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            format!("toggle-collection-{index}"),
                            if expanded {
                                Icon::ChevronDown
                            } else {
                                Icon::ChevronRight
                            },
                            "Buka/tutup",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                let key = format!("{index}:");
                                if !this.expanded.remove(&key) {
                                    this.expanded.insert(key);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            ui::tree_item(
                                &theme,
                                format!("collection-{index}"),
                                None,
                                format!(
                                    "{} ({} request)",
                                    collection.name,
                                    collection.requests.len()
                                ),
                                selected,
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.selected = Some(Node::Collection(index));
                                    cx.notify();
                                }),
                            ),
                        ),
                    ),
            );
            if expanded {
                if filtering {
                    let matches: Vec<usize> = collection
                        .requests
                        .iter()
                        .enumerate()
                        .filter(|(_, request)| {
                            request_matches(request, &self.search, self.tag_filter.as_deref())
                        })
                        .map(|(request_index, _)| request_index)
                        .collect();
                    for request_index in matches {
                        sidebar =
                            sidebar.child(self.render_request_row(cx, index, request_index, 1));
                    }
                } else {
                    sidebar = sidebar.child(self.render_folder(cx, index, None, 1));
                    let roots: Vec<usize> = collection
                        .requests_in(None)
                        .iter()
                        .map(|(request_index, _)| *request_index)
                        .collect();
                    for request_index in roots {
                        sidebar =
                            sidebar.child(self.render_request_row(cx, index, request_index, 1));
                    }
                }
            }
        }
        if let Some(actions) = self.render_actions(cx) {
            sidebar = sidebar.child(actions);
        }
        if let Some(settings) = self.render_settings(cx) {
            sidebar = sidebar.child(settings);
        }
        sidebar = sidebar
            .child(
                components::filled_text_field(&theme, "import-path", &{
                    let mut spec = TextField::new(
                        "Import collection",
                        &self.import_path,
                        self.active == ActiveField::Import,
                    );
                    spec.leading = Some(Icon::Import);
                    spec.supporting = Some(
                        "Path file/folder Bruno/Postman/OpenAPI/Insomnia/WSDL/YAML lalu Enter",
                    );
                    spec
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.active = ActiveField::Import;
                        window.focus(&this.focus, cx);
                        cx.notify();
                    }),
                ),
            )
            .child(
                components::button(
                    &theme,
                    "import-pick-file",
                    ButtonVariant::Outlined,
                    Some(Icon::FolderOpen),
                    "Pilih file import (native)...",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.emit(CollectionsEvent::PickImportFile)),
                ),
            )
            .child(
                components::button(
                    &theme,
                    "import-button",
                    ButtonVariant::Filled,
                    Some(Icon::Import),
                    "Import",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        if this.import_path.trim().is_empty() {
                            this.active = ActiveField::Import;
                            window.focus(&this.focus, cx);
                        } else {
                            cx.emit(CollectionsEvent::ImportCollection(
                                this.import_path.trim().to_string(),
                            ));
                        }
                        cx.notify();
                    }),
                ),
            );
        components::scroll_area("collections-scroll", 640., sidebar)
    }
}
