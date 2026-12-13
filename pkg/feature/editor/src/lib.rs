//! feature-editor: editor request (method, URL, headers, body).
//!
//! State editor tinggal di sini; shell menerima event
//! `EditorEvent::Send(request)` saat pengguna menekan Kirim/Enter.

use ::ui::components;
use ::ui::Theme;
use domain::models::{ApiRequest, Header, Method};
use gpui::{
    div, prelude::*, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, Window,
};

mod ui;

pub enum EditorEvent {
    Send(ApiRequest),
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Url,
    Headers,
    Body,
}

#[derive(Clone, Copy, PartialEq)]
enum RequestTab {
    Headers,
    Body,
}

pub struct EditorView {
    theme: Theme,
    method: Method,
    method_menu_open: bool,
    tab: RequestTab,
    url: String,
    headers_text: String,
    body_text: String,
    active: Field,
    focus: FocusHandle,
}

impl EditorView {
    pub fn new(theme: Theme, cx: &mut Context<Self>) -> Self {
        Self {
            theme,
            method: Method::Get,
            method_menu_open: false,
            tab: RequestTab::Headers,
            url: "https://httpbin.org/get".to_string(),
            headers_text: String::new(),
            body_text: String::new(),
            active: Field::Url,
            focus: cx.focus_handle(),
        }
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// Muat request dari collection ke editor.
    pub fn load_request(&mut self, request: ApiRequest, cx: &mut Context<Self>) {
        self.method = request.method;
        self.url = request.url;
        self.headers_text = request
            .headers
            .iter()
            .map(|h| format!("{}: {}", h.name, h.value))
            .collect::<Vec<_>>()
            .join("\n");
        self.body_text = request.body.unwrap_or_default();
        cx.notify();
    }

    fn active_text_mut(&mut self) -> &mut String {
        match self.active {
            Field::Url => &mut self.url,
            Field::Headers => &mut self.headers_text,
            Field::Body => &mut self.body_text,
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "backspace" => {
                self.active_text_mut().pop();
            }
            "enter" => {
                if self.active == Field::Url {
                    cx.emit(EditorEvent::Send(self.build_request()));
                } else {
                    self.active_text_mut().push('\n');
                }
            }
            "tab" => {
                self.active = match self.active {
                    Field::Url => Field::Headers,
                    Field::Headers => Field::Body,
                    Field::Body => Field::Url,
                };
                self.tab = if self.active == Field::Body {
                    RequestTab::Body
                } else {
                    RequestTab::Headers
                };
            }
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    if !event.keystroke.modifiers.control && !event.keystroke.modifiers.platform {
                        self.active_text_mut().push_str(text);
                    }
                }
            }
        }
        cx.notify();
    }

    fn build_request(&self) -> ApiRequest {
        let mut request = ApiRequest::new("gui", self.method, self.url.clone());
        for line in self.headers_text.lines() {
            if let Some((name, value)) = line.split_once(':') {
                request.headers.push(Header::new(name.trim(), value.trim()));
            }
        }
        if !self.body_text.trim().is_empty() {
            request.body = Some(self.body_text.clone());
            if !request
                .headers
                .iter()
                .any(|h| h.name.eq_ignore_ascii_case("content-type"))
            {
                request
                    .headers
                    .push(Header::new("Content-Type", "application/json"));
            }
        }
        request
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
        div()
            .flex()
            .gap_2()
            .child(
                ui::editor_tab(&theme, "tab-headers", "Headers", tab == RequestTab::Headers)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.tab = RequestTab::Headers;
                            this.active = Field::Headers;
                            cx.notify();
                        }),
                    ),
            )
            .child(
                ui::editor_tab(&theme, "tab-body", "Body", tab == RequestTab::Body).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.tab = RequestTab::Body;
                        this.active = Field::Body;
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
        let headers_text = self.headers_text.clone();
        let body_text = self.body_text.clone();
        let active = self.active;
        let tab = self.tab;

        let method_picker = self.render_method_picker(cx);

        let editor = match tab {
            RequestTab::Headers => components::text_field(
                &theme,
                "headers-field",
                "Headers (satu per baris: Nama: nilai)",
                &headers_text,
                active == Field::Headers,
                true,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.active = Field::Headers;
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
            RequestTab::Body => components::text_field(
                &theme,
                "body-field",
                "Body JSON",
                &body_text,
                active == Field::Body,
                true,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.active = Field::Body;
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
        };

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
                    .child(
                        div().flex_1().child(
                            components::text_field(
                                &theme,
                                "url-field",
                                "URL (Enter untuk kirim, Tab pindah field)",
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
                        ),
                    )
                    .child(
                        components::primary_button(&theme, "send-button", "Kirim").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                cx.emit(EditorEvent::Send(this.build_request()));
                            }),
                        ),
                    ),
            )
            .child(self.render_tabs(cx))
            .child(editor)
    }
}
