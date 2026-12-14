//! feature-response: panel response lengkap.
//!
//! Header status/waktu/ukuran, mode Pretty/Raw/Preview (HTML
//! sebagai teks)/Hex/Base64-decode, pencarian di body, salin,
//! unduh/simpan, penanda, tab Body/Headers/Tests/Visualize/
//! Examples/Timeline (default Body), kartu error, log
//! streaming SSE, dan catatan batas render.

use std::cell::{Cell, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

use ::ui::components::{self, ButtonVariant};
use ::ui::{apply_text_key, Icon, TextCursor, TextKeyOutcome, Theme};
use domain::highlight::{highlight_json, TokenKind};
use domain::models::{ApiResponse, ResponseExample};
use domain::response_tools::{
    base64_preview, count_occurrences, hex_dump, html_to_text, search_body, TimelineEntry,
    RENDER_LINE_CAP,
};
use domain::scripting::TestResult;
use gpui::{
    canvas, div, prelude::*, px, Bounds, ClipboardItem, Context, EventEmitter, FocusHandle,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, SharedString, Window,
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
    Headers,
    Tests,
    Visualize,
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

/// Seret mouse seleksi yang berjalan: body read-only (dengan
/// kata awal bila klik ganda) atau field pencarian.
#[derive(Clone)]
enum ResponseDrag {
    Body(Option<Range<usize>>),
    Search,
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
    /// Seleksi read-only body response (klik/seret/klik ganda,
    /// Ctrl+A/C, Shift+panah) ala Bruno.
    body_cursor: TextCursor,
    drag: Option<ResponseDrag>,
    /// Bounds area teks body + pencarian (dicatat canvas tiap
    /// frame) untuk hit-testing mouse.
    body_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    search_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    bookmarked: bool,
    error: Option<String>,
    loading: bool,
    examples: Vec<ResponseExample>,
    timeline: Vec<TimelineEntry>,
    /// Nama variabel dikenal (tab Vars/env/global dari shell)
    /// untuk highlight `{{variabel}}` di body/headers response;
    /// kosong = semua token dianggap belum terdefinisi.
    known_vars: Vec<String>,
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
            body_cursor: TextCursor::default(),
            drag: None,
            body_bounds: Rc::new(Cell::new(None)),
            search_bounds: Rc::new(Cell::new(None)),
            bookmarked: false,
            error: None,
            loading: false,
            examples: Vec::new(),
            timeline: Vec::new(),
            known_vars: Vec::new(),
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
        self.body_cursor = TextCursor::default();
        self.drag = None;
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
        self.body_cursor = TextCursor::default();
        self.drag = None;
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

    /// Nama variabel dikenal untuk highlight `{{variabel}}`
    /// response (shell meneruskan Vars/env/global editor aktif).
    pub fn set_known_vars(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        self.known_vars = names;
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
        if self.search_active {
            let mut cursor = self.search_cursor;
            let outcome = apply_text_key(&mut self.search, &mut cursor, event, false, cx);
            self.search_cursor = cursor;
            if matches!(outcome, TextKeyOutcome::Escape | TextKeyOutcome::Submit) {
                self.search_active = false;
            }
            cx.notify();
            return;
        }
        // Body read-only: Ctrl+A/C + Shift+panah/Home/End.
        if self.tab == ResponseTab::Body {
            let text = self.body_text();
            let mut cursor = self.body_cursor;
            if ::ui::apply_selection_key(&text, &mut cursor, event, cx) {
                self.body_cursor = cursor;
                cx.notify();
            }
        }
    }

    /// Metrik teks body: (lebar char, tinggi baris) mono
    /// `BODY_MEDIUM`, selaras `token_span` + kolom baris body.
    fn body_metrics(&self) -> (f32, f32) {
        let style = ::ui::theme::typography::BODY_MEDIUM;
        (
            ::ui::mono_char_width(f32::from(style.size) * self.theme.scale),
            f32::from(style.line_height) * self.theme.scale,
        )
    }

    fn body_offset_for(&self, position: Point<Pixels>) -> Option<usize> {
        let bounds = self.body_bounds.get()?;
        let (char_width, line_height) = self.body_metrics();
        Some(::ui::offset_at_point(
            &self.body_text(),
            f32::from(position.x - bounds.origin.x),
            f32::from(position.y - bounds.origin.y),
            char_width,
            line_height,
            true,
        ))
    }

    /// Klik di body: fokus panel + kursor/seleksi dari titik
    /// (klik ganda kata, tiga kali baris, Shift+klik perluas).
    fn on_body_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.search_active = false;
        let text = self.body_text();
        let mut cursor = self.body_cursor;
        let mut word = None;
        match self.body_offset_for(event.position) {
            Some(offset) if event.click_count >= 3 => {
                cursor.select_line_at(&text, offset);
            }
            Some(offset) if event.click_count == 2 => {
                word = Some(cursor.select_word_at(&text, offset));
            }
            Some(offset) => cursor.begin_drag(&text, offset, event.modifiers.shift),
            None => cursor = TextCursor::default(),
        }
        self.body_cursor = cursor;
        self.drag = Some(ResponseDrag::Body(word));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Klik di field pencarian toolbar: kursor dari titik klik.
    fn on_search_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was_active = self.search_active;
        self.search_active = true;
        let style = ::ui::theme::typography::BODY_SMALL;
        let offset = self.search_bounds.get().map(|bounds| {
            ::ui::offset_at_point(
                &self.search,
                f32::from(event.position.x - bounds.origin.x),
                0.,
                ::ui::mono_char_width(f32::from(style.size) * self.theme.scale),
                f32::from(style.line_height) * self.theme.scale,
                false,
            )
        });
        let mut cursor = self.search_cursor;
        match offset {
            Some(offset) if event.click_count >= 2 => {
                cursor.select_word_at(&self.search, offset);
            }
            Some(offset) => {
                cursor.begin_drag(&self.search, offset, event.modifiers.shift && was_active);
            }
            None => cursor = TextCursor::at_end(&self.search),
        }
        self.search_cursor = cursor;
        self.drag = Some(ResponseDrag::Search);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Seret mouse di akar panel: perluas seleksi body/pencarian.
    fn on_mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        match self.drag.clone() {
            Some(ResponseDrag::Body(word)) => {
                let Some(offset) = self.body_offset_for(event.position) else {
                    return;
                };
                let text = self.body_text();
                let mut cursor = self.body_cursor;
                match &word {
                    Some(word) => cursor.extend_word_selection(&text, word, offset),
                    None => cursor.drag_to(&text, offset),
                }
                self.body_cursor = cursor;
                cx.notify();
            }
            Some(ResponseDrag::Search) => {
                let Some(bounds) = self.search_bounds.get() else {
                    return;
                };
                let style = ::ui::theme::typography::BODY_SMALL;
                let offset = ::ui::offset_at_point(
                    &self.search,
                    f32::from(event.position.x - bounds.origin.x),
                    0.,
                    ::ui::mono_char_width(f32::from(style.size) * self.theme.scale),
                    f32::from(style.line_height) * self.theme.scale,
                    false,
                );
                let mut cursor = self.search_cursor;
                cursor.drag_to(&self.search, offset);
                self.search_cursor = cursor;
                cx.notify();
            }
            None => {}
        }
    }

    fn on_mouse_up(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.notify();
        }
    }
}

impl ResponseView {
    fn stream_panel(&self, theme: &Theme) -> gpui::Div {
        let mut log_panel = components::panel(theme)
            .id("response-stream-scroll")
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .min_w_0()
            .flex_none()
            .max_h(px(160.))
            .overflow_y_scroll();
        log_panel = log_panel.child(ui::section_title(
            theme,
            if self.streaming {
                "Stream SSE (berjalan)"
            } else {
                "Stream SSE"
            },
        ));
        if self.stream_log.len() > 50 {
            log_panel = log_panel.child(
                div()
                    .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                    .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                    .text_color(theme.text_muted)
                    .child(SharedString::from(format!(
                        "Menampilkan 50 baris terakhir dari {} baris stream.",
                        self.stream_log.len()
                    ))),
            );
        }
        for line in self.stream_log.iter().rev().take(50).rev() {
            log_panel = log_panel.child(
                div()
                    .w_full()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                    .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                    .font_family(::ui::theme::font::MONO)
                    .text_color(theme.success)
                    .child(SharedString::from(line.clone())),
            );
        }
        div().flex_none().w_full().min_w_0().child(log_panel)
    }

    #[allow(clippy::too_many_lines)] // panel body + seleksi + pencarian
    fn body_panel(&self, theme: &Theme, cx: &mut Context<Self>) -> gpui::Div {
        let Some(response) = &self.response else {
            return components::empty_state(
                theme,
                Icon::Send,
                "Belum ada response",
                "Tekan Kirim (Ctrl+Enter) untuk menjalankan request.",
            );
        };
        let _ = response;
        let lines = self.body_lines();
        let total_lines = lines.len();
        // Seleksi read-only: offset global tiap token dihitung
        // dari akumulasi panjang token + `\n` antar baris, lalu
        // irisan seleksi diteruskan ke token_span sebagai
        // highlight latar (pretty/raw/preview/hex/base64 sama).
        let selection = self.body_cursor.selection().map(|(start, end)| start..end);
        let bounds_cell = self.body_bounds.clone();
        let mut body_lines_column = div()
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .font_family(::ui::theme::font::MONO)
            .text_size(theme.text(::ui::theme::typography::BODY_MEDIUM))
            .line_height(theme.line(::ui::theme::typography::BODY_MEDIUM))
            .cursor_text()
            .child(
                canvas(
                    move |bounds, _, _| bounds_cell.set(Some(bounds)),
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        let mut offset = 0usize;
        for line in lines.iter().take(RENDER_LINE_CAP) {
            let mut row = div().flex().flex_row().flex_shrink_0().whitespace_nowrap();
            if line.is_empty() {
                // Baris kosong tampil satu spasi; highlight bila
                // seleksi mencakup baris/`\n`-nya.
                let empty_selected = selection
                    .as_ref()
                    .is_some_and(|sel| sel.start <= offset && offset < sel.end);
                row = row.child(ui::token_span(
                    theme,
                    " ".to_string(),
                    TokenKind::Plain,
                    &self.known_vars,
                    empty_selected.then_some(0..1),
                ));
            }
            for (text, kind) in line {
                let token_range = offset..offset + text.len();
                let token_selection = selection.as_ref().and_then(|sel| {
                    let start = sel.start.max(token_range.start);
                    let end = sel.end.min(token_range.end);
                    (start < end).then_some(start - token_range.start..end - token_range.start)
                });
                row = row.child(ui::token_span(
                    theme,
                    text.clone(),
                    *kind,
                    &self.known_vars,
                    token_selection,
                ));
                offset = token_range.end;
            }
            offset += 1; // `\n` pemisah baris
            body_lines_column = body_lines_column.child(row);
        }
        if total_lines > RENDER_LINE_CAP {
            body_lines_column = body_lines_column.child(
                div()
                    .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                    .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                    .text_color(theme.error)
                    .child(SharedString::from(format!(
                        "Render dibatasi {RENDER_LINE_CAP} dari {total_lines} baris — unduh untuk isi penuh."
                    ))),
            );
        }
        // Hasil pencarian di body.
        if !self.search.trim().is_empty() {
            let matches = search_body(&self.body_text(), &self.search);
            let occurrences = count_occurrences(&self.body_text(), &self.search);
            let mut search_panel = components::panel(theme).flex().flex_col().gap_1().child(
                div()
                    .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                    .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                    .text_color(theme.text_muted)
                    .child(SharedString::from(format!(
                        "{occurrences} kemunculan di {} baris.",
                        matches.len()
                    ))),
            );
            let total_match_lines = matches.len();
            for (line_number, line) in matches.into_iter().take(20) {
                search_panel = search_panel.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .truncate()
                        .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                        .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                        .font_family(::ui::theme::font::MONO)
                        .text_color(theme.success)
                        .child(::ui::highlighted_text(
                            theme,
                            format!("{line_number}: {line}"),
                            &self.known_vars,
                        )),
                );
            }
            if total_match_lines > 20 {
                search_panel = search_panel.child(
                    div()
                        .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                        .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                        .text_color(theme.text_muted)
                        .child(SharedString::from(format!(
                            "+{} baris lain tidak ditampilkan.",
                            total_match_lines - 20
                        ))),
                );
            }
            body_lines_column = body_lines_column.child(search_panel);
        }
        // Headers punya tab sendiri; body mengisi penuh panel.
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .min_w_0()
            .child(
                components::panel(theme)
                    .id("response-body-lines")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_x_scroll()
                    .cursor_text()
                    .child(body_lines_column)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            this.on_body_mouse_down(event, window, cx);
                        }),
                    ),
            )
    }

    /// Tab Headers: baris nama/nilai (nama kolom tetap, nilai
    /// truncate + tooltip utuh), scroll sendiri.
    fn headers_panel(&self, theme: &Theme) -> gpui::Div {
        let Some(response) = &self.response else {
            return components::empty_state(
                theme,
                Icon::Send,
                "Belum ada response",
                "Tekan Kirim (Ctrl+Enter) untuk menjalankan request.",
            );
        };
        if response.headers.is_empty() {
            return components::empty_state_compact(
                theme,
                Icon::Layers,
                "Tidak ada header",
                "Response ini tidak membawa header.",
            );
        }
        let mut panel = components::panel(theme)
            .id("response-headers-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .min_w_0()
            .overflow_y_scroll();
        for (index, header) in response.headers.iter().enumerate() {
            panel = panel.child(components::with_tooltip(
                div()
                    .id(("response-header", index))
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .min_w_0()
                    .min_h(px(22.))
                    .px_2()
                    .child(
                        div()
                            .flex_none()
                            .w(px(160.))
                            .truncate()
                            .font_family(::ui::theme::font::MONO)
                            .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                            .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                            .text_color(theme.text_muted)
                            .child(SharedString::from(header.name.clone())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(::ui::theme::font::MONO)
                            .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                            .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                            .text_color(theme.on_surface)
                            .child(::ui::highlighted_text(
                                theme,
                                header.value.clone(),
                                &self.known_vars,
                            )),
                    ),
                theme,
                format!("{}: {}", header.name, header.value),
            ));
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .min_w_0()
            .child(panel)
    }
}

impl Render for ResponseView {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let mode = self.mode;
        // Toolbar ala Bruno: status/waktu/ukuran (truncate) +
        // mode body + pencarian + aksi ikon ringkas. Di panel
        // sempit toolbar wrap ke baris berikutnya (semua aksi
        // tetap terjangkau) alih-alih memotong ikon kanan.
        let has_response = self.response.is_some();
        let search_count = if has_response && !self.search.trim().is_empty() {
            Some(count_occurrences(&self.body_text(), &self.search))
        } else {
            None
        };
        let (status_text, status_color) = match &self.response {
            Some(response) => {
                let size = if response.size_bytes >= 1024 {
                    format!(
                        "{}.{} KB",
                        response.size_bytes / 1024,
                        (response.size_bytes % 1024) * 10 / 1024
                    )
                } else {
                    format!("{} B", response.size_bytes)
                };
                (
                    format!(
                        "{} \u{b7} {} ms \u{b7} {}",
                        response.status, response.duration_ms, size
                    ),
                    if response.is_success() {
                        theme.success
                    } else {
                        theme.error
                    },
                )
            }
            None => ("Response".to_string(), theme.on_surface_variant),
        };
        let mut toolbar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .w_full()
            .min_w_0()
            .flex_none()
            .min_h(px(34.))
            .child(
                div()
                    .flex_shrink(1.)
                    .min_w_0()
                    .truncate()
                    .whitespace_nowrap()
                    .text_size(theme.text(::ui::theme::typography::BODY_MEDIUM))
                    .line_height(theme.line(::ui::theme::typography::BODY_MEDIUM))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(status_color)
                    .child(SharedString::from(status_text)),
            )
            .child(div().flex_1().min_w_0());
        for candidate in [
            BodyMode::Pretty,
            BodyMode::Raw,
            BodyMode::Preview,
            BodyMode::Hex,
            BodyMode::Base64,
        ] {
            toolbar = toolbar.child(
                ui::mode_tab(
                    &theme,
                    format!("body-mode-{}", candidate.label()),
                    candidate.label(),
                    mode == candidate,
                    !has_response,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        if this.response.is_none() {
                            return;
                        }
                        this.mode = candidate;
                        this.tab = ResponseTab::Body;
                        this.body_cursor = TextCursor::default();
                        cx.notify();
                    }),
                ),
            );
        }
        toolbar = toolbar
            .child(
                ui::search_input(
                    &theme,
                    "response-search",
                    &self.search.clone(),
                    self.search_active,
                    self.search_active.then_some(self.search_cursor),
                    &self.search_bounds,
                    !has_response,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        if this.response.is_some() {
                            this.on_search_mouse_down(event, window, cx);
                        }
                    }),
                ),
            )
            .children(
                search_count
                    .map(|count| components::badge_neutral(&theme, format!("{count} hasil"))),
            )
            .child(
                ui::toolbar_icon(
                    &theme,
                    "response-copy",
                    Icon::Copy,
                    "Salin body",
                    false,
                    !has_response,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if this.response.is_none() {
                            return;
                        }
                        // Ada seleksi = salin seleksi, selain
                        // itu salin seluruh body.
                        let text = this.body_text();
                        let copied = this
                            .body_cursor
                            .selected_text(&text)
                            .map_or_else(|| (*text).clone(), str::to_string);
                        cx.write_to_clipboard(ClipboardItem::new_string(copied));
                        cx.notify();
                    }),
                ),
            )
            .child(
                ui::toolbar_icon(
                    &theme,
                    "response-download",
                    Icon::Download,
                    "Unduh body",
                    false,
                    !has_response,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if this.response.is_some() {
                            cx.emit(ResponseEvent::Download);
                        }
                        cx.notify();
                    }),
                ),
            )
            .child(
                ui::toolbar_icon(
                    &theme,
                    "response-bookmark",
                    Icon::Bookmark,
                    if self.bookmarked {
                        "Sudah ditandai"
                    } else {
                        "Tandai response"
                    },
                    self.bookmarked,
                    !has_response,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if this.response.is_none() {
                            return;
                        }
                        this.bookmarked = !this.bookmarked;
                        if this.bookmarked {
                            cx.emit(ResponseEvent::Bookmark);
                        }
                        cx.notify();
                    }),
                ),
            )
            .child(
                ui::toolbar_icon(
                    &theme,
                    "response-save-example",
                    Icon::Save,
                    "Simpan sebagai contoh",
                    false,
                    !has_response,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        let Some(response) = &this.response else {
                            return;
                        };
                        let name = format!("contoh {}", response.status);
                        cx.emit(ResponseEvent::SaveExample(name));
                        cx.notify();
                    }),
                ),
            )
            .child(
                ui::toolbar_icon(
                    &theme,
                    "sse-toggle",
                    if self.streaming {
                        Icon::Stop
                    } else {
                        Icon::Play
                    },
                    if self.streaming {
                        "SSE: Berhenti"
                    } else {
                        "SSE: Mulai stream"
                    },
                    self.streaming,
                    false,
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
            );
        if self.streaming || !self.stream_log.is_empty() {
            toolbar = toolbar.child(
                ui::toolbar_icon(
                    &theme,
                    "sse-clear",
                    Icon::Trash,
                    "Bersihkan log SSE",
                    false,
                    false,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.stream_log.clear();
                        cx.notify();
                    }),
                ),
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
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                this.on_mouse_move(event, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.on_mouse_up(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.on_mouse_up(cx)),
            )
            .child(toolbar);

        let passed = self.tests.iter().filter(|test| test.passed).count();
        let tab = self.tab;
        let mut tab_row = div()
            .id("response-tabs")
            .flex()
            .gap_1()
            .pb_1()
            .overflow_x_scroll();
        for (id, label, candidate) in [
            ("response-tab-body", "Body".to_string(), ResponseTab::Body),
            (
                "response-tab-headers",
                format!(
                    "Headers {}",
                    self.response.as_ref().map_or(0, |r| r.headers.len())
                ),
                ResponseTab::Headers,
            ),
            (
                "response-tab-tests",
                format!("Tests {passed}/{}", self.tests.len()),
                ResponseTab::Tests,
            ),
            (
                "response-tab-visualize",
                "Visualize".to_string(),
                ResponseTab::Visualize,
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
                components::filter_chip(&theme, id, label, tab == candidate).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.tab = candidate;
                        cx.notify();
                    },
                )),
            );
        }
        column = column.child(div().w_full().min_w_0().child(tab_row));
        let content = match tab {
            ResponseTab::Tests => {
                let mut panel = components::panel(&theme)
                    .id("response-tests-scroll")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0()
                    .overflow_y_scroll();
                if self.tests.is_empty() && self.script_logs.is_empty() {
                    panel = panel.child(components::empty_state_compact(
                        &theme,
                        Icon::Check,
                        "Belum ada hasil test",
                        "Isi tab Tests/Assertions lalu tekan Kirim.",
                    ));
                }
                for test in &self.tests {
                    let line = if test.detail.is_empty() {
                        format!(
                            "[{}] {}",
                            if test.passed { "Lulus" } else { "Gagal" },
                            test.name
                        )
                    } else {
                        format!(
                            "[{}] {} ({})",
                            if test.passed { "Lulus" } else { "Gagal" },
                            test.name,
                            test.detail
                        )
                    };
                    panel = panel.child(
                        div()
                            .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                            .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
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
                            .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                            .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                            .font_family(::ui::theme::font::MONO)
                            .text_color(theme.text_muted)
                            .child(SharedString::from(format!("[script] {line}"))),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0()
                    .child(panel)
            }
            ResponseTab::Headers => self.headers_panel(&theme),
            ResponseTab::Visualize => match &self.visualize_html {
                Some(html) => ui::response_viewer(
                    &theme,
                    "response-visualize-viewer",
                    SharedString::from(html_to_text(html)),
                    &self.known_vars,
                ),
                None => components::empty_state_compact(
                    &theme,
                    Icon::Eye,
                    "Belum ada visualisasi",
                    "Panggil bru.visualize(html) dari script untuk mengisi tab ini.",
                ),
            },
            ResponseTab::Examples => {
                let mut panel = components::panel(&theme)
                    .id("response-examples-scroll")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0()
                    .overflow_y_scroll();
                if self.examples.is_empty() {
                    panel = panel.child(components::empty_state_compact(
                        &theme,
                        Icon::Bookmark,
                        "Belum ada contoh tersimpan",
                        "Kirim request lalu simpan sebagai contoh atau tandai response.",
                    ));
                }
                for (index, example) in self.examples.iter().enumerate() {
                    let example = example.clone();
                    panel = panel.child(
                        components::button_sized(
                            &theme,
                            format!("example-{index}"),
                            ButtonVariant::Outlined,
                            Some(Icon::Bookmark),
                            format!(
                                "{} · status {} · {}",
                                example.name, example.status, example.saved_at
                            ),
                            ::ui::ControlSize::Sm,
                            false,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.response = Some(example.to_response());
                            this.tab = ResponseTab::Body;
                            this.body_cursor = TextCursor::default();
                            cx.notify();
                        })),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0()
                    .child(panel)
            }
            ResponseTab::Timeline => {
                let mut panel = components::panel(&theme)
                    .id("response-timeline-scroll")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0()
                    .overflow_y_scroll();
                if self.timeline.is_empty() {
                    panel = panel.child(components::empty_state_compact(
                        &theme,
                        Icon::Clock,
                        "Timeline kosong",
                        "Kirim request untuk melihat urutan kejadiannya.",
                    ));
                }
                for entry in &self.timeline {
                    panel = panel.child(
                        div()
                            .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                            .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                            .font_family(::ui::theme::font::MONO)
                            .text_color(theme.text_muted)
                            .child(SharedString::from(format!(
                                "+{} ms {} {}",
                                entry.at_ms, entry.label, entry.detail
                            ))),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0()
                    .child(panel)
            }
            ResponseTab::Body => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .min_w_0()
                .child(
                    div()
                        .id("response-body-scroll")
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .w_full()
                        .flex()
                        .flex_col()
                        .overflow_y_scroll()
                        .child(self.body_panel(&theme, cx)),
                ),
        };
        // Loading/error sebagai overlay di atas konten: muncul/
        // hilang tidak menggeser body (tanpa layout shift).
        let mut content_wrap = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .min_w_0()
            .child(content);
        if self.loading {
            content_wrap = content_wrap.child(
                div().absolute().top_2().right_2().child(
                    components::panel(&theme)
                        .child(components::loading_state(&theme, "Mengirim request…")),
                ),
            );
        }
        if let Some(error) = &self.error {
            content_wrap = content_wrap.child(
                div().absolute().bottom_2().left_2().right_2().child(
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
                ),
            );
        }
        column = column.child(content_wrap);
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
