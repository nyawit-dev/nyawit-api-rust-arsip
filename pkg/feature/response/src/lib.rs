//! feature-response: panel response dengan syntax highlighting JSON
//! custom, toggle pretty/raw, tab Tests (hasil test/assertion +
//! log script), tab Preview (`bru.visualize` HTML), dan log
//! streaming SSE (mulai/berhenti memakai URL + headers + auth
//! request aktif).

use std::fmt::Write as _;

use ::ui::components::{self, ButtonVariant};
use ::ui::Icon;
use ::ui::Theme;
use domain::highlight::{highlight_json, TokenKind};
use domain::models::ApiResponse;
use domain::scripting::TestResult;
use gpui::{div, prelude::*, Context, EventEmitter, MouseButton, SharedString, Window};

mod ui;

pub enum ResponseEvent {
    StartSse,
    StopSse,
}

#[derive(Clone, Copy, PartialEq)]
enum ResponseTab {
    Body,
    Tests,
    Preview,
}

pub struct ResponseView {
    theme: Theme,
    response: Option<ApiResponse>,
    pretty: bool,
    tab: ResponseTab,
    tests: Vec<TestResult>,
    script_logs: Vec<String>,
    visualize_html: Option<String>,
    stream_log: Vec<String>,
    streaming: bool,
}

impl ResponseView {
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            response: None,
            pretty: true,
            tab: ResponseTab::Body,
            tests: Vec::new(),
            script_logs: Vec::new(),
            visualize_html: None,
            stream_log: Vec::new(),
            streaming: false,
        }
    }

    pub fn set_response(&mut self, response: &ApiResponse, cx: &mut Context<Self>) {
        self.response = Some(response.clone());
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.response = None;
        self.tests.clear();
        self.script_logs.clear();
        self.visualize_html = None;
        cx.notify();
    }

    /// Hasil test/assertion + log script + visualize dari runner.
    pub fn set_script_results(
        &mut self,
        tests: Vec<TestResult>,
        script_logs: Vec<String>,
        visualize_html: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.tests = tests;
        self.script_logs = script_logs;
        self.visualize_html = visualize_html;
        cx.notify();
    }

    /// Tambah baris log streaming SSE (dibatasi 200 baris).
    pub fn append_stream_line(&mut self, line: String, cx: &mut Context<Self>) {
        self.stream_log.push(line);
        if self.stream_log.len() > 200 {
            let excess = self.stream_log.len() - 200;
            self.stream_log.drain(..excess);
        }
        cx.notify();
    }

    pub fn set_streaming(&mut self, streaming: bool, cx: &mut Context<Self>) {
        self.streaming = streaming;
        cx.notify();
    }

    pub fn clear_stream(&mut self, cx: &mut Context<Self>) {
        self.stream_log.clear();
        cx.notify();
    }

    fn body_lines(&self) -> Vec<Vec<(String, TokenKind)>> {
        let Some(response) = &self.response else {
            return Vec::new();
        };
        let text = if self.pretty {
            response.pretty_body()
        } else {
            response.body.clone()
        };
        if response.is_json() {
            highlight_json(&text)
                .into_iter()
                .flat_map(|token| {
                    // Token bisa mengandung newline (spasi antar token):
                    // pecah per baris agar render per baris rapi.
                    let mut parts = Vec::new();
                    let mut first = true;
                    for piece in token.text.split('\n') {
                        if !first {
                            parts.push(("\n".to_string(), TokenKind::Plain));
                        }
                        if !piece.is_empty() {
                            parts.push((piece.to_string(), token.kind));
                        }
                        first = false;
                    }
                    parts
                })
                .fold(vec![Vec::new()], |mut lines, (text, kind)| {
                    if text == "\n" {
                        lines.push(Vec::new());
                    } else {
                        lines.last_mut().expect("baris").push((text, kind));
                    }
                    lines
                })
        } else {
            text.lines()
                .map(|line| vec![(line.to_string(), TokenKind::Plain)])
                .collect()
        }
    }
}

impl ResponseView {
    fn stream_panel(&self, theme: &Theme) -> gpui::Div {
        let mut log_panel = components::panel(theme).flex().flex_col().gap_1();
        log_panel = log_panel.child(ui::section_title(
            theme,
            if self.streaming {
                "Stream SSE (berjalan)"
            } else {
                "Stream SSE"
            },
        ));
        for line in self.stream_log.iter().rev().take(50).rev() {
            log_panel = log_panel.child(
                div()
                    .text_sm()
                    .font_family(::ui::theme::font::MONO)
                    .text_color(theme.success)
                    .child(SharedString::from(line.clone())),
            );
        }
        log_panel
    }
}

impl Render for ResponseView {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let pretty = self.pretty;
        let mut column = div().flex().flex_col().gap_3().flex_1().child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(ui::section_title(&theme, "Response"))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            components::button(
                                &theme,
                                "sse-toggle",
                                ButtonVariant::Tonal,
                                Some(if self.streaming {
                                    Icon::Stop
                                } else {
                                    Icon::Play
                                }),
                                if self.streaming {
                                    "SSE: Berhenti"
                                } else {
                                    "SSE: Mulai stream"
                                },
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    if this.streaming {
                                        cx.emit(ResponseEvent::StopSse);
                                    } else {
                                        cx.emit(ResponseEvent::StartSse);
                                    }
                                }),
                            ),
                        )
                        .child(
                            components::button(
                                &theme,
                                "sse-clear",
                                ButtonVariant::Text,
                                Some(Icon::Trash),
                                "Bersihkan log",
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.stream_log.clear();
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .child(
                    components::filter_chip(
                        &theme,
                        "pretty-toggle",
                        if pretty { "Pretty" } else { "Raw" },
                        pretty,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.pretty = !this.pretty;
                            cx.notify();
                        }),
                    ),
                ),
        );

        let passed = self.tests.iter().filter(|test| test.passed).count();
        let tab = self.tab;
        column = column.child(
            div()
                .flex()
                .gap_2()
                .child(
                    components::filter_chip(
                        &theme,
                        "response-tab-body",
                        "Body",
                        tab == ResponseTab::Body,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.tab = ResponseTab::Body;
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    components::filter_chip(
                        &theme,
                        "response-tab-tests",
                        format!("Tests {passed}/{}", self.tests.len()),
                        tab == ResponseTab::Tests,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.tab = ResponseTab::Tests;
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    components::filter_chip(
                        &theme,
                        "response-tab-preview",
                        "Preview",
                        tab == ResponseTab::Preview,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.tab = ResponseTab::Preview;
                            cx.notify();
                        }),
                    ),
                ),
        );
        if tab == ResponseTab::Tests {
            let mut panel = components::panel(&theme).flex().flex_col().gap_1();
            if self.tests.is_empty() && self.script_logs.is_empty() {
                panel = panel.child(ui::response_viewer(
                    &theme,
                    SharedString::from("(belum ada test — isi tab Tests/Assertions lalu Kirim)"),
                ));
            }
            for test in &self.tests {
                let line = if test.detail.is_empty() {
                    format!(
                        "[{}] {}",
                        if test.passed { "LULUS" } else { "GAGAL" },
                        test.name
                    )
                } else {
                    format!(
                        "[{}] {} ({})",
                        if test.passed { "LULUS" } else { "GAGAL" },
                        test.name,
                        test.detail
                    )
                };
                panel = panel.child(
                    div()
                        .text_sm()
                        .font_family(::ui::theme::font::MONO)
                        .text_color(if test.passed {
                            theme.success
                        } else {
                            theme.error
                        })
                        .child(SharedString::from(line)),
                );
            }
            for line in &self.script_logs {
                panel = panel.child(
                    div()
                        .text_sm()
                        .font_family(::ui::theme::font::MONO)
                        .text_color(theme.text_muted)
                        .child(SharedString::from(format!("[script] {line}"))),
                );
            }
            column = column.child(panel);
        } else if tab == ResponseTab::Preview {
            // GPUI tanpa webview: HTML visualize ditampilkan sebagai
            // teks (render HTML penuh menyusul batch response pane).
            column = column.child(ui::response_viewer(
                &theme,
                SharedString::from(
                    self.visualize_html
                        .clone()
                        .unwrap_or_else(|| "(belum ada bru.visualize(html))".to_string()),
                ),
            ));
        } else {
            match &self.response {
                None => {
                    column = column.child(ui::response_viewer(
                        &theme,
                        SharedString::from("(belum ada response — tekan Kirim)"),
                    ));
                }
                Some(response) => {
                    let mut headers = String::new();
                    for header in &response.headers {
                        let _ = writeln!(headers, "{}: {}", header.name, header.value);
                    }
                    column = column.child(ui::response_viewer(
                        &theme,
                        SharedString::from(headers.trim_end().to_string()),
                    ));
                    let mut body = components::panel(&theme).flex_1().flex().flex_col();
                    for line in self.body_lines() {
                        let mut row = div().flex().flex_row();
                        if line.is_empty() {
                            row = row.child(SharedString::from(" "));
                        }
                        for (text, kind) in line {
                            row = row.child(ui::token_span(&theme, text, kind));
                        }
                        body = body.child(row);
                    }
                    column = column.child(body);
                }
            }
        }
        if self.streaming || !self.stream_log.is_empty() {
            column = column.child(self.stream_panel(&theme));
        }
        column
    }
}

impl EventEmitter<ResponseEvent> for ResponseView {}
