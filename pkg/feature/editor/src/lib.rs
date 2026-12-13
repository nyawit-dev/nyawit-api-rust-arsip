//! feature-editor: editor request lengkap.
//!
//! Tab Params / Headers / Auth / Body, pilihan jenis body
//! (JSON, raw, form, multipart, GraphQL), indikator validasi JSON,
//! dan shortcut Ctrl+Enter/T/W/S. State tinggal di sini; shell
//! menerima event.

use ::ui::components;
use ::ui::Theme;
use domain::auth::{auth_from_lines, auth_kind_hint, auth_to_lines, oauth2_authorize_url};
use domain::encoding::{join_query, parse_key_value_lines, split_query};
use domain::models::{ApiRequest, Auth, FormField, Header, Method, RequestBody};
use gpui::{
    div, prelude::*, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, Window,
};

mod ui;

pub enum EditorEvent {
    Send(Box<ApiRequest>),
    Save(Box<ApiRequest>),
    NewTab,
    CloseTab,
    Changed,
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Url,
    Params,
    Headers,
    Auth,
    Body,
}

#[derive(Clone, Copy, PartialEq)]
enum RequestTab {
    Params,
    Headers,
    Auth,
    Body,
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

    fn next(self) -> Self {
        let all = AuthKind::all();
        let index = all.iter().position(|kind| *kind == self).unwrap_or(0);
        all[(index + 1) % all.len()]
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
        }
    }

    fn next(self) -> Self {
        match self {
            BodyKind::None => BodyKind::Json,
            BodyKind::Json => BodyKind::Raw,
            BodyKind::Raw => BodyKind::Form,
            BodyKind::Form => BodyKind::Multipart,
            BodyKind::Multipart => BodyKind::GraphQl,
            BodyKind::GraphQl => BodyKind::None,
        }
    }
}

pub struct EditorView {
    theme: Theme,
    name: String,
    method: Method,
    method_menu_open: bool,
    tab: RequestTab,
    url: String,
    params_text: String,
    headers_text: String,
    auth_kind: AuthKind,
    auth_text: String,
    body_kind: BodyKind,
    body_text: String,
    active: Field,
    dirty: bool,
    focus: FocusHandle,
}

impl EditorView {
    pub fn new(theme: Theme, cx: &mut Context<Self>) -> Self {
        Self {
            theme,
            name: "Request baru".to_string(),
            method: Method::Get,
            method_menu_open: false,
            tab: RequestTab::Params,
            url: "https://httpbin.org/get".to_string(),
            params_text: String::new(),
            headers_text: String::new(),
            auth_kind: AuthKind::None,
            auth_text: String::new(),
            body_kind: BodyKind::None,
            body_text: String::new(),
            active: Field::Url,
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

    pub fn mark_saved(&mut self, cx: &mut Context<Self>) {
        self.dirty = false;
        cx.notify();
    }

    /// Muat request dari collection/history ke editor.
    pub fn load_request(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        self.name.clone_from(&request.name);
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
        };
        self.body_text = request.body.editor_text();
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
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        if ctrl {
            match key {
                "enter" => cx.emit(EditorEvent::Send(Box::new(self.build_request()))),
                "s" => cx.emit(EditorEvent::Save(Box::new(self.build_request()))),
                "t" => cx.emit(EditorEvent::NewTab),
                "w" => cx.emit(EditorEvent::CloseTab),
                _ => {}
            }
            return;
        }
        match key {
            "backspace" => {
                self.active_text_mut().pop();
                self.dirty = true;
            }
            "enter" => {
                if self.active == Field::Url {
                    cx.emit(EditorEvent::Send(Box::new(self.build_request())));
                } else {
                    self.active_text_mut().push('\n');
                    self.dirty = true;
                }
            }
            "tab" => {
                self.active = match self.active {
                    Field::Url => Field::Params,
                    Field::Params => Field::Headers,
                    Field::Headers => Field::Auth,
                    Field::Auth => Field::Body,
                    Field::Body => Field::Url,
                };
                self.tab = match self.active {
                    Field::Params | Field::Url => RequestTab::Params,
                    Field::Headers => RequestTab::Headers,
                    Field::Auth => RequestTab::Auth,
                    Field::Body => RequestTab::Body,
                };
            }
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    self.active_text_mut().push_str(text);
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
                content_type: "text/plain".to_string(),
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
    fn render_method_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let method = self.method;
        let mut picker = div().flex().flex_col().gap_1().child(
            components::ghost_button(&theme, "method-button", method.to_string()).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.method_menu_open = !this.method_menu_open;
                    cx.notify();
                }),
            ),
        );
        if self.method_menu_open {
            for candidate in Method::all() {
                picker = picker.child(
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
                            this.method_menu_open = false;
                            this.dirty = true;
                            cx.emit(EditorEvent::Changed);
                            cx.notify();
                        }),
                    ),
                );
            }
        }
        picker
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let tab = self.tab;
        let mut row = div().flex().gap_2();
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
        row
    }

    fn render_tab_content(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        match self.tab {
            RequestTab::Params => self.text_area(
                cx,
                "params-field",
                "Query params (satu per baris kunci=nilai, # untuk nonaktif; tersinkron ke URL)",
                &self.params_text.clone(),
                Field::Params,
            ),
            RequestTab::Headers => self.text_area(
                cx,
                "headers-field",
                "Headers (satu per baris: Nama: nilai)",
                &self.headers_text.clone(),
                Field::Headers,
            ),
            RequestTab::Auth => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    components::ghost_button(
                        &theme,
                        "auth-kind",
                        format!("Auth: {} (klik ganti)", self.auth_kind.label()),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.auth_kind = this.auth_kind.next();
                            if this.auth_text.trim().is_empty() {
                                this.auth_text =
                                    auth_to_lines(&auth_from_lines(this.auth_kind.kind_name(), ""));
                            }
                            this.dirty = true;
                            cx.notify();
                        }),
                    ),
                )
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
                    .child(
                        components::ghost_button(
                            &theme,
                            "body-kind",
                            format!("Body: {} (klik ganti)", self.body_kind.label()),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.body_kind = this.body_kind.next();
                                this.dirty = true;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(self.text_area(
                        cx,
                        "body-field",
                        "Isi body",
                        &self.body_text.clone(),
                        Field::Body,
                    ));
                if let Some(status) = self.json_status() {
                    column = column.child(ui::json_indicator(&theme, &status));
                }
                column
            }
        }
    }

    fn oauth2_authorize_hint(&self) -> Option<gpui::Div> {
        if self.auth_kind != AuthKind::OAuth2 {
            return None;
        }
        let auth = self.build_auth();
        let url = oauth2_authorize_url(&auth, "nyawit")?;
        Some(
            div()
                .text_sm()
                .text_color(self.theme.text_muted)
                .child(format!(
                    "URL otorisasi (buka di browser, tempel code/token di atas): {url}"
                )),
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
        div().child(
            components::text_field(&theme, id, label, value, self.active == field, true)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.active = field;
                        window.focus(&this.focus, cx);
                        cx.notify();
                    }),
                ),
        )
    }
}

impl EventEmitter<EditorEvent> for EditorView {}

impl Render for EditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let url = self.url.clone();
        let active = self.active;
        let method_picker = self.render_method_picker(cx);

        div()
            .flex()
            .flex_col()
            .gap_3()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_start()
                    .child(method_picker)
                    .child(div().flex_1().child(
                        components::text_field(
                            &theme,
                            "url-field",
                            "URL (Ctrl+Enter kirim, Ctrl+S simpan, Ctrl+T tab baru, Ctrl+W tutup)",
                            &url,
                            active == Field::Url,
                            true,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.active = Field::Url;
                                window.focus(&this.focus, cx);
                                cx.notify();
                            }),
                        ),
                    ))
                    .child(
                        components::primary_button(&theme, "send-button", "Kirim").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                cx.emit(EditorEvent::Send(Box::new(this.build_request())));
                            }),
                        ),
                    ),
            )
            .child(self.render_tabs(cx))
            .child(self.render_tab_content(cx))
    }
}
