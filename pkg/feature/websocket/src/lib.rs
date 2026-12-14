//! feature-websocket: panel WebSocket — URL, headers handshake,
//! connect/close/ping, kirim pesan teks, dan log pesan.
//!
//! Transport tinggal di core; fitur ini hanya state + event.
//! Auth diambil dari tab Auth editor (subset Bearer/Basic/API
//! key/OAuth2) dan dibawa lewat `load_request`.

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::{apply_text_key, Icon, TextCursor, TextKeyOutcome, Theme};
use domain::models::{ApiRequest, Auth, Header};
use domain::websocket::{WsConfig, WsLog, WsLogEntry, WsState};
use gpui::{
    div, prelude::*, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, Window,
};

mod ui;

pub enum WebSocketEvent {
    Connect(Box<WsConfig>),
    Send(String),
    Ping,
    Close,
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Url,
    Headers,
    Message,
}

pub struct WebSocketView {
    theme: Theme,
    url: String,
    headers_text: String,
    message_text: String,
    auth: Auth,
    log: WsLog,
    state: WsState,
    active: Field,
    cursor: TextCursor,
    focus: FocusHandle,
}

impl WebSocketView {
    pub fn new(theme: Theme, cx: &mut Context<Self>) -> Self {
        let url = "ws://localhost:9000/echo".to_string();
        let cursor = TextCursor::at_end(&url);
        Self {
            theme,
            url,
            headers_text: String::new(),
            message_text: String::new(),
            auth: Auth::None,
            log: WsLog::default(),
            state: WsState::Disconnected,
            active: Field::Url,
            cursor,
            focus: cx.focus_handle(),
        }
    }

    /// Muat URL/headers/auth dari request editor.
    pub fn load_request(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        if request.url.starts_with("ws://") || request.url.starts_with("wss://") {
            self.url.clone_from(&request.url);
        }
        self.headers_text = request
            .headers
            .iter()
            .map(|header| format!("{}: {}", header.name, header.value))
            .collect::<Vec<_>>()
            .join("\n");
        self.auth = request.auth.clone();
        cx.notify();
    }

    pub fn config(&self) -> WsConfig {
        let mut config = WsConfig::new(self.url.trim().to_string());
        config.auth = self.auth.clone();
        for line in self.headers_text.lines() {
            if let Some((name, value)) = line.split_once(':') {
                if !name.trim().is_empty() {
                    config.headers.push(Header::new(name.trim(), value.trim()));
                }
            }
        }
        config
    }

    pub fn push_log(&mut self, entry: WsLogEntry, cx: &mut Context<Self>) {
        self.log.push(entry);
        cx.notify();
    }

    pub fn set_state(&mut self, state: WsState, cx: &mut Context<Self>) {
        self.state = state;
        cx.notify();
    }

    pub fn state(&self) -> &WsState {
        &self.state
    }

    fn active_text_mut(&mut self) -> &mut String {
        match self.active {
            Field::Url => &mut self.url,
            Field::Headers => &mut self.headers_text,
            Field::Message => &mut self.message_text,
        }
    }

    fn field_text(&self, field: Field) -> &str {
        match field {
            Field::Url => &self.url,
            Field::Headers => &self.headers_text,
            Field::Message => &self.message_text,
        }
    }

    fn send_message(&mut self, cx: &mut Context<Self>) {
        if self.message_text.is_empty() {
            return;
        }
        let message = std::mem::take(&mut self.message_text);
        if self.active == Field::Message {
            self.cursor = TextCursor::default();
        }
        cx.emit(WebSocketEvent::Send(message));
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "tab" {
            self.active = match self.active {
                Field::Url => Field::Headers,
                Field::Headers => Field::Message,
                Field::Message => Field::Url,
            };
            self.cursor = TextCursor::at_end(self.field_text(self.active));
            cx.notify();
            return;
        }
        let multiline = self.active == Field::Headers;
        let mut cursor = self.cursor;
        let outcome = apply_text_key(self.active_text_mut(), &mut cursor, event, multiline, cx);
        self.cursor = cursor;
        if outcome == TextKeyOutcome::Submit && !multiline {
            if self.active == Field::Message {
                self.send_message(cx);
            } else {
                cx.emit(WebSocketEvent::Connect(Box::new(self.config())));
            }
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
            "ws-url" => Icon::Plug,
            "ws-headers" => Icon::Key,
            _ => Icon::Send,
        });
        spec.multiline = field == Field::Headers;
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

impl EventEmitter<WebSocketEvent> for WebSocketView {}

impl Render for WebSocketView {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let state = self.state.clone();
        let mut log_column = div().flex().flex_col().gap_1().flex_1().w_full().min_w_0();
        if self.log.entries.is_empty() {
            log_column = log_column.child(components::empty_state(
                &theme,
                Icon::Plug,
                "Belum ada pesan",
                "Tekan Hubungkan untuk memulai sesi WebSocket.",
            ));
        }
        for entry in self.log.entries.iter().rev().take(50).rev() {
            log_column = log_column.child(ui::log_row(&theme, entry));
        }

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
                    .child(ui::section_title(&theme, "WebSocket"))
                    .child(ui::state_badge(&theme, &state)),
            )
            .child(self.text_area(
                cx,
                "ws-url",
                "URL WebSocket (ws:// atau wss://)",
                &self.url.clone(),
                Field::Url,
            ))
            .child(self.text_area(
                cx,
                "ws-headers",
                "Headers handshake (satu per baris: Nama: nilai; auth dari tab Auth)",
                &self.headers_text.clone(),
                Field::Headers,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        components::button(
                            &theme,
                            "ws-connect",
                            ButtonVariant::Filled,
                            Some(Icon::Plug),
                            "Hubungkan",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                cx.emit(WebSocketEvent::Connect(Box::new(this.config())));
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ws-close",
                            ButtonVariant::Outlined,
                            Some(Icon::Stop),
                            "Putuskan",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_, _, _, cx| cx.emit(WebSocketEvent::Close)),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ws-ping",
                            ButtonVariant::Tonal,
                            Some(Icon::Bolt),
                            "Ping",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_, _, _, cx| cx.emit(WebSocketEvent::Ping)),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ws-clear",
                            ButtonVariant::Text,
                            Some(Icon::Trash),
                            "Bersihkan log",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.log.clear();
                                cx.notify();
                            }),
                        ),
                    ),
            )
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
                        "ws-message",
                        "Pesan teks (Enter untuk kirim)",
                        &self.message_text.clone(),
                        Field::Message,
                    )))
                    .child(
                        components::extended_fab(&theme, "ws-send", Icon::Send, "Kirim pesan")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.send_message(cx)),
                            ),
                    ),
            )
            .child(components::scroll_area("ws-log-scroll", 320., log_column))
    }
}

impl ::ui::ThemedView for WebSocketView {
    fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }
}
