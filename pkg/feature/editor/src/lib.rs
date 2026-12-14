//! feature-editor: editor request lengkap.
//!
//! Pemilih jenis request (HTTP/GraphQL/WebSocket/gRPC), tab
//! Params / Headers / Auth / Body / Script (pre/post `bru.*`) /
//! Tests / Assertions no-code / GraphQL (docs explorer +
//! visual builder dari introspection), pilihan jenis body
//! (JSON, raw, form, multipart, GraphQL, XML, SOAP), indikator
//! validasi JSON, dan shortcut Ctrl+Enter/T/W/S. State tinggal
//! di sini; shell menerima event.

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::Icon;
use ::ui::{TextCursor, Theme};
use domain::auth::{auth_from_lines, auth_kind_hint, auth_to_lines, oauth2_authorize_url};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

use domain::encoding::{join_query, parse_key_value_lines, split_query};
use domain::graphql::{GqlOperation, GqlSchema};
use domain::models::{
    ApiRequest, Auth, FormField, GrpcConfig, Header, Method, RequestBody, RequestKind,
    RequestSettings, ResponseExample,
};
use domain::response_tools::{infer_data_type, markdown_blocks, prettify_xml, DATA_TYPES};
use domain::tree::normalize_tags;
use gpui::{
    anchored, canvas, deferred, div, point, prelude::*, px, Anchor, AnyElement, Bounds, Context,
    EventEmitter, FocusHandle, KeyDownEvent, MouseButton, Pixels, Stateful, Window,
};

mod ui;

pub enum EditorEvent {
    Send(Box<ApiRequest>),
    Save(Box<ApiRequest>),
    NewTab,
    CloseTab,
    Changed,
    KindChanged(RequestKind),
    /// Minta shell mengambil introspection GraphQL.
    Introspect(Box<ApiRequest>),
    /// Minta shell membuka pemilih file native (upload binary /
    /// multipart); hasil path dimasukkan ke body oleh shell lewat
    /// `set_body_file_path`.
    PickBodyFile,
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Url,
    Params,
    Headers,
    Auth,
    Body,
    PreScript,
    PostScript,
    TestsScript,
    Assertions,
    GraphQlSearch,
    Docs,
    Tags,
    SettingsText,
    RowEdit,
    RawContentType,
}

#[derive(Clone, Copy, PartialEq)]
enum RequestTab {
    Params,
    Headers,
    Auth,
    Body,
    Script,
    Tests,
    Assertions,
    GraphQl,
    Docs,
    Settings,
}

#[derive(Clone, Copy, PartialEq)]
enum AuthKind {
    None,
    Inherit,
    Bearer,
    Basic,
    ApiKey,
    Digest,
    OAuth1,
    OAuth2,
    AwsSigV4,
    Wsse,
    EdgeGrid,
    Ntlm,
}

impl AuthKind {
    fn all() -> [AuthKind; 12] {
        [
            AuthKind::None,
            AuthKind::Inherit,
            AuthKind::Bearer,
            AuthKind::Basic,
            AuthKind::ApiKey,
            AuthKind::Digest,
            AuthKind::OAuth1,
            AuthKind::OAuth2,
            AuthKind::AwsSigV4,
            AuthKind::Wsse,
            AuthKind::EdgeGrid,
            AuthKind::Ntlm,
        ]
    }

    fn label(self) -> &'static str {
        match self {
            AuthKind::None => "Tanpa auth",
            AuthKind::Inherit => "Inherit (collection)",
            AuthKind::Bearer => "Bearer",
            AuthKind::Basic => "Basic",
            AuthKind::ApiKey => "API Key",
            AuthKind::Digest => "Digest",
            AuthKind::OAuth1 => "OAuth 1.0",
            AuthKind::OAuth2 => "OAuth 2.0",
            AuthKind::AwsSigV4 => "AWS SigV4",
            AuthKind::Wsse => "WSSE",
            AuthKind::EdgeGrid => "Akamai EdgeGrid",
            AuthKind::Ntlm => "NTLM",
        }
    }

    fn kind_name(self) -> &'static str {
        match self {
            AuthKind::None => "none",
            AuthKind::Inherit => "inherit",
            AuthKind::Bearer => "bearer",
            AuthKind::Basic => "basic",
            AuthKind::ApiKey => "api_key",
            AuthKind::Digest => "digest",
            AuthKind::OAuth1 => "oauth1",
            AuthKind::OAuth2 => "oauth2",
            AuthKind::AwsSigV4 => "aws_sig_v4",
            AuthKind::Wsse => "wsse",
            AuthKind::EdgeGrid => "edgegrid",
            AuthKind::Ntlm => "ntlm",
        }
    }

    fn from_auth(auth: &Auth) -> AuthKind {
        match auth {
            Auth::None => AuthKind::None,
            Auth::Inherit => AuthKind::Inherit,
            Auth::Bearer { .. } => AuthKind::Bearer,
            Auth::Basic { .. } => AuthKind::Basic,
            Auth::ApiKey { .. } => AuthKind::ApiKey,
            Auth::Digest { .. } => AuthKind::Digest,
            Auth::OAuth1 { .. } => AuthKind::OAuth1,
            Auth::OAuth2 { .. } => AuthKind::OAuth2,
            Auth::AwsSigV4 { .. } => AuthKind::AwsSigV4,
            Auth::Wsse { .. } => AuthKind::Wsse,
            Auth::EdgeGrid { .. } => AuthKind::EdgeGrid,
            Auth::Ntlm { .. } => AuthKind::Ntlm,
        }
    }

    fn hint(self) -> &'static str {
        auth_kind_hint(self.kind_name())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum BodyKind {
    None,
    Json,
    Raw,
    Form,
    Multipart,
    GraphQl,
    Xml,
    Soap,
    Sparql,
    Binary,
}

impl BodyKind {
    fn label(self) -> &'static str {
        match self {
            BodyKind::None => "Tanpa body",
            BodyKind::Json => "JSON",
            BodyKind::Raw => "Raw teks",
            BodyKind::Form => "Form URL-encoded",
            BodyKind::Multipart => "Multipart (kunci=@file untuk upload)",
            BodyKind::GraphQl => "GraphQL (pisahkan variables dengan ---variables---)",
            BodyKind::Xml => "XML",
            BodyKind::Soap => "SOAP (baris SOAPAction: ... lalu ---envelope---)",
            BodyKind::Sparql => "SPARQL",
            BodyKind::Binary => "Binary (path file)",
        }
    }

    fn short_label(self) -> &'static str {
        match self {
            BodyKind::None => "Tanpa body",
            BodyKind::Json => "JSON",
            BodyKind::Raw => "Raw",
            BodyKind::Form => "Form",
            BodyKind::Multipart => "Multipart",
            BodyKind::GraphQl => "GraphQL",
            BodyKind::Xml => "XML",
            BodyKind::Soap => "SOAP",
            BodyKind::Sparql => "SPARQL",
            BodyKind::Binary => "Binary",
        }
    }

    fn all() -> [BodyKind; 10] {
        [
            BodyKind::None,
            BodyKind::Json,
            BodyKind::Raw,
            BodyKind::Form,
            BodyKind::Multipart,
            BodyKind::GraphQl,
            BodyKind::Xml,
            BodyKind::Soap,
            BodyKind::Sparql,
            BodyKind::Binary,
        ]
    }
}

fn settings_to_text(settings: &RequestSettings) -> String {
    format!(
        "timeout={}\nmax_redirects={}\nfollow_redirects={}\nfollow_auth_redirect={}\nurl_encoding={}",
        settings
            .timeout_secs
            .map_or_default(|value| value.to_string()),
        settings
            .max_redirects
            .map_or_default(|value| value.to_string()),
        settings
            .follow_redirects
            .map_or_default(|value| value.to_string()),
        settings.follow_auth_redirect,
        settings.url_encoding
    )
}

fn settings_from_text(text: &str) -> RequestSettings {
    let mut settings = RequestSettings::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "timeout" => settings.timeout_secs = value.parse().ok(),
            "max_redirects" => settings.max_redirects = value.parse().ok(),
            "follow_redirects" => settings.follow_redirects = value.parse().ok(),
            "follow_auth_redirect" => {
                settings.follow_auth_redirect = value.parse().unwrap_or(false);
            }
            "url_encoding" => settings.url_encoding = value.parse().unwrap_or(true),
            _ => {}
        }
    }
    settings
}

/// Menu dropdown overlay editor; hanya satu yang terbuka.
/// Semua menu dirender deferred+anchored di atas layout
/// (tidak menggeser konten), tutup saat memilih, Escape,
/// atau klik di luar menu/trigger.
#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorMenu {
    Method,
    Kind,
    Auth,
    Body,
    DataType,
    GqlOperation,
}

impl EditorMenu {
    fn index(self) -> usize {
        match self {
            EditorMenu::Method => 0,
            EditorMenu::Kind => 1,
            EditorMenu::Auth => 2,
            EditorMenu::Body => 3,
            EditorMenu::DataType => 4,
            EditorMenu::GqlOperation => 5,
        }
    }
}

pub struct EditorView {
    theme: Theme,
    name: String,
    kind: RequestKind,
    grpc: Option<GrpcConfig>,
    method: Method,
    open_menu: Option<EditorMenu>,
    /// Bounds trigger tiap menu (diisi canvas tiap frame)
    /// untuk menempelkan overlay anchored tepat di bawahnya.
    menu_anchors: [Rc<Cell<Option<Bounds<Pixels>>>>; 6],
    tab: RequestTab,
    url: String,
    params_text: String,
    headers_text: String,
    auth_kind: AuthKind,
    auth_text: String,
    body_kind: BodyKind,
    body_text: String,
    pre_script_text: String,
    post_script_text: String,
    tests_script_text: String,
    assertions_text: String,
    docs_text: String,
    tags_text: String,
    settings_text: String,
    examples: Vec<ResponseExample>,
    raw_content_type: String,
    table_mode: bool,
    row_edit_text: String,
    row_edit_target: Option<(bool, usize)>,
    folder: Option<String>,
    gql_schema: Option<GqlSchema>,
    gql_status: String,
    gql_search: String,
    gql_operation: GqlOperation,
    gql_selected: BTreeSet<String>,
    gql_selected_type: Option<String>,
    active: Field,
    cursor: TextCursor,
    dirty: bool,
    focus: FocusHandle,
}

impl EditorView {
    /// Ganti style tema live dari shell (Settings): tema baru
    /// membawa palet + kontrak komponen style terpilih.
    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    pub fn new(theme: Theme, cx: &mut Context<Self>) -> Self {
        Self {
            theme,
            name: "Request baru".to_string(),
            kind: RequestKind::Http,
            grpc: None,
            method: Method::Get,
            open_menu: None,
            menu_anchors: std::array::from_fn(|_| Rc::new(Cell::new(None))),
            tab: RequestTab::Params,
            url: "https://httpbin.org/get".to_string(),
            params_text: String::new(),
            headers_text: String::new(),
            auth_kind: AuthKind::None,
            auth_text: String::new(),
            body_kind: BodyKind::None,
            body_text: String::new(),
            pre_script_text: String::new(),
            post_script_text: String::new(),
            tests_script_text: String::new(),
            assertions_text: String::new(),
            docs_text: String::new(),
            tags_text: String::new(),
            settings_text: settings_to_text(&RequestSettings::default()),
            examples: Vec::new(),
            raw_content_type: "text/plain".to_string(),
            table_mode: true,
            row_edit_text: String::new(),
            row_edit_target: None,
            folder: None,
            gql_schema: None,
            gql_status: "tekan Introspection untuk memuat skema".to_string(),
            gql_search: String::new(),
            gql_operation: GqlOperation::Query,
            gql_selected: BTreeSet::new(),
            gql_selected_type: None,
            active: Field::Url,
            cursor: TextCursor::default(),
            dirty: false,
            focus: cx.focus_handle(),
        }
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    pub fn title(&self) -> String {
        if self.name.is_empty() || self.name == "Request baru" {
            let host = self
                .url
                .split("://")
                .nth(1)
                .unwrap_or(&self.url)
                .split('/')
                .next()
                .unwrap_or("request");
            if host.is_empty() {
                "Request baru".to_string()
            } else {
                host.to_string()
            }
        } else {
            self.name.clone()
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn kind(&self) -> RequestKind {
        self.kind
    }

    /// Skema hasil introspection dari shell (docs + builder).
    pub fn set_graphql_schema(&mut self, schema: GqlSchema, cx: &mut Context<Self>) {
        self.gql_status = format!(
            "skema dimuat: {} tipe, query={}",
            schema.user_types().len(),
            schema.query_type.as_deref().unwrap_or("-")
        );
        self.gql_schema = Some(schema);
        self.tab = RequestTab::GraphQl;
        cx.notify();
    }

    pub fn set_graphql_status(&mut self, status: String, cx: &mut Context<Self>) {
        self.gql_status = status;
        cx.notify();
    }

    pub fn mark_saved(&mut self, cx: &mut Context<Self>) {
        self.dirty = false;
        cx.notify();
    }

    /// Path hasil pemilih file native dari shell: Binary = path
    /// saja, Multipart = baris `file=@path` ditambahkan.
    pub fn set_body_file_path(&mut self, path: String, cx: &mut Context<Self>) {
        if self.body_kind == BodyKind::Multipart {
            if !self.body_text.is_empty() && !self.body_text.ends_with('\n') {
                self.body_text.push('\n');
            }
            self.body_text.push_str("file=@");
            self.body_text.push_str(&path);
        } else {
            self.body_kind = BodyKind::Binary;
            self.body_text = path;
        }
        self.tab = RequestTab::Body;
        self.active = Field::Body;
        self.cursor = TextCursor::at_end(&self.body_text);
        self.dirty = true;
        cx.emit(EditorEvent::Changed);
        cx.notify();
    }

    /// Nilai tampil field: field aktif menunjukkan kursor/seleksi.
    fn display_value(&self, field: Field, value: &str) -> String {
        if self.active == field {
            self.cursor.render_marked(value)
        } else {
            value.to_string()
        }
    }

    /// Prettify body JSON/XML (Alt+Shift+F dari shell).
    pub fn prettify_body(&mut self, cx: &mut Context<Self>) {
        self.body_text = match self.body_kind {
            BodyKind::Json => serde_json::from_str::<serde_json::Value>(&self.body_text)
                .and_then(|value| serde_json::to_string_pretty(&value))
                .unwrap_or_else(|_| self.body_text.clone()),
            BodyKind::Xml | BodyKind::Soap => prettify_xml(&self.body_text),
            _ => self.body_text.clone(),
        };
        self.dirty = true;
        cx.notify();
    }

    pub fn examples(&self) -> Vec<ResponseExample> {
        self.examples.clone()
    }

    /// Tambah/ganti example (dari panel response Bookmark/Simpan).
    pub fn add_example(&mut self, example: ResponseExample, cx: &mut Context<Self>) {
        if let Some(existing) = self
            .examples
            .iter_mut()
            .find(|candidate| candidate.name == example.name)
        {
            *existing = example;
        } else {
            self.examples.push(example);
        }
        self.dirty = true;
        cx.notify();
    }

    /// Muat request dari collection/history ke editor.
    pub fn load_request(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        self.name.clone_from(&request.name);
        self.kind = request.kind;
        self.grpc.clone_from(&request.grpc);
        self.method = request.method;
        let (base, url_params) = split_query(&request.url);
        self.url = base;
        let params = if request.query_params.is_empty() {
            url_params
        } else {
            request.query_params.clone()
        };
        self.params_text = params
            .iter()
            .map(|p| {
                if p.enabled {
                    format!("{}={}", p.key, p.value)
                } else {
                    format!("# {}={}", p.key, p.value)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        self.headers_text = request
            .headers
            .iter()
            .map(|h| format!("{}: {}", h.name, h.value))
            .collect::<Vec<_>>()
            .join("\n");
        self.auth_kind = AuthKind::from_auth(&request.auth);
        self.auth_text = auth_to_lines(&request.auth);
        self.body_kind = match &request.body {
            RequestBody::None => BodyKind::None,
            RequestBody::Json(_) => BodyKind::Json,
            RequestBody::Raw { .. } => BodyKind::Raw,
            RequestBody::FormUrlEncoded(_) => BodyKind::Form,
            RequestBody::Multipart(_) => BodyKind::Multipart,
            RequestBody::GraphQl { .. } => BodyKind::GraphQl,
            RequestBody::Xml(_) => BodyKind::Xml,
            RequestBody::Soap { .. } => BodyKind::Soap,
            RequestBody::Sparql(_) => BodyKind::Sparql,
            RequestBody::Binary { .. } => BodyKind::Binary,
        };
        self.raw_content_type = match &request.body {
            RequestBody::Raw { content_type, .. } | RequestBody::Binary { content_type, .. } => {
                content_type.clone()
            }
            _ => "text/plain".to_string(),
        };
        self.body_text = request.body.editor_text();
        self.pre_script_text.clone_from(&request.pre_request_script);
        self.post_script_text
            .clone_from(&request.post_response_script);
        self.tests_script_text.clone_from(&request.tests_script);
        self.assertions_text = domain::assertions_to_lines(&request.assertions);
        self.folder.clone_from(&request.folder);
        self.docs_text.clone_from(&request.docs);
        self.tags_text = request.tags.join(", ");
        self.settings_text = settings_to_text(&request.settings);
        self.examples.clone_from(&request.examples);
        self.row_edit_target = None;
        self.dirty = false;
        cx.notify();
    }

    fn active_text_mut(&mut self) -> &mut String {
        match self.active {
            Field::Url => &mut self.url,
            Field::Params => &mut self.params_text,
            Field::Headers => &mut self.headers_text,
            Field::Auth => &mut self.auth_text,
            Field::Body => &mut self.body_text,
            Field::PreScript => &mut self.pre_script_text,
            Field::PostScript => &mut self.post_script_text,
            Field::TestsScript => &mut self.tests_script_text,
            Field::Assertions => &mut self.assertions_text,
            Field::GraphQlSearch => &mut self.gql_search,
            Field::Docs => &mut self.docs_text,
            Field::Tags => &mut self.tags_text,
            Field::SettingsText => &mut self.settings_text,
            Field::RowEdit => &mut self.row_edit_text,
            Field::RawContentType => &mut self.raw_content_type,
        }
    }

    #[allow(clippy::too_many_lines)] // peta tombol editor lengkap
    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        // Clipboard + seleksi semua ditangani editor; chord lain
        // (Ctrl+S/T/W/K...) milik shell agar tidak dobel.
        if modifiers.control || modifiers.platform {
            match key {
                "a" => {
                    let text = self.active_text_mut().clone();
                    self.cursor.select_all(&text);
                    cx.notify();
                }
                "c" => {
                    let text = self.active_text_mut().clone();
                    let copied = self
                        .cursor
                        .selected_text(&text)
                        .map_or_else(|| text.clone(), str::to_string);
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied));
                }
                "x" => {
                    let mut text = self.active_text_mut().clone();
                    if let Some(cut) = self.cursor.cut(&mut text) {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(cut));
                        *self.active_text_mut() = text;
                        self.dirty = true;
                        cx.emit(EditorEvent::Changed);
                    }
                    cx.notify();
                }
                "v" => {
                    if let Some(pasted) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        let mut text = self.active_text_mut().clone();
                        self.cursor.insert(&mut text, &pasted);
                        *self.active_text_mut() = text;
                        self.dirty = true;
                        cx.emit(EditorEvent::Changed);
                    }
                    cx.notify();
                }
                _ => {}
            }
            return;
        }
        if modifiers.alt {
            return;
        }
        let shift = modifiers.shift;
        match key {
            "backspace" => {
                let mut text = self.active_text_mut().clone();
                self.cursor.backspace(&mut text);
                *self.active_text_mut() = text;
                self.dirty = true;
            }
            "delete" => {
                let mut text = self.active_text_mut().clone();
                self.cursor.delete(&mut text);
                *self.active_text_mut() = text;
                self.dirty = true;
            }
            "left" => {
                let text = self.active_text_mut().clone();
                self.cursor.move_left(&text, shift);
            }
            "right" => {
                let text = self.active_text_mut().clone();
                self.cursor.move_right(&text, shift);
            }
            "up" => {
                let text = self.active_text_mut().clone();
                if !self.cursor.move_line(&text, false, shift) {
                    self.cursor.move_home(&text, shift);
                }
            }
            "down" => {
                let text = self.active_text_mut().clone();
                if !self.cursor.move_line(&text, true, shift) {
                    self.cursor.move_end(&text, shift);
                }
            }
            "home" => {
                let text = self.active_text_mut().clone();
                self.cursor.move_home(&text, shift);
            }
            "end" => {
                let text = self.active_text_mut().clone();
                self.cursor.move_end(&text, shift);
            }
            "enter" => {
                if self.active == Field::Url {
                    cx.emit(EditorEvent::Send(Box::new(self.build_request())));
                } else {
                    let mut text = self.active_text_mut().clone();
                    self.cursor.insert(&mut text, "\n");
                    *self.active_text_mut() = text;
                    self.dirty = true;
                }
            }
            "tab" => {
                // Urutan Tab lengkap semua field; Shift+Tab mundur.
                let order = [
                    Field::Url,
                    Field::Params,
                    Field::Headers,
                    Field::Auth,
                    Field::Body,
                    Field::RawContentType,
                    Field::PreScript,
                    Field::PostScript,
                    Field::TestsScript,
                    Field::Assertions,
                    Field::GraphQlSearch,
                    Field::Docs,
                    Field::Tags,
                    Field::SettingsText,
                ];
                let index = order
                    .iter()
                    .position(|field| *field == self.active)
                    .unwrap_or(0);
                let next = if shift {
                    (index + order.len() - 1) % order.len()
                } else {
                    (index + 1) % order.len()
                };
                self.active = order[next];
                self.tab = match self.active {
                    Field::Params | Field::Url | Field::RowEdit => RequestTab::Params,
                    Field::Headers => RequestTab::Headers,
                    Field::Auth => RequestTab::Auth,
                    Field::Body | Field::RawContentType => RequestTab::Body,
                    Field::PreScript | Field::PostScript => RequestTab::Script,
                    Field::TestsScript => RequestTab::Tests,
                    Field::Assertions => RequestTab::Assertions,
                    Field::GraphQlSearch => RequestTab::GraphQl,
                    Field::Docs => RequestTab::Docs,
                    Field::Tags | Field::SettingsText => RequestTab::Settings,
                };
                let text = self.active_text_mut().clone();
                self.cursor = TextCursor::at_end(&text);
            }
            "escape" => {
                self.open_menu = None;
                self.cursor.anchor = None;
            }
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    let mut current = self.active_text_mut().clone();
                    self.cursor.insert(&mut current, text);
                    *self.active_text_mut() = current;
                    self.dirty = true;
                }
            }
        }
        cx.emit(EditorEvent::Changed);
        cx.notify();
    }

    pub fn build_request(&self) -> ApiRequest {
        let params = parse_key_value_lines(&self.params_text);
        let mut request = ApiRequest::new(
            self.name.clone(),
            self.method,
            join_query(&self.url, &params),
        );
        request.query_params = params;
        for line in self.headers_text.lines() {
            if let Some((name, value)) = line.split_once(':') {
                if !name.trim().is_empty() {
                    request.headers.push(Header::new(name.trim(), value.trim()));
                }
            }
        }
        request.auth = self.build_auth();
        request.body = self.build_body();
        request.pre_request_script.clone_from(&self.pre_script_text);
        request
            .post_response_script
            .clone_from(&self.post_script_text);
        request.tests_script.clone_from(&self.tests_script_text);
        request.assertions = domain::assertions_from_lines(&self.assertions_text);
        request.folder.clone_from(&self.folder);
        request.docs.clone_from(&self.docs_text);
        request.tags = normalize_tags(&self.tags_text);
        request.settings = settings_from_text(&self.settings_text);
        request.examples.clone_from(&self.examples);
        request.kind = self.kind;
        request.grpc.clone_from(&self.grpc);
        request
    }

    fn build_auth(&self) -> Auth {
        auth_from_lines(self.auth_kind.kind_name(), &self.auth_text)
    }

    fn build_body(&self) -> RequestBody {
        match self.body_kind {
            BodyKind::None => RequestBody::None,
            BodyKind::Json => {
                if self.body_text.trim().is_empty() {
                    RequestBody::None
                } else {
                    RequestBody::Json(self.body_text.clone())
                }
            }
            BodyKind::Raw => RequestBody::Raw {
                content_type: self.raw_content_type.clone(),
                text: self.body_text.clone(),
            },
            BodyKind::Form => RequestBody::FormUrlEncoded(parse_key_value_lines(&self.body_text)),
            BodyKind::Multipart => RequestBody::Multipart(
                parse_key_value_lines(&self.body_text)
                    .into_iter()
                    .map(|row| {
                        let mut field = match row.value.strip_prefix('@') {
                            Some(path) => FormField::file(row.key, path),
                            None => FormField::text(row.key, row.value),
                        };
                        field.enabled = row.enabled;
                        field
                    })
                    .collect(),
            ),
            BodyKind::GraphQl => {
                let (query, variables) = match self.body_text.split_once("---variables---") {
                    Some((q, v)) => (q.trim().to_string(), v.trim().to_string()),
                    None => (self.body_text.clone(), String::new()),
                };
                RequestBody::GraphQl { query, variables }
            }
            BodyKind::Xml => RequestBody::Xml(self.body_text.clone()),
            BodyKind::Soap => {
                let (action, envelope) = match self.body_text.split_once("---envelope---") {
                    Some((head, envelope)) => {
                        let action = head
                            .lines()
                            .find_map(|line| {
                                line.trim()
                                    .strip_prefix("SOAPAction:")
                                    .map(|value| value.trim().to_string())
                            })
                            .unwrap_or_default();
                        (action, envelope.trim().to_string())
                    }
                    None => (String::new(), self.body_text.clone()),
                };
                RequestBody::Soap { action, envelope }
            }
            BodyKind::Sparql => RequestBody::Sparql(self.body_text.clone()),
            BodyKind::Binary => RequestBody::Binary {
                path: self.body_text.trim().to_string(),
                content_type: self.raw_content_type.clone(),
            },
        }
    }

    fn json_status(&self) -> Option<Result<(), String>> {
        match self.body_kind {
            BodyKind::Json => Some(domain::validate_json(&self.body_text)),
            _ => None,
        }
    }
}

impl EditorView {
    /// Bungkus tombol trigger menu: canvas tak terlihat
    /// mencatat bounds trigger tiap frame; klik men-toggle
    /// menu overlay-nya. Wrapper tidak mengubah layout.
    fn menu_trigger(
        &self,
        cx: &mut Context<Self>,
        menu: EditorMenu,
        trigger: Stateful<gpui::Div>,
    ) -> gpui::Div {
        let cell = self.menu_anchors[menu.index()].clone();
        div()
            .relative()
            .flex_shrink_0()
            .child(
                canvas(move |bounds, _, _| cell.set(Some(bounds)), |_, (), _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(trigger.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.open_menu = if this.open_menu == Some(menu) {
                        None
                    } else {
                        Some(menu)
                    };
                    cx.notify();
                }),
            ))
    }

    /// Overlay menu terbuka: deferred+anchored menempel di
    /// bawah trigger (flip ke atas/samping bila tak muat),
    /// di atas semua konten tanpa reflow. Klik di luar menu
    /// (dan di luar trigger, agar toggle tetap bekerja)
    /// menutupnya.
    fn menu_overlay(
        &self,
        cx: &mut Context<Self>,
        menu: EditorMenu,
        content: Stateful<gpui::Div>,
    ) -> Option<AnyElement> {
        if self.open_menu != Some(menu) {
            return None;
        }
        let cell = self.menu_anchors[menu.index()].clone();
        let trigger_cell = cell.clone();
        let content = content.on_mouse_down_out(cx.listener(
            move |this, event: &gpui::MouseDownEvent, _, cx| {
                let on_trigger = trigger_cell
                    .get()
                    .is_some_and(|bounds| bounds.contains(&event.position));
                if !on_trigger && this.open_menu == Some(menu) {
                    this.open_menu = None;
                    cx.notify();
                }
            },
        ));
        let anchored = match cell.get() {
            Some(bounds) => anchored()
                .attach(bounds, Anchor::BottomLeft)
                .anchor(Anchor::TopLeft),
            None => anchored().position(point(px(16.), px(16.))),
        };
        Some(
            deferred(
                anchored
                    .offset(point(px(0.), px(4.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(content),
            )
            .with_priority(10)
            .into_any_element(),
        )
    }

    fn render_method_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let method = self.method;
        let mut menu = ui::menu_surface(&theme, "method-menu");
        for candidate in Method::all() {
            menu = menu.child(
                ui::method_option(
                    &theme,
                    ("method", candidate as usize),
                    &candidate.to_string(),
                    candidate == method,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.method = candidate;
                        this.open_menu = None;
                        this.dirty = true;
                        cx.emit(EditorEvent::Changed);
                        cx.notify();
                    }),
                ),
            );
        }
        div()
            .flex_shrink_0()
            .child(self.menu_trigger(
                cx,
                EditorMenu::Method,
                components::button(
                    &theme,
                    "method-button",
                    ButtonVariant::Tonal,
                    Some(Icon::ChevronDown),
                    method.to_string(),
                ),
            ))
            .children(self.menu_overlay(cx, EditorMenu::Method, menu))
    }

    /// Trigger + overlay satu menu pilihan generik: label
    /// trigger, opsi (label, terpilih), aksi saat memilih
    /// (indeks opsi). Menu menutup otomatis setelah memilih.
    fn render_select_picker(
        &self,
        cx: &mut Context<Self>,
        menu: EditorMenu,
        trigger_id: &'static str,
        trigger_label: String,
        options: Vec<(String, bool)>,
        on_select: impl Fn(&mut Self, usize, &mut Context<Self>) + 'static,
    ) -> gpui::Div {
        let theme = self.theme;
        let on_select = Rc::new(on_select);
        let mut surface = ui::menu_surface(&theme, format!("{trigger_id}-menu"));
        for (index, (label, selected)) in options.into_iter().enumerate() {
            let on_select = on_select.clone();
            surface = surface.child(
                ui::menu_item(&theme, (trigger_id, index), &label, selected).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.open_menu = None;
                        on_select(this, index, cx);
                        cx.notify();
                    }),
                ),
            );
        }
        div()
            .flex_shrink_0()
            .child(self.menu_trigger(
                cx,
                menu,
                components::button(
                    &theme,
                    trigger_id,
                    ButtonVariant::Outlined,
                    Some(Icon::ChevronDown),
                    trigger_label,
                ),
            ))
            .children(self.menu_overlay(cx, menu, surface))
    }

    fn render_kind_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        self.render_select_picker(
            cx,
            EditorMenu::Kind,
            "request-kind",
            format!("Jenis: {}", self.kind.label()),
            RequestKind::all()
                .iter()
                .map(|kind| (kind.label().to_string(), *kind == self.kind))
                .collect(),
            |this, index, cx| {
                this.kind = RequestKind::all()[index];
                if this.kind == RequestKind::GraphQl && this.body_kind == BodyKind::None {
                    this.body_kind = BodyKind::GraphQl;
                    this.method = Method::Post;
                }
                this.dirty = true;
                cx.emit(EditorEvent::KindChanged(this.kind));
                cx.emit(EditorEvent::Changed);
            },
        )
    }

    fn render_auth_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        self.render_select_picker(
            cx,
            EditorMenu::Auth,
            "auth-kind",
            format!("Auth: {}", self.auth_kind.label()),
            AuthKind::all()
                .iter()
                .map(|kind| (kind.label().to_string(), *kind == self.auth_kind))
                .collect(),
            |this, index, _cx| {
                this.auth_kind = AuthKind::all()[index];
                if this.auth_text.trim().is_empty() {
                    this.auth_text =
                        auth_to_lines(&auth_from_lines(this.auth_kind.kind_name(), ""));
                }
                this.dirty = true;
            },
        )
    }

    fn render_body_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        self.render_select_picker(
            cx,
            EditorMenu::Body,
            "body-kind",
            format!("Body: {}", self.body_kind.short_label()),
            BodyKind::all()
                .iter()
                .map(|kind| (kind.label().to_string(), *kind == self.body_kind))
                .collect(),
            |this, index, _cx| {
                this.body_kind = BodyKind::all()[index];
                this.dirty = true;
            },
        )
    }

    fn render_data_type_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        self.render_select_picker(
            cx,
            EditorMenu::DataType,
            "body-data-type",
            format!("Data type: {}", self.raw_content_type),
            DATA_TYPES
                .iter()
                .map(|kind| (kind.to_string(), *kind == self.raw_content_type))
                .collect(),
            |this, index, _cx| {
                this.raw_content_type = DATA_TYPES[index].to_string();
                this.dirty = true;
            },
        )
    }

    fn render_gql_operation_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        let operations = [
            GqlOperation::Query,
            GqlOperation::Mutation,
            GqlOperation::Subscription,
        ];
        self.render_select_picker(
            cx,
            EditorMenu::GqlOperation,
            "gql-operation",
            format!("Operasi: {}", self.gql_operation.label()),
            operations
                .iter()
                .map(|op| (op.label().to_string(), *op == self.gql_operation))
                .collect(),
            |this, index, _cx| {
                this.gql_operation = [
                    GqlOperation::Query,
                    GqlOperation::Mutation,
                    GqlOperation::Subscription,
                ][index];
                this.gql_selected.clear();
            },
        )
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let tab = self.tab;
        let mut row = div()
            .id("editor-tabs")
            .flex()
            .gap_2()
            .pb_1()
            .overflow_x_scroll();
        for (id, label, candidate, field) in [
            ("tab-params", "Params", RequestTab::Params, Field::Params),
            (
                "tab-headers",
                "Headers",
                RequestTab::Headers,
                Field::Headers,
            ),
            ("tab-auth", "Auth", RequestTab::Auth, Field::Auth),
            ("tab-body", "Body", RequestTab::Body, Field::Body),
            ("tab-script", "Script", RequestTab::Script, Field::PreScript),
            ("tab-tests", "Tests", RequestTab::Tests, Field::TestsScript),
            (
                "tab-assertions",
                "Assertions",
                RequestTab::Assertions,
                Field::Assertions,
            ),
            (
                "tab-graphql",
                "GraphQL Docs",
                RequestTab::GraphQl,
                Field::GraphQlSearch,
            ),
            ("tab-docs", "Docs", RequestTab::Docs, Field::Docs),
            (
                "tab-settings",
                "Settings",
                RequestTab::Settings,
                Field::SettingsText,
            ),
        ] {
            row = row.child(
                ui::editor_tab(&theme, id, label, tab == candidate).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.tab = candidate;
                        this.active = field;
                        cx.notify();
                    }),
                ),
            );
        }
        div().w_full().min_w_0().child(row)
    }

    #[allow(clippy::too_many_lines)]
    fn render_tab_content(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        match self.tab {
            RequestTab::Params => self.render_kv_tab(cx, true),
            RequestTab::Headers => self.render_kv_tab(cx, false),
            RequestTab::Auth => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.render_auth_picker(cx))
                .child(self.text_area(
                    cx,
                    "auth-field",
                    self.auth_kind.hint(),
                    &self.auth_text.clone(),
                    Field::Auth,
                ))
                .children(self.oauth2_authorize_hint()),
            RequestTab::Body => {
                let mut column = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.render_body_picker(cx))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(self.render_data_type_picker(cx))
                            .child(
                                components::button(
                                    &theme,
                                    "body-infer-type",
                                    ButtonVariant::Text,
                                    Some(Icon::Search),
                                    "Tebak dari isi",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.raw_content_type =
                                            infer_data_type(&this.body_text).to_string();
                                        this.dirty = true;
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "body-prettify",
                                    ButtonVariant::Text,
                                    Some(Icon::Code),
                                    "Prettify JSON/XML",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.body_text = match this.body_kind {
                                            BodyKind::Json => {
                                                serde_json::from_str::<serde_json::Value>(
                                                    &this.body_text,
                                                )
                                                .and_then(|value| {
                                                    serde_json::to_string_pretty(&value)
                                                })
                                                .unwrap_or_else(|_| this.body_text.clone())
                                            }
                                            BodyKind::Xml | BodyKind::Soap => {
                                                prettify_xml(&this.body_text)
                                            }
                                            _ => this.body_text.clone(),
                                        };
                                        this.dirty = true;
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(self.text_area(
                        cx,
                        "raw-content-type-field",
                        "Content-Type raw/binary (teks bebas, mis. application/vnd.api+json)",
                        &self.raw_content_type.clone(),
                        Field::RawContentType,
                    ))
                    .child(
                        components::button(
                            &theme,
                            "body-pick-file",
                            ButtonVariant::Text,
                            Some(Icon::Layers),
                            "Pilih file upload (native)...",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_, _, _, cx| {
                                cx.emit(EditorEvent::PickBodyFile);
                            }),
                        ),
                    )
                    .child(self.text_area(
                        cx,
                        "body-field",
                        "Isi body (Binary: path file)",
                        &self.body_text.clone(),
                        Field::Body,
                    ));
                if let Some(status) = self.json_status() {
                    column = column.child(ui::json_indicator(&theme, &status));
                }
                column
            }
            RequestTab::Script => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    components::assist_chip(
                        &theme,
                        "script-hint",
                        Icon::Code,
                        "bru.* — mode safe/developer di Settings",
                    )
                    .max_w_full()
                    .overflow_hidden(),
                )
                .child(self.text_area(
                    cx,
                    "pre-script-field",
                    "Pre-request script (bru.setVar, req.setHeader, bru.sendRequest)",
                    &self.pre_script_text.clone(),
                    Field::PreScript,
                ))
                .child(self.text_area(
                    cx,
                    "post-script-field",
                    "Post-response script (res.status/body, bru.setEnvVar, bru.visualize)",
                    &self.post_script_text.clone(),
                    Field::PostScript,
                )),
            RequestTab::Tests => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    components::assist_chip(
                        &theme,
                        "tests-hint",
                        Icon::Check,
                        "test('nama', () => expect(res.status).to.equal(200))",
                    )
                    .max_w_full()
                    .overflow_hidden(),
                )
                .child(self.text_area(
                    cx,
                    "tests-script-field",
                    "Tests script (test/expect)",
                    &self.tests_script_text.clone(),
                    Field::TestsScript,
                )),
            RequestTab::Assertions => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    components::assist_chip(
                        &theme,
                        "assertions-hint",
                        Icon::Check,
                        "Tanpa kode, satu per baris",
                    ),
                )
                .child(self.text_area(
                    cx,
                    "assertions-field",
                    "Assertions: status == 200 | body contains x | json data.id == 7 | header Content-Type contains json | time < 1000",
                    &self.assertions_text.clone(),
                    Field::Assertions,
                )),
            RequestTab::Docs => {
                let mut column = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.text_area(
                        cx,
                        "docs-field",
                        "Docs Markdown request",
                        &self.docs_text.clone(),
                        Field::Docs,
                    ));
                for block in markdown_blocks(&self.docs_text) {
                    column = column.child(feature_collections_docs_block(&theme, &block));
                }
                if !self.examples.is_empty() {
                    column = column.child(
                        div()
                            .text_sm()
                            .text_color(theme.text_muted)
                            .child(format!(
                                "{} response example tersimpan (tab Examples di panel response)",
                                self.examples.len()
                            )),
                    );
                }
                column
            }
            RequestTab::Settings => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.text_area(
                    cx,
                    "tags-field",
                    "Tags (koma: smoke, reg)",
                    &self.tags_text.clone(),
                    Field::Tags,
                ))
                .child(self.text_area(
                    cx,
                    "request-settings-field",
                    "Settings per-request: timeout=detik, max_redirects=n, follow_redirects=true/false, follow_auth_redirect=false, url_encoding=true (kosong = ikut global)",
                    &self.settings_text.clone(),
                    Field::SettingsText,
                )),
            RequestTab::GraphQl => self.render_graphql_tab(cx),
        }
    }

    /// Tab Params/Headers: mode tabel (baris + toggle/hapus/klik
    /// edit) atau bulk-edit teks; keduanya menyunting teks yang
    /// sama (`#` = nonaktif).
    #[allow(clippy::too_many_lines)]
    fn render_kv_tab(&self, cx: &mut Context<Self>, params: bool) -> gpui::Div {
        let theme = self.theme;
        let text = if params {
            self.params_text.clone()
        } else {
            self.headers_text.clone()
        };
        let mut column = div().flex().flex_col().gap_2().w_full().min_w_0().child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    components::filter_chip(&theme, "kv-table-mode", "Tabel", self.table_mode)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.table_mode = true;
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    components::filter_chip(&theme, "kv-bulk-mode", "Bulk edit", !self.table_mode)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.table_mode = false;
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    components::button(
                        &theme,
                        "kv-add-row",
                        ButtonVariant::Text,
                        Some(Icon::Plus),
                        "Baris",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            let target = if params {
                                &mut this.params_text
                            } else {
                                &mut this.headers_text
                            };
                            if !target.is_empty() && !target.ends_with('\n') {
                                target.push('\n');
                            }
                            target.push_str(if params {
                                "kunci=nilai"
                            } else {
                                "X-Header: nilai"
                            });
                            this.dirty = true;
                            cx.notify();
                        }),
                    ),
                ),
        );
        if !self.table_mode {
            return column.child(self.text_area(
                cx,
                if params {
                    "params-field"
                } else {
                    "headers-field"
                },
                if params {
                    "Bulk edit params (kunci=nilai per baris, # nonaktif)"
                } else {
                    "Bulk edit headers (Nama: nilai per baris, # nonaktif)"
                },
                &text,
                if params {
                    Field::Params
                } else {
                    Field::Headers
                },
            ));
        }
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        if lines.is_empty() {
            column = column.child(components::empty_state(
                &theme,
                Icon::Layers,
                if params {
                    "Belum ada param"
                } else {
                    "Belum ada header"
                },
                "Tambah baris di atas atau pakai bulk edit.",
            ));
        } else {
            // Kepala kolom tabel: toggle | isi baris | hapus.
            column = column.child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .px_2()
                    .child(div().w(px(40.)).flex_shrink_0())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .text_color(theme.text_muted)
                            .child(if params {
                                "kunci=nilai (klik baris untuk edit)"
                            } else {
                                "Nama: nilai (klik baris untuk edit)"
                            }),
                    )
                    .child(div().w(px(40.)).flex_shrink_0()),
            );
        }
        for (index, line) in lines.iter().enumerate() {
            let enabled = !line.trim_start().starts_with('#');
            let line_clone = line.clone();
            column = column.child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .w_full()
                    .min_w_0()
                    .px_2()
                    .py_1()
                    .rounded(px(theme.tokens().radius_chip))
                    .hover(|style| style.bg(theme.surface_container_low))
                    .child(
                        components::checkbox(&theme, format!("kv-check-{params}-{index}"), enabled)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.toggle_kv_line(params, index);
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .text_sm()
                            .font_family(::ui::theme::font::MONO)
                            .text_color(if enabled {
                                theme.text
                            } else {
                                theme.text_muted
                            })
                            .child(gpui::SharedString::from(line.clone()))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    this.row_edit_text = line_clone
                                        .trim_start()
                                        .trim_start_matches('#')
                                        .trim()
                                        .to_string();
                                    this.row_edit_target = Some((params, index));
                                    this.active = Field::RowEdit;
                                    window.focus(&this.focus, cx);
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            format!("kv-delete-{params}-{index}"),
                            Icon::Trash,
                            "Hapus baris",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.delete_kv_line(params, index);
                                cx.notify();
                            }),
                        ),
                    ),
            );
        }
        if self.row_edit_target.is_some_and(|(kind, _)| kind == params) {
            column = column
                .child(self.text_area(
                    cx,
                    "kv-row-edit",
                    if params {
                        "Edit baris (kunci=nilai)"
                    } else {
                        "Edit baris (Nama: nilai)"
                    },
                    &self.row_edit_text.clone(),
                    Field::RowEdit,
                ))
                .child(
                    components::button(
                        &theme,
                        "kv-row-save",
                        ButtonVariant::Filled,
                        Some(Icon::Save),
                        "Simpan baris",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.apply_row_edit();
                            cx.notify();
                        }),
                    ),
                );
        }
        column
    }

    fn kv_lines_mut(&mut self, params: bool) -> Vec<String> {
        let text = if params {
            &self.params_text
        } else {
            &self.headers_text
        };
        text.lines().map(str::to_string).collect()
    }

    fn set_kv_lines(&mut self, params: bool, lines: &[String]) {
        let joined = lines.join("\n");
        if params {
            self.params_text = joined;
        } else {
            self.headers_text = joined;
        }
        self.dirty = true;
    }

    fn toggle_kv_line(&mut self, params: bool, index: usize) {
        let mut lines = self.kv_lines_mut(params);
        if let Some(line) = lines.get_mut(index) {
            if let Some(rest) = line.trim_start().strip_prefix('#') {
                *line = rest.trim().to_string();
            } else {
                *line = format!("# {line}");
            }
            self.set_kv_lines(params, &lines);
        }
    }

    fn delete_kv_line(&mut self, params: bool, index: usize) {
        let mut lines = self.kv_lines_mut(params);
        if index < lines.len() {
            lines.remove(index);
            self.row_edit_target = None;
            self.set_kv_lines(params, &lines);
        }
    }

    fn apply_row_edit(&mut self) {
        if let Some((params, index)) = self.row_edit_target {
            let mut lines = self.kv_lines_mut(params);
            if let Some(line) = lines.get_mut(index) {
                let disabled = line.trim_start().starts_with('#');
                *line = if disabled {
                    format!("# {}", self.row_edit_text.trim())
                } else {
                    self.row_edit_text.trim().to_string()
                };
                self.set_kv_lines(params, &lines);
            }
            self.row_edit_target = None;
        }
    }

    /// Docs explorer + visual builder GraphQL dari skema
    /// introspection: cari tipe, lihat field, pilih field root,
    /// hasilkan query ke tab Body.
    fn render_graphql_tab(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let column = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        components::button(
                            &theme,
                            "gql-introspect",
                            ButtonVariant::Filled,
                            Some(Icon::Search),
                            "Introspection",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.gql_status = "mengambil introspection...".to_string();
                                cx.emit(EditorEvent::Introspect(Box::new(this.build_request())));
                                cx.notify();
                            }),
                        ),
                    )
                    .child(self.render_gql_operation_picker(cx))
                    .child(
                        components::button(
                            &theme,
                            "gql-build",
                            ButtonVariant::Tonal,
                            Some(Icon::Code),
                            "Buat query dari pilihan",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                if let Some(schema) = &this.gql_schema {
                                    let selected: Vec<String> =
                                        this.gql_selected.iter().cloned().collect();
                                    this.body_text =
                                        schema.build_query(this.gql_operation, &selected);
                                    this.body_kind = BodyKind::GraphQl;
                                    this.kind = RequestKind::GraphQl;
                                    this.tab = RequestTab::Body;
                                    this.active = Field::Body;
                                    this.dirty = true;
                                    cx.emit(EditorEvent::KindChanged(this.kind));
                                    cx.emit(EditorEvent::Changed);
                                }
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(gpui::SharedString::from(self.gql_status.clone())),
            )
            .child(self.text_area(
                cx,
                "gql-search",
                "Cari tipe/field GraphQL",
                &self.gql_search.clone(),
                Field::GraphQlSearch,
            ));

        let Some(schema) = &self.gql_schema else {
            return column;
        };
        self.render_graphql_schema(column, schema, cx)
    }

    fn render_graphql_schema(
        &self,
        mut column: gpui::Div,
        schema: &GqlSchema,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        // Field root operasi terpilih: klik untuk toggle pilihan.
        let root_fields = schema.root_fields(self.gql_operation);
        if !root_fields.is_empty() {
            column = column.child(div().text_sm().text_color(theme.text_muted).child(
                gpui::SharedString::from(format!(
                    "Field root {} (klik untuk memilih):",
                    self.gql_operation.label()
                )),
            ));
            let mut row = div().flex().flex_wrap().gap_1();
            for (index, field) in root_fields.iter().enumerate() {
                let name = field.name.clone();
                let selected = self.gql_selected.contains(&field.name);
                row = row.child(
                    ui::editor_tab(
                        &theme,
                        ("gql-root-field", index),
                        &format!("{}: {}", field.name, field.type_name),
                        selected,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if !this.gql_selected.remove(&name) {
                                this.gql_selected.insert(name.clone());
                            }
                            cx.notify();
                        }),
                    ),
                );
            }
            column = column.child(row);
        }
        // Daftar tipe hasil pencarian: klik untuk docs-nya.
        let types = schema.search_types(&self.gql_search);
        column = column.child(div().text_sm().text_color(theme.text_muted).child(
            gpui::SharedString::from(format!("{} tipe (klik untuk dokumentasi):", types.len())),
        ));
        let mut type_row = div().flex().flex_wrap().gap_1();
        for (index, type_def) in types.iter().take(40).enumerate() {
            let name = type_def.name.clone();
            let selected = self.gql_selected_type.as_deref() == Some(type_def.name.as_str());
            type_row = type_row.child(
                ui::editor_tab(
                    &theme,
                    ("gql-type", index),
                    &format!("{} {}", type_def.kind.label(), type_def.name),
                    selected,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.gql_selected_type = Some(name.clone());
                        cx.notify();
                    }),
                ),
            );
        }
        column = column.child(type_row);
        if let Some(type_name) = &self.gql_selected_type {
            if let Some(type_def) = schema.type_by_name(type_name) {
                let docs = type_def.docs_lines().join("\n");
                column = column.child(
                    components::panel(&theme)
                        .id("gql-type-docs")
                        .max_h(px(260.))
                        .overflow_scroll()
                        .font_family(::ui::theme::font::MONO)
                        .text_sm()
                        .text_color(theme.text)
                        .child(gpui::SharedString::from(docs)),
                );
            }
        }
        column
    }

    fn oauth2_authorize_hint(&self) -> Option<gpui::Div> {
        if self.auth_kind != AuthKind::OAuth2 {
            return None;
        }
        let auth = self.build_auth();
        let url = oauth2_authorize_url(&auth, "nyawit")?;
        Some(
            div().w_full().min_w_0().child(
                div()
                    .id("oauth2-authorize-url")
                    .w_full()
                    .min_w_0()
                    .overflow_x_scroll()
                    .whitespace_nowrap()
                    .text_sm()
                    .text_color(self.theme.text_muted)
                    .child(format!(
                        "URL otorisasi (buka di browser, tempel code/token di atas): {url}"
                    )),
            ),
        )
    }

    fn text_area(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: Field,
    ) -> gpui::Div {
        let theme = self.theme;
        let shown = self.display_value(field, value);
        let mut spec = TextField::new(label, &shown, self.active == field);
        spec.leading = Some(match id {
            "auth-field" => Icon::Key,
            "headers-field" => Icon::Terminal,
            "gql-search" => Icon::Search,
            "body-field" | "pre-script-field" | "post-script-field" | "tests-script-field" => {
                Icon::Code
            }
            "assertions-field" => Icon::Check,
            _ => Icon::Layers,
        });
        div().w_full().min_w_0().child(
            components::outlined_text_field(&theme, id, &spec).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.active = field;
                    let text = this.active_text_mut().clone();
                    this.cursor = TextCursor::at_end(&text);
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
        )
    }
}

fn feature_collections_docs_block(
    theme: &Theme,
    block: &domain::response_tools::MdBlock,
) -> gpui::Div {
    use domain::response_tools::MdBlock;
    match block {
        MdBlock::Heading(_, text) => div()
            .text_color(theme.primary)
            .font_weight(gpui::FontWeight::BOLD)
            .child(gpui::SharedString::from(text.clone())),
        MdBlock::Paragraph(text) | MdBlock::Quote(text) => div()
            .text_sm()
            .text_color(theme.text)
            .child(gpui::SharedString::from(text.clone())),
        MdBlock::ListItem(text) => div()
            .text_sm()
            .text_color(theme.text)
            .child(gpui::SharedString::from(format!("• {text}"))),
        MdBlock::Code(text) => div().w_full().min_w_0().child(
            components::panel(theme)
                .id("editor-docs-code")
                .overflow_x_scroll()
                .whitespace_nowrap()
                .font_family(::ui::theme::font::MONO)
                .text_sm()
                .text_color(theme.success)
                .child(gpui::SharedString::from(text.clone())),
        ),
    }
}

impl EventEmitter<EditorEvent> for EditorView {}

impl Render for EditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let url = self.display_value(Field::Url, &self.url.clone());
        let active = self.active;
        let kind = self.kind;
        let method_picker = self.render_method_picker(cx);
        let (send_label, send_icon) = match kind {
            RequestKind::Http | RequestKind::GraphQl => ("Kirim", Icon::Send),
            RequestKind::WebSocket => ("Hubungkan", Icon::Plug),
            RequestKind::Grpc => ("Panggil", Icon::Bolt),
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .items_start()
                    .w_full()
                    .min_w_0()
                    .child(self.render_kind_picker(cx))
                    .child(method_picker)
                    .child(div().flex_1().min_w(px(220.)).child(
                        components::outlined_text_field(
                            &theme,
                            "url-field",
                            &{
                                let mut spec = TextField::new(
                                    "URL",
                                    &url,
                                    active == Field::Url,
                                );
                                spec.leading = Some(Icon::Globe);
                                spec.supporting = Some(
                                    "Ctrl+Enter kirim, Ctrl+S simpan, Ctrl+T tab baru, Ctrl+W tutup",
                                );
                                spec
                            },
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.active = Field::Url;
                                this.cursor = TextCursor::at_end(&this.url.clone());
                                window.focus(&this.focus, cx);
                                cx.notify();
                            }),
                        ),
                    ))
                    .child(
                        div().flex_shrink_0().child(
                        components::extended_fab(&theme, "send-button", send_icon, send_label).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                cx.emit(EditorEvent::Send(Box::new(this.build_request())));
                            }),
                        )),
                    ),
            )
            .child(self.render_tabs(cx))
            .child(self.render_tab_content(cx))
    }
}
