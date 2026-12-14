//! feature-grpc: panel gRPC — URL server, file .proto atau
//! server reflection, daftar method, data JSON (satu objek, atau
//! array objek untuk client/bidi-streaming), metadata, hasil.
//!
//! Transport + kompilasi proto tinggal di core; fitur ini hanya
//! state + event. Auth dari tab Auth editor.

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::{apply_text_key, Icon, TextCursor, TextKeyOutcome, Theme};
use domain::models::{ApiRequest, Auth, GrpcConfig, Header, RequestBody};
use gpui::{
    div, prelude::*, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, Window,
};

mod ui;

/// Konfigurasi panggilan gRPC dari panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrpcCallConfig {
    pub url: String,
    pub proto_path: String,
    pub use_reflection: bool,
    pub method: String,
    /// Teks data: objek JSON, atau array JSON untuk streaming.
    pub data_text: String,
    pub metadata: Vec<Header>,
    pub auth: Auth,
}

pub enum GrpcEvent {
    Call(Box<GrpcCallConfig>),
    ListMethods(Box<GrpcCallConfig>),
    /// Minta shell membuka pemilih file native untuk .proto.
    PickProtoFile,
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Url,
    ProtoPath,
    Method,
    Metadata,
    Data,
}

pub struct GrpcView {
    theme: Theme,
    url: String,
    proto_path: String,
    use_reflection: bool,
    method: String,
    metadata_text: String,
    data_text: String,
    auth: Auth,
    methods: Vec<String>,
    status: String,
    result: String,
    active: Field,
    cursor: TextCursor,
    focus: FocusHandle,
}

impl GrpcView {
    pub fn new(theme: Theme, cx: &mut Context<Self>) -> Self {
        let url = "http://localhost:50051".to_string();
        let cursor = TextCursor::at_end(&url);
        Self {
            theme,
            url,
            proto_path: String::new(),
            use_reflection: false,
            method: String::new(),
            metadata_text: String::new(),
            data_text: "{}".to_string(),
            auth: Auth::None,
            methods: Vec::new(),
            status: "isi URL + file .proto (atau reflection), lalu Daftar method".to_string(),
            result: String::new(),
            active: Field::Url,
            cursor,
            focus: cx.focus_handle(),
        }
    }

    /// Muat konfigurasi dari request editor (kind gRPC).
    pub fn load_request(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        if request.url.contains("://") && !request.url.starts_with("ws") {
            self.url.clone_from(&request.url);
        }
        self.auth = request.auth.clone();
        self.metadata_text = request
            .headers
            .iter()
            .map(|header| format!("{}={}", header.name, header.value))
            .collect::<Vec<_>>()
            .join("\n");
        if let Some(grpc) = &request.grpc {
            self.proto_path.clone_from(&grpc.proto_path);
            self.method.clone_from(&grpc.method);
            self.use_reflection = grpc.use_reflection;
        }
        if let RequestBody::Json(text) = &request.body {
            if !text.trim().is_empty() {
                self.data_text.clone_from(text);
            }
        }
        cx.notify();
    }

    pub fn config(&self) -> GrpcCallConfig {
        let metadata = self
            .metadata_text
            .lines()
            .filter_map(|line| {
                let (key, value) = line.split_once('=')?;
                if key.trim().is_empty() {
                    None
                } else {
                    Some(Header::new(key.trim(), value.trim()))
                }
            })
            .collect();
        GrpcCallConfig {
            url: self.url.trim().to_string(),
            proto_path: self.proto_path.trim().to_string(),
            use_reflection: self.use_reflection,
            method: self.method.trim().to_string(),
            data_text: self.data_text.clone(),
            metadata,
            auth: self.auth.clone(),
        }
    }

    /// Konfigurasi untuk disimpan ke request (collection).
    pub fn grpc_config(&self) -> GrpcConfig {
        GrpcConfig {
            proto_path: self.proto_path.trim().to_string(),
            method: self.method.trim().to_string(),
            use_reflection: self.use_reflection,
        }
    }

    /// Path .proto hasil pemilih file native dari shell.
    pub fn set_proto_path(&mut self, path: String, cx: &mut Context<Self>) {
        self.proto_path = path;
        self.use_reflection = false;
        cx.notify();
    }

    pub fn set_methods(&mut self, methods: Vec<String>, cx: &mut Context<Self>) {
        self.status = format!("{} method ditemukan", methods.len());
        self.methods = methods;
        cx.notify();
    }

    pub fn set_status(&mut self, status: String, cx: &mut Context<Self>) {
        self.status = status;
        cx.notify();
    }

    pub fn set_result(&mut self, result: String, cx: &mut Context<Self>) {
        self.result = result;
        cx.notify();
    }

    fn active_text_mut(&mut self) -> &mut String {
        match self.active {
            Field::Url => &mut self.url,
            Field::ProtoPath => &mut self.proto_path,
            Field::Method => &mut self.method,
            Field::Metadata => &mut self.metadata_text,
            Field::Data => &mut self.data_text,
        }
    }

    fn field_text(&self, field: Field) -> &str {
        match field {
            Field::Url => &self.url,
            Field::ProtoPath => &self.proto_path,
            Field::Method => &self.method,
            Field::Metadata => &self.metadata_text,
            Field::Data => &self.data_text,
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "tab" {
            self.active = match self.active {
                Field::Url => Field::ProtoPath,
                Field::ProtoPath => Field::Method,
                Field::Method => Field::Metadata,
                Field::Metadata => Field::Data,
                Field::Data => Field::Url,
            };
            self.cursor = TextCursor::at_end(self.field_text(self.active));
            cx.notify();
            return;
        }
        let multiline = matches!(self.active, Field::Metadata | Field::Data);
        let mut cursor = self.cursor;
        let outcome = apply_text_key(self.active_text_mut(), &mut cursor, event, multiline, cx);
        self.cursor = cursor;
        if outcome == TextKeyOutcome::Submit && !multiline {
            cx.emit(GrpcEvent::Call(Box::new(self.config())));
        }
        cx.notify();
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
        let is_active = self.active == field;
        let display = if is_active {
            self.cursor.render_marked(value)
        } else {
            value.to_string()
        };
        let mut spec = TextField::new(label, &display, is_active);
        spec.leading = Some(match id {
            "grpc-url" => Icon::Globe,
            "grpc-proto" => Icon::FolderOpen,
            "grpc-method" => Icon::Code,
            "grpc-metadata" => Icon::Key,
            _ => Icon::Terminal,
        });
        spec.multiline = matches!(field, Field::Metadata | Field::Data);
        div().w_full().min_w_0().child(
            components::outlined_text_field(&theme, id, &spec).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.active = field;
                    this.cursor = TextCursor::at_end(this.field_text(field));
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
        )
    }
}

impl GrpcView {
    fn render_methods(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let method = self.method.clone();
        let mut methods_column = div().flex().flex_col().gap_1().w_full().min_w_0();
        if self.methods.is_empty() {
            methods_column = methods_column.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Belum ada daftar method — tekan Daftar method (reflection/.proto)."),
            );
        }
        for (index, spec) in self.methods.iter().enumerate() {
            let spec_clone = spec.clone();
            methods_column = methods_column.child(
                ui::method_row(&theme, ("grpc-method", index), spec, spec == &method)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.method.clone_from(&spec_clone);
                            cx.notify();
                        }),
                    ),
            );
        }
        methods_column
    }
}

impl GrpcView {
    fn render_actions(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                components::extended_fab(&theme, "grpc-call", Icon::Bolt, "Panggil").on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.emit(GrpcEvent::Call(Box::new(this.config())));
                    }),
                ),
            )
            .child(
                components::button(
                    &theme,
                    "grpc-list",
                    ButtonVariant::Tonal,
                    Some(Icon::Layers),
                    "Daftar method",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.emit(GrpcEvent::ListMethods(Box::new(this.config())));
                    }),
                ),
            )
    }
}

impl EventEmitter<GrpcEvent> for GrpcView {}

impl Render for GrpcView {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let methods_column = self.render_methods(cx);
        let result = if self.result.is_empty() {
            "(belum ada hasil panggilan)".to_string()
        } else {
            self.result.clone()
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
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
                    .child(ui::section_title(&theme, "gRPC"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(theme.text_muted)
                            .child(gpui::SharedString::from(self.status.clone())),
                    ),
            )
            .child(self.text_area(
                cx,
                "grpc-url",
                "URL server (http://host:port, https:// untuk TLS)",
                &self.url.clone(),
                Field::Url,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .items_start()
                    .w_full()
                    .min_w_0()
                    .child(div().flex_1().min_w(gpui::px(220.)).child(self.text_area(
                        cx,
                        "grpc-proto",
                        "File .proto (kosongkan bila reflection)",
                        &self.proto_path.clone(),
                        Field::ProtoPath,
                    )))
                    .child(
                        components::button(
                            &theme,
                            "grpc-pick-proto",
                            ButtonVariant::Text,
                            Some(Icon::FolderOpen),
                            "Pilih .proto...",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_, _, _, cx| cx.emit(GrpcEvent::PickProtoFile)),
                        ),
                    )
                    .child(
                        components::filter_chip(
                            &theme,
                            "grpc-reflection",
                            if self.use_reflection {
                                "Sumber skema: reflection"
                            } else {
                                "Sumber skema: file .proto"
                            },
                            self.use_reflection,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.use_reflection = !this.use_reflection;
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(self.text_area(
                cx,
                "grpc-method",
                "Method (pkg.Service/Method)",
                &self.method.clone(),
                Field::Method,
            ))
            .child(components::scroll_area(
                "grpc-methods-scroll",
                240.,
                methods_column,
            ))
            .child(self.text_area(
                cx,
                "grpc-metadata",
                "Metadata (satu per baris kunci=nilai; auth dari tab Auth)",
                &self.metadata_text.clone(),
                Field::Metadata,
            ))
            .child(self.text_area(
                cx,
                "grpc-data",
                "Data JSON (objek, atau array objek untuk client/bidi-streaming)",
                &self.data_text.clone(),
                Field::Data,
            ))
            .child(self.render_actions(cx))
            .child(ui::result_panel(&theme, &result))
    }
}

impl ::ui::ThemedView for GrpcView {
    fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }
}
