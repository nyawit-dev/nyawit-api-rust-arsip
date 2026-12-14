//! feature-response: panel response lengkap.
//!
//! Header status/waktu/ukuran, mode Pretty/Raw/Preview (HTML
//! sebagai teks)/Hex/Base64-decode, pencarian di body, copy,
//! download/save, bookmark, layout vertikal/horizontal, tab
//! Tests/Preview(visualize)/Examples/Timeline, kartu error, log
//! streaming SSE, dan catatan batas render.

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::{apply_text_key, Icon, TextCursor, TextKeyOutcome, Theme};
use domain::highlight::{highlight_json, TokenKind};
use domain::models::{ApiResponse, ResponseExample};
use domain::response_tools::{
    base64_preview, count_occurrences, hex_dump, html_to_text, search_body, TimelineEntry,
    RENDER_LINE_CAP,
};
use domain::scripting::TestResult;
use gpui::{
    div, prelude::*, px, ClipboardItem, Context, EventEmitter, FocusHandle, KeyDownEvent,
    MouseButton, SharedString, Window,
};

mod ui;

pub enum ResponseEvent {
    StartSse,
    StopSse,
    /// Simpan response sekarang sebagai example bernama ini.
    SaveExample(String),
    /// Download body response (shell menulis file).
    Download,
    /// Bookmark response (shell menyimpan sebagai example).
    Bookmark,
    /// Kirim ulang request tab ini (banner error).
    Retry,
}

#[derive(Clone, Copy, PartialEq)]
enum ResponseTab {
    Body,
    Tests,
    Preview,
    Examples,
    Timeline,
}

#[derive(Clone, Copy, PartialEq)]
enum BodyMode {
    Pretty,
    Raw,
    Preview,
    Hex,
    Base64,
}

impl BodyMode {
    fn label(self) -> &'static str {
        match self {
            BodyMode::Pretty => "Pretty",
            BodyMode::Raw => "Raw",
            BodyMode::Preview => "Preview",
            BodyMode::Hex => "Hex",
            BodyMode::Base64 => "Base64",
        }
    }
}

type BodyLines = Vec<Vec<(String, TokenKind)>>;
type BodyCache = RefCell<Option<(u64, Rc<String>, Rc<BodyLines>)>>;

#[allow(clippy::struct_excessive_bools)] // state UI panel
pub struct ResponseView {
    theme: Theme,
    response: Option<ApiResponse>,
    mode: BodyMode,
    tab: ResponseTab,
    tests: Vec<TestResult>,
    script_logs: Vec<String>,
    visualize_html: Option<String>,
    stream_log: Vec<String>,
    streaming: bool,
    search: String,
    search_active: bool,
    search_cursor: TextCursor,
    horizontal: bool,
    bookmarked: bool,
    error: Option<String>,
    loading: bool,
    examples: Vec<ResponseExample>,
    timeline: Vec<TimelineEntry>,
    /// Cache pretty/highlight body: (hash body+mode, teks, baris).
    body_cache: BodyCache,
    focus: FocusHandle,
}

impl ResponseView {
    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    pub fn new(theme: Theme, cx: &mut Context<Self>) -> Self {
        Self {
            theme,
            response: None,
            mode: BodyMode::Pretty,
            tab: ResponseTab::Body,
            tests: Vec::new(),
            script_logs: Vec::new(),
            visualize_html: None,
            stream_log: Vec::new(),
            streaming: false,
            search: String::new(),
            search_active: false,
            search_cursor: TextCursor::default(),
            horizontal: false,
            bookmarked: false,
            error: None,
            loading: false,
            examples: Vec::new(),
            timeline: Vec::new(),
            body_cache: RefCell::new(None),
            focus: cx.focus_handle(),
        }
    }

    /// Keadaan memuat saat request berjalan (shell).
    pub fn set_loading(&mut self, loading: bool, cx: &mut Context<Self>) {
        self.loading = loading;
        if loading {
            self.error = None;
        }
        cx.notify();
    }

    pub fn set_response(&mut self, response: &ApiResponse, cx: &mut Context<Self>) {
        self.response = Some(response.clone());
        self.error = None;
        self.loading = false;
        self.bookmarked = false;
        cx.notify();
    }

    pub fn set_error(&mut self, error: String, cx: &mut Context<Self>) {
        self.error = Some(error);
        self.loading = false;
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.response = None;
        self.tests.clear();
        self.script_logs.clear();
        self.visualize_html = None;
        self.error = None;
        cx.notify();
    }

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

    pub fn set_examples(&mut self, examples: Vec<ResponseExample>, cx: &mut Context<Self>) {
        self.examples = examples;
        cx.notify();
    }

    pub fn append_timeline(&mut self, entry: TimelineEntry, cx: &mut Context<Self>) {
        self.timeline.push(entry);
        if self.timeline.len() > 200 {
            let excess = self.timeline.len() - 200;
            self.timeline.drain(..excess);
        }
        cx.notify();
    }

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

    fn body_key(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        if let Some(response) = &self.response {
            response.body.hash(&mut hasher);
            response.status.hash(&mut hasher);
        }
        (self.mode as u8).hash(&mut hasher);
        hasher.finish()
    }

    /// Teks body ter-cache per (body, mode): pretty/hex/base64
    /// tidak dihitung ulang tiap render.
    fn body_text(&self) -> Rc<String> {
        let key = self.body_key();
        if let Some((cached_key, text, _)) = &*self.body_cache.borrow() {
            if *cached_key == key {
                return Rc::clone(text);
            }
        }
        let text = match &self.response {
            None => String::new(),
            Some(response) => match self.mode {
                BodyMode::Pretty => response.pretty_body(),
                BodyMode::Raw => response.body.clone(),
                BodyMode::Preview => html_to_text(&response.body),
                BodyMode::Hex => hex_dump(response.body.as_bytes(), 65_536),
                BodyMode::Base64 => base64_preview(&response.body),
            },
        };
        let text = Rc::new(text);
        *self.body_cache.borrow_mut() = Some((key, Rc::clone(&text), Rc::new(Vec::new())));
        text
    }

    /// Baris body + highlight ter-cache bersama teksnya.
    fn body_lines(&self) -> Rc<BodyLines> {
        let key = self.body_key();
        if let Some((cached_key, _, lines)) = &*self.body_cache.borrow() {
            if *cached_key == key && !lines.is_empty() {
                return Rc::clone(lines);
            }
        }
        let Some(response) = &self.response else {
            return Rc::new(Vec::new());
        };
        let text = self.body_text();
        let lines: BodyLines = if self.mode == BodyMode::Pretty && response.is_json() {
            highlight_json(&text)
                .into_iter()
                .flat_map(|token| {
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
        };
        let lines = Rc::new(lines);
        *self.body_cache.borrow_mut() = Some((key, text, Rc::clone(&lines)));
        lines
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.search_active {
            return;
        }
        let mut cursor = self.search_cursor;
        let outcome = apply_text_key(&mut self.search, &mut cursor, event, false, cx);
        self.search_cursor = cursor;
        if matches!(outcome, TextKeyOutcome::Escape | TextKeyOutcome::Submit) {
            self.search_active = false;
        }
        cx.notify();
    }
}

impl ResponseView {
    fn stream_panel(&self, theme: &Theme) -> gpui::Div {
        let mut log_panel = components::panel(theme)
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .min_w_0();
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
                    .w_full()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_family(::ui::theme::font::MONO)
                    .text_color(theme.success)
                    .child(SharedString::from(line.clone())),
            );
        }
        log_panel
    }

    fn body_panel(&self, theme: &Theme) -> gpui::Div {
        let Some(response) = &self.response else {
            return components::empty_state(
                theme,
                Icon::Send,
                "Belum ada response",
                "Tekan Kirim (Ctrl+Enter) untuk menjalankan request.",
            );
        };
        let mut headers = String::new();
        for header in &response.headers {
            let _ = writeln!(headers, "{}: {}", header.name, header.value);
        }
        let headers_panel = ui::response_viewer(
            theme,
            "response-headers-viewer",
            SharedString::from(headers.trim_end().to_string()),
        );
        let lines = self.body_lines();
        let total_lines = lines.len();
        let mut body_lines_column = div().flex().flex_col().min_w_0();
        for line in lines.iter().take(RENDER_LINE_CAP) {
            let mut row = div().flex().flex_row().flex_shrink_0().whitespace_nowrap();
            if line.is_empty() {
                row = row.child(SharedString::from(" "));
            }
            for (text, kind) in line {
                row = row.child(ui::token_span(theme, text.clone(), *kind));
            }
            body_lines_column = body_lines_column.child(row);
        }
        if total_lines > RENDER_LINE_CAP {
            body_lines_column = body_lines_column.child(
                div()
                    .text_sm()
                    .text_color(theme.error)
                    .child(SharedString::from(format!(
                        "render dibatasi {RENDER_LINE_CAP} dari {total_lines} baris — download untuk isi penuh"
                    ))),
            );
        }
        // Hasil pencarian di body.
        if !self.search.trim().is_empty() {
            let matches = search_body(&self.body_text(), &self.search);
            let occurrences = count_occurrences(&self.body_text(), &self.search);
            let mut search_panel = components::panel(theme).flex().flex_col().gap_1().child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(SharedString::from(format!(
                        "{occurrences} kemunculan di {} baris",
                        matches.len()
                    ))),
            );
            for (line_number, line) in matches.into_iter().take(20) {
                search_panel = search_panel.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .font_family(::ui::theme::font::MONO)
                        .text_color(theme.success)
                        .child(SharedString::from(format!("{line_number}: {line}"))),
                );
            }
            body_lines_column = body_lines_column.child(search_panel);
        }
        let body = components::panel(theme)
            .id("response-body-lines")
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .child(body_lines_column);
        if self.horizontal {
            // Sampingan bila muat; menumpuk (wrap) di panel
            // sempit alih-alih saling menekan.
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_3()
                .flex_1()
                .w_full()
                .min_w_0()
                .child(div().flex_1().min_w(px(280.)).child(headers_panel))
                .child(div().flex_1().min_w(px(280.)).child(body))
        } else {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .flex_1()
                .w_full()
                .min_w_0()
                .child(headers_panel)
                .child(body)
        }
    }
}

impl Render for ResponseView {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let mode = self.mode;
        let mut toolbar = div().flex().flex_wrap().gap_2();
        for candidate in [
            BodyMode::Pretty,
            BodyMode::Raw,
            BodyMode::Preview,
            BodyMode::Hex,
            BodyMode::Base64,
        ] {
            toolbar = toolbar.child(
                components::filter_chip(
                    &theme,
                    format!("body-mode-{}", candidate.label()),
                    candidate.label(),
                    mode == candidate,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.mode = candidate;
                        this.tab = ResponseTab::Body;
                        cx.notify();
                    }),
                ),
            );
        }
        toolbar = toolbar
            .child(
                components::button(
                    &theme,
                    "response-copy",
                    ButtonVariant::Text,
                    Some(Icon::Copy),
                    "Copy",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            (*this.body_text()).clone(),
                        ));
                        cx.notify();
                    }),
                ),
            )
            .child(
                components::button(
                    &theme,
                    "response-download",
                    ButtonVariant::Text,
                    Some(Icon::Download),
                    "Download",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_this, _, _, cx| {
                        cx.emit(ResponseEvent::Download);
                        cx.notify();
                    }),
                ),
            )
            .child(
                components::button(
                    &theme,
                    "response-bookmark",
                    ButtonVariant::Text,
                    Some(Icon::Bookmark),
                    if self.bookmarked {
                        "Bookmarked"
                    } else {
                        "Bookmark"
                    },
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.bookmarked = !this.bookmarked;
                        if this.bookmarked {
                            cx.emit(ResponseEvent::Bookmark);
                        }
                        cx.notify();
                    }),
                ),
            )
            .child(
                components::button(
                    &theme,
                    "response-save-example",
                    ButtonVariant::Text,
                    Some(Icon::Save),
                    "Simpan example",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        let name = this.response.as_ref().map_or_else(
                            || "example".to_string(),
                            |response| format!("example {}", response.status),
                        );
                        cx.emit(ResponseEvent::SaveExample(name));
                        cx.notify();
                    }),
                ),
            )
            .child(
                components::button(
                    &theme,
                    "response-layout",
                    ButtonVariant::Text,
                    Some(Icon::Layers),
                    if self.horizontal {
                        "Layout vertikal"
                    } else {
                        "Layout horizontal"
                    },
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.horizontal = !this.horizontal;
                        cx.notify();
                    }),
                ),
            )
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
            );

        let mut header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(ui::section_title(&theme, "Response"));
        if let Some(response) = &self.response {
            header = header.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(components::badge(
                        &theme,
                        format!("status {}", response.status),
                    ))
                    .child(components::badge(
                        &theme,
                        format!("{} ms", response.duration_ms),
                    ))
                    .child(components::badge(
                        &theme,
                        format!("{} byte", response.size_bytes),
                    ))
                    .child(components::badge(
                        &theme,
                        if response.is_success() {
                            "sukses"
                        } else {
                            "bukan 2xx"
                        },
                    )),
            );
        }
        let mut column = div()
            .flex()
            .flex_col()
            .gap_2()
            .flex_1()
            .h_full()
            .min_h_0()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(header);
        if self.loading {
            column = column.child(components::loading_state(&theme, "Mengirim request..."));
        }
        if let Some(error) = &self.error {
            column = column.child(
                components::error_banner(
                    &theme,
                    "response-error-retry",
                    &format!("Request gagal: {error}"),
                    true,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.emit(ResponseEvent::Retry)),
                ),
            );
        }
        let search_display = if self.search_active {
            self.search_cursor.render_marked(&self.search)
        } else {
            self.search.clone()
        };
        column = column.child(toolbar).child(
            components::outlined_text_field(&theme, "response-search", &{
                let mut spec =
                    TextField::new("Cari di body", &search_display, self.search_active);
                spec.leading = Some(Icon::Search);
                spec.compact = true;
                spec
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.search_active = true;
                    this.search_cursor = TextCursor::at_end(&this.search);
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
        );

        let passed = self.tests.iter().filter(|test| test.passed).count();
        let tab = self.tab;
        let mut tab_row = div()
            .id("response-tabs")
            .flex()
            .gap_2()
            .pb_1()
            .overflow_x_scroll();
        for (id, label, candidate) in [
            ("response-tab-body", "Body".to_string(), ResponseTab::Body),
            (
                "response-tab-tests",
                format!("Tests {passed}/{}", self.tests.len()),
                ResponseTab::Tests,
            ),
            (
                "response-tab-preview",
                "Preview".to_string(),
                ResponseTab::Preview,
            ),
            (
                "response-tab-examples",
                format!("Examples {}", self.examples.len()),
                ResponseTab::Examples,
            ),
            (
                "response-tab-timeline",
                format!("Timeline {}", self.timeline.len()),
                ResponseTab::Timeline,
            ),
        ] {
            tab_row = tab_row.child(
                components::filter_chip(&theme, id, label, tab == candidate).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.tab = candidate;
                        cx.notify();
                    }),
                ),
            );
        }
        column = column.child(div().w_full().min_w_0().child(tab_row));
        column = match tab {
            ResponseTab::Tests => {
                let mut panel = components::panel(&theme)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0();
                if self.tests.is_empty() && self.script_logs.is_empty() {
                    panel = panel.child(ui::response_viewer(
                        &theme,
                        "response-tests-empty",
                        SharedString::from(
                            "(belum ada test — isi tab Tests/Assertions lalu Kirim)",
                        ),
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
                column.child(panel)
            }
            ResponseTab::Preview => column.child(ui::response_viewer(
                &theme,
                "response-preview-viewer",
                SharedString::from(match &self.visualize_html {
                    Some(html) => html_to_text(html),
                    None => "(belum ada bru.visualize(html))".to_string(),
                }),
            )),
            ResponseTab::Examples => {
                let mut panel = components::panel(&theme)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0();
                if self.examples.is_empty() {
                    panel = panel.child(ui::response_viewer(
                        &theme,
                        "response-examples-empty",
                        SharedString::from(
                            "(belum ada example — Kirim lalu Simpan example/Bookmark)",
                        ),
                    ));
                }
                for (index, example) in self.examples.iter().enumerate() {
                    let example = example.clone();
                    panel = panel.child(
                        components::button(
                            &theme,
                            format!("example-{index}"),
                            ButtonVariant::Outlined,
                            Some(Icon::Bookmark),
                            format!(
                                "{} · status {} · {}",
                                example.name, example.status, example.saved_at
                            ),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.response = Some(example.to_response());
                                this.tab = ResponseTab::Body;
                                cx.notify();
                            }),
                        ),
                    );
                }
                column.child(panel)
            }
            ResponseTab::Timeline => {
                let mut panel = components::panel(&theme)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0();
                if self.timeline.is_empty() {
                    panel = panel.child(ui::response_viewer(
                        &theme,
                        "response-timeline-empty",
                        SharedString::from("(timeline kosong — Kirim request)"),
                    ));
                }
                for entry in &self.timeline {
                    panel = panel.child(
                        div()
                            .text_sm()
                            .font_family(::ui::theme::font::MONO)
                            .text_color(theme.text_muted)
                            .child(SharedString::from(format!(
                                "+{} ms {} {}",
                                entry.at_ms, entry.label, entry.detail
                            ))),
                    );
                }
                column.child(panel)
            }
            ResponseTab::Body => column.child(
                div()
                    .id("response-body-scroll")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .child(self.body_panel(&theme)),
            ),
        };
        if self.streaming || !self.stream_log.is_empty() {
            column = column.child(self.stream_panel(&theme));
        }
        column
    }
}

impl EventEmitter<ResponseEvent> for ResponseView {}

impl ::ui::ThemedView for ResponseView {
    fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }
}
