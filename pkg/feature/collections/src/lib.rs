//! feature-collections: sidebar pohon collection -> request.
//!
//! Fitur adalah entity GPUI sendiri; komunikasi ke shell lewat
//! event `CollectionsEvent::Selected`, bukan callback acak.

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::Icon;
use ::ui::Theme;
use domain::auth::{auth_from_lines, auth_to_lines};
use domain::models::{ApiRequest, Auth, Collection};
use gpui::{
    div, prelude::*, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, Window,
};

mod ui;

pub enum CollectionsEvent {
    /// Request terpilih + collection-nya (auth inherit, variabel,
    /// script/folder inheritance untuk runner scripting).
    Selected(Box<ApiRequest>, Box<Collection>),
    /// Path file/folder import (auto-detect Postman/Bruno/
    /// OpenAPI/Insomnia/WSDL/YAML/cURL di shell via migration).
    ImportCollection(String),
    /// Export collection bernama ini (shell menulis YAML).
    ExportCollection(String),
    /// Auth collection diubah dari sidebar; shell menyimpan.
    SetAuth(String, Box<Auth>),
}

pub struct CollectionsView {
    theme: Theme,
    collections: Vec<Collection>,
    import_path: String,
    import_active: bool,
    editing_auth: Option<usize>,
    auth_text: String,
    focus: FocusHandle,
}

impl CollectionsView {
    pub fn new(theme: Theme, collections: Vec<Collection>, cx: &mut Context<Self>) -> Self {
        Self {
            theme,
            collections,
            import_path: String::new(),
            import_active: false,
            editing_auth: None,
            auth_text: String::new(),
            focus: cx.focus_handle(),
        }
    }

    pub fn set_collections(&mut self, collections: Vec<Collection>, cx: &mut Context<Self>) {
        self.collections = collections;
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.editing_auth.is_some() {
            match event.keystroke.key.as_str() {
                "backspace" => {
                    self.auth_text.pop();
                }
                "enter" => self.auth_text.push('\n'),
                "escape" => self.editing_auth = None,
                _ => {
                    if let Some(text) = &event.keystroke.key_char {
                        if !event.keystroke.modifiers.control && !event.keystroke.modifiers.platform
                        {
                            self.auth_text.push_str(text);
                        }
                    }
                }
            }
            cx.notify();
            return;
        }
        if !self.import_active {
            return;
        }
        match event.keystroke.key.as_str() {
            "backspace" => {
                self.import_path.pop();
            }
            "enter" => {
                if !self.import_path.trim().is_empty() {
                    cx.emit(CollectionsEvent::ImportCollection(
                        self.import_path.trim().to_string(),
                    ));
                }
            }
            "escape" => self.import_active = false,
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    if !event.keystroke.modifiers.control && !event.keystroke.modifiers.platform {
                        self.import_path.push_str(text);
                    }
                }
            }
        }
        cx.notify();
    }
}

impl EventEmitter<CollectionsEvent> for CollectionsView {}

impl Render for CollectionsView {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let mut sidebar = div()
            .flex()
            .flex_col()
            .gap_2()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(ui::section_title(&theme, "Collections"));
        if self.collections.is_empty() {
            sidebar = sidebar.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("(belum ada collection tersimpan)"),
            );
        }
        for (ci, collection) in self.collections.iter().enumerate() {
            sidebar = sidebar.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().child(ui::tree_item(
                        &theme,
                        ("collection", ci),
                        None,
                        collection.name.clone(),
                        false,
                    )))
                    .child(
                        components::button(
                            &theme,
                            "collection-auth",
                            ButtonVariant::Tonal,
                            Some(Icon::Key),
                            format!("auth: {}", collection.auth.label()),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                if this.editing_auth == Some(ci) {
                                    this.editing_auth = None;
                                } else if let Some(collection) = this.collections.get(ci) {
                                    this.editing_auth = Some(ci);
                                    this.auth_text = format!(
                                        "type={}\n{}",
                                        collection.auth.kind_name(),
                                        auth_to_lines(&collection.auth)
                                    );
                                    window.focus(&this.focus, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    ),
            );
            {
                let export_name = collection.name.clone();
                sidebar = sidebar.child(
                    components::button(
                        &theme,
                        "collection-export",
                        ButtonVariant::Text,
                        Some(Icon::Export),
                        "Export YAML",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |_this, _, _, cx| {
                            cx.emit(CollectionsEvent::ExportCollection(export_name.clone()));
                            cx.notify();
                        }),
                    ),
                );
            }
            if self.editing_auth == Some(ci) {
                let collection_name = collection.name.clone();
                sidebar = sidebar
                    .child(components::outlined_text_field(
                        &theme,
                        "collection-auth-field",
                        &{
                            let mut spec = TextField::new(
                                "Auth collection",
                                &self.auth_text,
                                true,
                            );
                            spec.leading = Some(Icon::Key);
                            spec.supporting = Some(
                                "Baris type=none|bearer|basic|api_key|digest|oauth1|oauth2|aws_sig_v4|wsse|edgegrid|ntlm lalu field kunci=nilai",
                            );
                            spec
                        },
                    ))
                    .child(
                        components::button(&theme, "collection-auth-save", ButtonVariant::Filled, Some(Icon::Save), "Simpan auth")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    let mut lines = this.auth_text.lines();
                                    let kind = lines
                                        .next()
                                        .and_then(|line| line.split_once('='))
                                        .map_or("none", |(_, kind)| kind.trim())
                                        .to_string();
                                    let rest = lines.collect::<Vec<_>>().join("\n");
                                    let auth = auth_from_lines(&kind, &rest);
                                    this.editing_auth = None;
                                    cx.emit(CollectionsEvent::SetAuth(
                                        collection_name.clone(),
                                        Box::new(auth),
                                    ));
                                    cx.notify();
                                }),
                            ),
                    );
            }
            for (ri, request) in collection.requests.iter().enumerate() {
                let label = request.name.clone();
                let method_label = request.method.to_string();
                sidebar = sidebar.child(
                    ui::tree_item(
                        &theme,
                        ("request", ci * 1000 + ri),
                        Some(&method_label),
                        label,
                        false,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(req) = this
                                .collections
                                .get(ci)
                                .and_then(|c| c.requests.get(ri))
                                .cloned()
                            {
                                let collection =
                                    this.collections.get(ci).cloned().unwrap_or_default();
                                cx.emit(CollectionsEvent::Selected(
                                    Box::new(req),
                                    Box::new(collection),
                                ));
                            }
                            cx.notify();
                        }),
                    ),
                );
            }
        }
        sidebar = sidebar
            .child(components::filled_text_field(&theme, "import-path", &{
                let mut spec =
                    TextField::new("Import collection", &self.import_path, self.import_active);
                spec.leading = Some(Icon::Import);
                spec.supporting =
                    Some("Path file/folder Bruno/Postman/OpenAPI/Insomnia/WSDL/YAML lalu Enter");
                spec
            }))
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
                            this.import_active = true;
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
        sidebar
    }
}
