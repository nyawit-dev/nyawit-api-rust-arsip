//! UI streaming: WebSocket, Server-Sent Events, dan gRPC.
//!
//! Keputusan desain jenis request: selector menampilkan lima mode
//! (HTTP, GraphQL, WebSocket, gRPC, SSE). Empat yang pertama adalah
//! `domain::RequestKind` yang tersimpan di koleksi; SSE adalah
//! *mode* di atas HTTP (`RequestSettings::sse`), bukan kind baru,
//! karena SSE pada dasarnya GET biasa dengan
//! `Accept: text/event-stream` — format koleksi/import lama tidak
//! perlu varian kind baru dan headers/auth/body editor yang sama
//! berlaku apa adanya.
//!
//! Tiap mode streaming adalah class Screen ala Voyager
//! (`WsScreen`/`SseScreen`/`GrpcScreen`: identitas + model +
//! intent); modelnya hidup di `Shell::streaming`, render dan
//! eksekusi intent di modul ini. Mesinnya dari core:
//! `connect_ws_with_settings` (sesi + channel log),
//! `stream_sse_cancellable` (callback per event + flag stop), dan
//! `grpc_call_streaming`/`grpc_reflection_schema` (callback per
//! pesan respons). Semua async berjalan di thread latar dengan
//! runtime tokio sendiri (pola yang sama seperti pengiriman HTTP),
//! hasilnya mengalir ke thread GPUI lewat channel tokio; nomor
//! generasi menjaga event sesi lama tidak menimpa sesi baru.
//!
//! Headers/auth diambil dari request editor saat aksi dimulai
//! (termasuk header/auth warisan collection dan substitusi
//! variabel environment/global), sama seperti kirim HTTP.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use domain::models::{ApiRequest, GrpcConfig, Header, Method, RequestBody, RequestKind};
use domain::sse::SseEvent;
use domain::websocket::{WsConfig, WsDirection, WsLog, WsLogEntry, WsMessageKind, WsState};
use gpui::{div, prelude::*, px, AnyElement, Context, Entity, ScrollHandle};
use nyawit_core::grpc::{grpc_call_streaming, grpc_reflection_schema, GrpcMethodInfo, GrpcSchema};
use nyawit_core::WsSessionHandle;
use ui::{
    Badge, Button, ButtonVariant, Chip, EmptyState, IconButton, Switch, TextFieldModel, Tone,
};

use crate::navigation::{Screen, ScreenIdentity};
use crate::shell::{click, multiline_field, text_field, BodyKind, FocusField, Shell};

/// Batas baris log SSE/gRPC di memori (log WS dibatasi `WsLog`).
const LOG_CAP: usize = 500;

/// Mode yang ditampilkan selector jenis request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StreamingMode {
    Http,
    GraphQl,
    WebSocket,
    Grpc,
    Sse,
}

impl StreamingMode {
    pub(crate) fn all() -> [Self; 5] {
        [
            Self::Http,
            Self::GraphQl,
            Self::WebSocket,
            Self::Grpc,
            Self::Sse,
        ]
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Http => "HTTP",
            Self::GraphQl => "GraphQL",
            Self::WebSocket => "WebSocket",
            Self::Grpc => "gRPC",
            Self::Sse => "SSE",
        }
    }

    pub(crate) fn of(request: &ApiRequest) -> Self {
        match request.kind {
            RequestKind::GraphQl => Self::GraphQl,
            RequestKind::WebSocket => Self::WebSocket,
            RequestKind::Grpc => Self::Grpc,
            RequestKind::Http if request.settings.sse => Self::Sse,
            RequestKind::Http => Self::Http,
        }
    }

    pub(crate) fn is_streaming(self) -> bool {
        matches!(self, Self::WebSocket | Self::Grpc | Self::Sse)
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Http => "Request HTTP biasa: Kirim menampilkan response di panel bawah.",
            Self::GraphQl => "GraphQL di atas HTTP: query + variables di tab Body.",
            Self::WebSocket => {
                "Koneksi ws:// / wss:// persisten; headers & auth dari tab Headers/Auth \
                 ikut saat handshake."
            }
            Self::Grpc => {
                "Panggilan gRPC dinamis: skema dari file .proto atau server reflection, \
                 pesan JSON, metadata dari tab Headers."
            }
            Self::Sse => {
                "Stream text/event-stream (GET); headers & auth dari tab Headers/Auth \
                 ikut terkirim."
            }
        }
    }

    fn url_placeholder(self) -> &'static str {
        match self {
            Self::WebSocket => "ws://localhost:9000/echo",
            Self::Grpc => "localhost:50051 atau https://host:443",
            Self::Sse => "https://api.contoh.com/events",
            Self::GraphQl => "https://api.contoh.com/graphql",
            Self::Http => "https://api.contoh.com/endpoint",
        }
    }
}

/// Satu baris log generik (SSE/gRPC): waktu, penanda arah/jenis,
/// teks, dan nada warna penanda.
#[derive(Clone)]
pub(crate) struct LogLine {
    pub(crate) at: String,
    pub(crate) marker: String,
    pub(crate) text: String,
    pub(crate) tone: Tone,
}

impl LogLine {
    fn new(marker: impl Into<String>, text: impl Into<String>, tone: Tone) -> Self {
        Self {
            at: now_time(),
            marker: marker.into(),
            text: text.into(),
            tone,
        }
    }

    fn render(&self) -> String {
        format!("{} {} {}", self.at, self.marker, self.text)
    }
}

fn push_log(log: &mut Vec<LogLine>, line: LogLine) {
    log.push(line);
    if log.len() > LOG_CAP {
        let excess = log.len() - LOG_CAP;
        log.drain(..excess);
    }
}

/// Jam dinding lokal `HH:MM:SS` untuk stempel log.
fn now_time() -> String {
    let stamp = nyawit_core::now_timestamp();
    stamp.get(11..).unwrap_or(&stamp).to_string()
}

// ---------------------------------------------------------------------
// Screen Voyager: WebSocket
// ---------------------------------------------------------------------

pub(crate) struct WsScreen;

#[derive(Clone, Copy)]
pub(crate) enum WsIntent {
    Connect,
    Disconnect,
    SendMessage,
    Ping,
    ClearLog,
    CopyLog,
}

pub(crate) struct WsModel {
    pub(crate) state: WsState,
    pub(crate) log: WsLog,
    pub(crate) draft: TextFieldModel,
    pub(crate) handle: Option<WsSessionHandle>,
    pub(crate) url: String,
    pub(crate) generation: u64,
    pub(crate) scroll: ScrollHandle,
}

impl Default for WsModel {
    fn default() -> Self {
        Self {
            state: WsState::Disconnected,
            log: WsLog::default(),
            draft: TextFieldModel::new(),
            handle: None,
            url: String::new(),
            generation: 0,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Screen for WsScreen {
    type Model = WsModel;
    type Intent = WsIntent;
    fn identity() -> ScreenIdentity {
        ScreenIdentity {
            route: "websocket",
            title: "WebSocket",
            glyph: "⇄",
        }
    }
}

// ---------------------------------------------------------------------
// Screen Voyager: SSE
// ---------------------------------------------------------------------

pub(crate) struct SseScreen;

#[derive(Clone, Copy)]
pub(crate) enum SseIntent {
    Start,
    Stop,
    ClearLog,
    CopyLog,
}

pub(crate) struct SseModel {
    pub(crate) running: bool,
    pub(crate) stop: Option<Arc<AtomicBool>>,
    pub(crate) log: Vec<LogLine>,
    pub(crate) events: usize,
    pub(crate) url: String,
    pub(crate) generation: u64,
    pub(crate) scroll: ScrollHandle,
}

impl Default for SseModel {
    fn default() -> Self {
        Self {
            running: false,
            stop: None,
            log: Vec::new(),
            events: 0,
            url: String::new(),
            generation: 0,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Screen for SseScreen {
    type Model = SseModel;
    type Intent = SseIntent;
    fn identity() -> ScreenIdentity {
        ScreenIdentity {
            route: "sse",
            title: "Server-Sent Events",
            glyph: "≋",
        }
    }
}

// ---------------------------------------------------------------------
// Screen Voyager: gRPC
// ---------------------------------------------------------------------

pub(crate) struct GrpcScreen;

#[derive(Clone, Copy)]
pub(crate) enum GrpcIntent {
    LoadSchema,
    ToggleReflection,
    Invoke,
    FillExample,
    ClearLog,
    CopyLog,
}

#[allow(clippy::struct_excessive_bools)] // keadaan UI memang banyak toggle
pub(crate) struct GrpcModel {
    pub(crate) schema: Option<GrpcSchema>,
    pub(crate) methods: Vec<GrpcMethodInfo>,
    pub(crate) selected: String,
    pub(crate) proto_path: TextFieldModel,
    pub(crate) use_reflection: bool,
    pub(crate) loading: bool,
    pub(crate) invoking: bool,
    pub(crate) pending_invoke: bool,
    pub(crate) log: Vec<LogLine>,
    pub(crate) generation: u64,
    pub(crate) scroll: ScrollHandle,
    pub(crate) method_scroll: ScrollHandle,
}

impl Default for GrpcModel {
    fn default() -> Self {
        Self {
            schema: None,
            methods: Vec::new(),
            selected: String::new(),
            proto_path: TextFieldModel::new(),
            use_reflection: false,
            loading: false,
            invoking: false,
            pending_invoke: false,
            log: Vec::new(),
            generation: 0,
            scroll: ScrollHandle::new(),
            method_scroll: ScrollHandle::new(),
        }
    }
}

impl GrpcModel {
    pub(crate) fn selected_method(&self) -> Option<&GrpcMethodInfo> {
        self.methods.iter().find(|m| m.spec() == self.selected)
    }
}

impl Screen for GrpcScreen {
    type Model = GrpcModel;
    type Intent = GrpcIntent;
    fn identity() -> ScreenIdentity {
        ScreenIdentity {
            route: "grpc",
            title: "gRPC",
            glyph: "⬡",
        }
    }
}

/// Seluruh state streaming yang dipegang shell. Satu sesi per
/// protokol (bukan per tab): sesi tetap hidup saat pindah tab,
/// headers/auth diambil dari request aktif saat aksi dimulai.
#[derive(Default)]
pub(crate) struct StreamingState {
    pub(crate) ws: WsModel,
    pub(crate) sse: SseModel,
    pub(crate) grpc: GrpcModel,
}

impl StreamingState {
    /// Penanda aktivitas untuk chip tab Streaming (● bila ada sesi
    /// hidup), kosong bila tidak ada.
    pub(crate) fn activity_marker(&self) -> &'static str {
        if self.ws.state.can_send() || self.sse.running || self.grpc.invoking {
            " ●"
        } else {
            ""
        }
    }
}

// ---------------------------------------------------------------------
// Aksi shell: mode, persiapan request, sesi streaming
// ---------------------------------------------------------------------

/// Event dari thread sesi WebSocket ke thread GPUI.
enum WsEvent {
    Connected(WsSessionHandle),
    Entry(WsLogEntry),
    Ended,
    Failed(String),
}

/// Event dari thread stream SSE ke thread GPUI.
enum SseStreamEvent {
    Event(SseEvent),
    Ended(Result<usize, String>),
}

/// Event dari thread panggilan gRPC ke thread GPUI.
enum GrpcCallEvent {
    Message(serde_json::Value),
    Done(Result<(Vec<Header>, Vec<Header>), String>),
}

/// Jalankan future di thread latar dengan runtime tokio sendiri
/// (thread GPUI bukan runtime tokio; pola sama seperti kirim HTTP).
fn spawn_runtime<F, Fut>(make_future: F)
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    std::thread::spawn(move || {
        match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime.block_on(make_future()),
            Err(error) => tracing_fallback(&format!("runtime tokio gagal dibuat: {error}")),
        }
    });
}

fn tracing_fallback(message: &str) {
    eprintln!("[nyawit-api] {message}");
}

/// Konversi skema URL saat berganti mode agar URL yang sama tetap
/// masuk akal (http<->ws, https<->wss); skema lain dibiarkan.
fn convert_scheme(url: &str, to_websocket: bool) -> String {
    let pairs: [(&str, &str); 2] = if to_websocket {
        [("https://", "wss://"), ("http://", "ws://")]
    } else {
        [("wss://", "https://"), ("ws://", "http://")]
    };
    for (from, to) in pairs {
        if let Some(rest) = url.strip_prefix(from) {
            return format!("{to}{rest}");
        }
    }
    url.to_string()
}

/// Parse editor pesan gRPC: objek JSON untuk satu pesan, array
/// objek untuk client/bidi-streaming, kosong berarti `{}`.
fn parse_grpc_inputs(text: &str, client_streaming: bool) -> Result<Vec<serde_json::Value>, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(vec![serde_json::json!({})]);
    }
    let value: serde_json::Value = serde_json::from_str(trimmed)
        .map_err(|error| format!("JSON pesan tidak valid: {error}"))?;
    match value {
        serde_json::Value::Array(items) => {
            if !client_streaming {
                return Err("array pesan hanya untuk method client/bidi-streaming; \
                     method ini menerima satu objek JSON"
                    .to_string());
            }
            if items.iter().any(|item| !item.is_object()) {
                return Err("setiap pesan dalam array harus objek JSON".to_string());
            }
            if items.is_empty() {
                return Err("array pesan kosong".to_string());
            }
            Ok(items)
        }
        serde_json::Value::Object(_) => Ok(vec![value]),
        _ => Err("pesan gRPC harus objek JSON (atau array objek untuk streaming)".to_string()),
    }
}

impl Shell {
    pub(crate) fn streaming_mode(&self) -> Option<StreamingMode> {
        self.active_request().map(StreamingMode::of)
    }

    /// Ganti mode jenis request dokumen aktif. Menulis `kind` +
    /// flag SSE ke dokumen, menyesuaikan skema URL dan jenis body,
    /// lalu membuka tab Streaming untuk mode streaming.
    pub(crate) fn set_streaming_mode(&mut self, mode: StreamingMode, cx: &mut Context<Self>) {
        self.apply_editor_to_document();
        let Some(index) = self.store.documents.active_index() else {
            return;
        };
        let Some(doc) = self.store.documents.get(index).cloned() else {
            return;
        };
        let mut request = doc.request;
        let previous = StreamingMode::of(&request);
        if previous == mode {
            if mode.is_streaming() {
                self.editor_tab = crate::shell::EditorTab::Streaming;
            }
            cx.notify();
            return;
        }
        request.kind = match mode {
            StreamingMode::Http | StreamingMode::Sse => RequestKind::Http,
            StreamingMode::GraphQl => RequestKind::GraphQl,
            StreamingMode::WebSocket => RequestKind::WebSocket,
            StreamingMode::Grpc => RequestKind::Grpc,
        };
        request.settings.sse = mode == StreamingMode::Sse;
        if mode == StreamingMode::Sse {
            // Mesin SSE selalu GET; samakan method editor agar
            // tidak menyesatkan.
            request.method = Method::Get;
        }
        if mode == StreamingMode::WebSocket {
            request.url = convert_scheme(&request.url, true);
        } else if previous == StreamingMode::WebSocket {
            request.url = convert_scheme(&request.url, false);
        }
        if mode == StreamingMode::Grpc && request.grpc.is_none() {
            request.grpc = Some(GrpcConfig::default());
        }
        let _ = self.store.documents.update_request(index, request);
        self.sync_editor_from_document();
        // Jenis body mengikuti mode: GraphQL -> body GraphQL,
        // gRPC -> body JSON (pesan), tanpa membuang teks editor.
        match mode {
            StreamingMode::GraphQl if self.body_kind != BodyKind::GraphQl => {
                self.body_kind = BodyKind::GraphQl;
                self.apply_editor_to_document();
            }
            StreamingMode::Grpc if self.body_kind != BodyKind::Json => {
                self.body_kind = BodyKind::Json;
                self.apply_editor_to_document();
            }
            _ => {}
        }
        if mode.is_streaming() {
            self.editor_tab = crate::shell::EditorTab::Streaming;
        } else if self.editor_tab == crate::shell::EditorTab::Streaming {
            self.editor_tab = crate::shell::EditorTab::Params;
        }
        self.status = format!("Jenis request: {}", mode.label());
        cx.notify();
    }

    /// Request siap streaming: editor diterapkan, header/auth
    /// warisan collection digabung, variabel environment, global,
    /// dan prompt disubstitusi (jalur yang sama seperti kirim
    /// HTTP, tanpa script).
    fn prepare_streaming_request(&mut self) -> Option<ApiRequest> {
        self.apply_editor_to_document();
        let mut request = self.active_request().cloned()?;
        let collection = self
            .store
            .documents
            .active()
            .and_then(|doc| doc.origin.as_ref())
            .and_then(|origin| self.store.collections.collection(&origin.collection))
            .cloned();
        if let Some(collection) = &collection {
            // Header warisan di depan; header request menang per nama.
            let mut headers = collection.inherited_headers(&request);
            for header in &request.headers {
                if let Some(existing) = headers
                    .iter_mut()
                    .find(|h| h.name.eq_ignore_ascii_case(&header.name))
                {
                    existing.value.clone_from(&header.value);
                } else {
                    headers.push(header.clone());
                }
            }
            request.headers = headers;
            if matches!(request.auth, domain::models::Auth::Inherit) {
                request.auth = collection.inherited_auth(&request);
            }
        }
        let env = self
            .store
            .collections
            .active_environment()
            .cloned()
            .unwrap_or_else(|| domain::models::Environment::new(""));
        let globals = self.settings.global_variables.clone();
        let prompts = self.settings.prompt_variables.clone();
        Some(request.with_resolver(&mut |name| {
            env.variables
                .get(name)
                .cloned()
                .or_else(|| {
                    globals
                        .iter()
                        .find(|var| var.name == name)
                        .map(|var| var.value.clone())
                })
                .or_else(|| {
                    prompts
                        .iter()
                        .find(|var| var.name == name)
                        .map(|var| var.value.clone())
                })
        }))
    }

    fn streaming_timeout(&self, request: &ApiRequest) -> Duration {
        Duration::from_secs(
            request
                .settings
                .timeout_secs
                .unwrap_or(self.settings.timeout_secs)
                .max(1),
        )
    }

    /// Samakan model gRPC (path proto, reflection, method terpilih)
    /// dari dokumen aktif; dipanggil `sync_editor_from_document`.
    pub(crate) fn sync_streaming_from_document(&mut self) {
        let config = self
            .active_request()
            .and_then(|request| request.grpc.clone())
            .unwrap_or_default();
        self.streaming.grpc.proto_path.set_value(config.proto_path);
        self.streaming.grpc.use_reflection = config.use_reflection;
        // Method tersimpan menang; kosong berarti pertahankan pilihan
        // dari skema yang sudah dimuat (mis. baru berganti mode).
        if !config.method.is_empty()
            || !self
                .streaming
                .grpc
                .methods
                .iter()
                .any(|method| method.spec() == self.streaming.grpc.selected)
        {
            self.streaming.grpc.selected = config.method;
        }
    }

    /// Tulis konfigurasi gRPC model kembali ke request yang sedang
    /// diterapkan; dipanggil `apply_editor_to_document`.
    pub(crate) fn apply_streaming_to_document(&self, request: &mut ApiRequest) {
        if request.kind == RequestKind::Grpc {
            request.grpc = Some(GrpcConfig {
                proto_path: self.streaming.grpc.proto_path.value().trim().to_string(),
                method: self.streaming.grpc.selected.clone(),
                use_reflection: self.streaming.grpc.use_reflection,
            });
        }
    }

    // ---------------- WebSocket ----------------

    pub(crate) fn ws_intent(&mut self, intent: WsIntent, cx: &mut Context<Self>) {
        match intent {
            WsIntent::Connect => self.ws_connect(cx),
            WsIntent::Disconnect => self.ws_disconnect(cx),
            WsIntent::SendMessage => self.ws_send_message(cx),
            WsIntent::Ping => {
                if let Some(handle) = &self.streaming.ws.handle {
                    if let Err(error) = handle.ping() {
                        self.status = error;
                    }
                }
                cx.notify();
            }
            WsIntent::ClearLog => {
                self.streaming.ws.log.clear();
                cx.notify();
            }
            WsIntent::CopyLog => {
                let text = self.streaming.ws.log.render();
                self.copy_text(text, "Log WebSocket", cx);
            }
        }
    }

    fn ws_connect(&mut self, cx: &mut Context<Self>) {
        if !self.streaming.ws.state.can_connect() {
            return;
        }
        let Some(request) = self.prepare_streaming_request() else {
            self.status = "Buka request dulu".to_string();
            cx.notify();
            return;
        };
        let config = WsConfig::from_request(&request);
        if let Err(error) = config.validate() {
            self.streaming.ws.state = WsState::Error {
                message: error.clone(),
            };
            self.status = error;
            cx.notify();
            return;
        }
        let settings = self.settings.clone();
        self.streaming.ws.generation += 1;
        let generation = self.streaming.ws.generation;
        self.streaming.ws.state = WsState::Connecting;
        self.streaming.ws.url.clone_from(&config.url);
        self.status = format!("Menghubungkan WebSocket {}…", config.url);
        cx.notify();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<WsEvent>();
        spawn_runtime(move || async move {
            match nyawit_core::connect_ws_with_settings(&config, &settings).await {
                Ok((handle, mut log_rx)) => {
                    if tx.send(WsEvent::Connected(handle)).is_err() {
                        return;
                    }
                    while let Some(entry) = log_rx.recv().await {
                        if tx.send(WsEvent::Entry(entry)).is_err() {
                            return;
                        }
                    }
                    let _ = tx.send(WsEvent::Ended);
                }
                Err(error) => {
                    let _ = tx.send(WsEvent::Failed(error));
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while let Some(event) = rx.recv().await {
                let keep = this
                    .update(cx, |shell, cx| shell.on_ws_event(generation, event, cx))
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }

    /// Terapkan event sesi WS; `false` berarti berhenti mendengar
    /// (sesi selesai atau sudah digantikan sesi yang lebih baru).
    fn on_ws_event(&mut self, generation: u64, event: WsEvent, cx: &mut Context<Self>) -> bool {
        if generation != self.streaming.ws.generation {
            if let WsEvent::Connected(handle) = event {
                handle.close();
            }
            return false;
        }
        match event {
            WsEvent::Connected(handle) => {
                self.streaming.ws.handle = Some(handle);
                self.streaming.ws.state = WsState::Connected;
                self.status = format!("WebSocket terhubung: {}", self.streaming.ws.url);
            }
            WsEvent::Entry(mut entry) => {
                entry.at = now_time();
                let ended = entry.kind == WsMessageKind::Close;
                self.streaming.ws.log.push(entry);
                self.streaming.ws.scroll.scroll_to_bottom();
                if ended {
                    self.streaming.ws.state = WsState::Closed;
                    self.streaming.ws.handle = None;
                    self.status = "WebSocket ditutup server".to_string();
                }
            }
            WsEvent::Ended => {
                if self.streaming.ws.state.can_send()
                    || self.streaming.ws.state == WsState::Connecting
                {
                    self.streaming.ws.state = WsState::Closed;
                }
                self.streaming.ws.handle = None;
                cx.notify();
                return false;
            }
            WsEvent::Failed(error) => {
                self.streaming.ws.state = WsState::Error {
                    message: error.clone(),
                };
                self.streaming.ws.handle = None;
                self.status = format!("WebSocket gagal: {error}");
                cx.notify();
                return false;
            }
        }
        cx.notify();
        true
    }

    fn ws_disconnect(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.streaming.ws.handle.take() {
            handle.close();
        }
        // Generasi baru: event sisa sesi lama diabaikan, dan sesi
        // yang masih connecting ditutup begitu handle-nya tiba.
        self.streaming.ws.generation += 1;
        self.streaming.ws.state = WsState::Disconnected;
        self.status = "WebSocket diputus".to_string();
        cx.notify();
    }

    fn ws_send_message(&mut self, cx: &mut Context<Self>) {
        let text = self.streaming.ws.draft.value().to_string();
        if text.is_empty() {
            self.status = "Pesan WebSocket kosong".to_string();
            cx.notify();
            return;
        }
        match &self.streaming.ws.handle {
            Some(handle) if self.streaming.ws.state.can_send() => match handle.send_text(text) {
                Ok(()) => {
                    self.streaming.ws.draft.set_value(String::new());
                    self.focus = FocusField::WsDraft;
                }
                Err(error) => self.status = error,
            },
            _ => self.status = "WebSocket belum terhubung".to_string(),
        }
        cx.notify();
    }

    // ---------------- SSE ----------------

    pub(crate) fn sse_intent(&mut self, intent: SseIntent, cx: &mut Context<Self>) {
        match intent {
            SseIntent::Start => self.sse_start(cx),
            SseIntent::Stop => self.sse_stop(cx),
            SseIntent::ClearLog => {
                self.streaming.sse.log.clear();
                self.streaming.sse.events = 0;
                cx.notify();
            }
            SseIntent::CopyLog => {
                let text = self
                    .streaming
                    .sse
                    .log
                    .iter()
                    .map(LogLine::render)
                    .collect::<Vec<_>>()
                    .join("\n");
                self.copy_text(text, "Log SSE", cx);
            }
        }
    }

    fn sse_start(&mut self, cx: &mut Context<Self>) {
        if self.streaming.sse.running {
            return;
        }
        let Some(request) = self.prepare_streaming_request() else {
            self.status = "Buka request dulu".to_string();
            cx.notify();
            return;
        };
        if request.url.trim().is_empty() {
            self.status = "URL SSE kosong".to_string();
            cx.notify();
            return;
        }
        let settings = self.settings.clone();
        let stop = Arc::new(AtomicBool::new(false));
        self.streaming.sse.generation += 1;
        let generation = self.streaming.sse.generation;
        self.streaming.sse.running = true;
        self.streaming.sse.stop = Some(stop.clone());
        self.streaming.sse.url.clone_from(&request.url);
        push_log(
            &mut self.streaming.sse.log,
            LogLine::new("--", format!("membuka stream {}", request.url), Tone::Info),
        );
        self.status = format!("SSE streaming: {}", request.url);
        cx.notify();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SseStreamEvent>();
        spawn_runtime(move || async move {
            let event_tx = tx.clone();
            let result = nyawit_core::stream_sse_cancellable(
                &request,
                &settings,
                None,
                Some(stop),
                move |event| {
                    let _ = event_tx.send(SseStreamEvent::Event(event.clone()));
                },
            )
            .await;
            let _ = tx.send(SseStreamEvent::Ended(result));
        });
        cx.spawn(async move |this, cx| {
            while let Some(event) = rx.recv().await {
                let keep = this
                    .update(cx, |shell, cx| shell.on_sse_event(generation, event, cx))
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }

    fn on_sse_event(
        &mut self,
        generation: u64,
        event: SseStreamEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        if generation != self.streaming.sse.generation {
            return false;
        }
        match event {
            SseStreamEvent::Event(event) => {
                self.streaming.sse.events += 1;
                let mut text = event.data.clone();
                if let Some(id) = &event.id {
                    text = format!("{text}  (id={id})");
                }
                if let Some(retry) = event.retry_ms {
                    text = format!("{text}  (retry={retry}ms)");
                }
                push_log(
                    &mut self.streaming.sse.log,
                    LogLine::new(format!("[{}]", event.name()), text, Tone::Accent),
                );
                self.streaming.sse.scroll.scroll_to_bottom();
            }
            SseStreamEvent::Ended(result) => {
                self.streaming.sse.running = false;
                self.streaming.sse.stop = None;
                match result {
                    Ok(count) => {
                        push_log(
                            &mut self.streaming.sse.log,
                            LogLine::new(
                                "--",
                                format!("stream selesai ({count} event)"),
                                Tone::Info,
                            ),
                        );
                        self.status = format!("SSE selesai: {count} event");
                    }
                    Err(error) => {
                        push_log(
                            &mut self.streaming.sse.log,
                            LogLine::new("--", format!("error: {error}"), Tone::Danger),
                        );
                        self.status = format!("SSE gagal: {error}");
                    }
                }
                self.streaming.sse.scroll.scroll_to_bottom();
                cx.notify();
                return false;
            }
        }
        cx.notify();
        true
    }

    fn sse_stop(&mut self, cx: &mut Context<Self>) {
        if let Some(stop) = &self.streaming.sse.stop {
            stop.store(true, Ordering::Relaxed);
        }
        // UI langsung berhenti; event sisa generasi ini tetap
        // diterima sampai Ended agar hitungan akhir akurat, tetapi
        // tombol Mulai bisa ditekan lagi setelah Ended tiba.
        self.status = "Menghentikan stream SSE…".to_string();
        cx.notify();
    }

    // ---------------- gRPC ----------------

    pub(crate) fn grpc_intent(&mut self, intent: GrpcIntent, cx: &mut Context<Self>) {
        match intent {
            GrpcIntent::LoadSchema => self.grpc_load_schema(cx),
            GrpcIntent::ToggleReflection => {
                self.streaming.grpc.use_reflection = !self.streaming.grpc.use_reflection;
                self.apply_editor_to_document();
                cx.notify();
            }
            GrpcIntent::Invoke => self.grpc_invoke(cx),
            GrpcIntent::FillExample => self.grpc_fill_example(cx),
            GrpcIntent::ClearLog => {
                self.streaming.grpc.log.clear();
                cx.notify();
            }
            GrpcIntent::CopyLog => {
                let text = self
                    .streaming
                    .grpc
                    .log
                    .iter()
                    .map(LogLine::render)
                    .collect::<Vec<_>>()
                    .join("\n");
                self.copy_text(text, "Log gRPC", cx);
            }
        }
    }

    /// Pilih method dari daftar; editor pesan yang masih kosong /
    /// `{}` diisi contoh JSON dari skema.
    pub(crate) fn grpc_select_method(&mut self, spec: String, cx: &mut Context<Self>) {
        self.streaming.grpc.selected = spec;
        self.apply_editor_to_document();
        let body = self.body.value().trim().to_string();
        if body.is_empty() || body == "{}" {
            self.grpc_fill_example(cx);
            return;
        }
        cx.notify();
    }

    fn grpc_fill_example(&mut self, cx: &mut Context<Self>) {
        let example = self.streaming.grpc.schema.as_ref().and_then(|schema| {
            schema
                .find_method(&self.streaming.grpc.selected)
                .ok()
                .map(|method| schema.example_json(&method))
        });
        match example {
            Some(value) => {
                let text =
                    serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string());
                self.body_kind = BodyKind::Json;
                self.body.set_value(text);
                self.apply_editor_to_document();
                self.status = "Contoh pesan JSON diisi dari skema".to_string();
            }
            None => {
                self.status = "Muat skema dan pilih method dulu untuk contoh pesan".to_string();
            }
        }
        cx.notify();
    }

    fn grpc_load_schema(&mut self, cx: &mut Context<Self>) {
        if self.streaming.grpc.loading {
            return;
        }
        let Some(request) = self.prepare_streaming_request() else {
            self.status = "Buka request dulu".to_string();
            cx.notify();
            return;
        };
        let use_reflection = self.streaming.grpc.use_reflection;
        let proto_path = self.streaming.grpc.proto_path.value().trim().to_string();
        if !use_reflection && proto_path.is_empty() {
            self.status = "Isi path file .proto, atau aktifkan server reflection".to_string();
            self.streaming.grpc.pending_invoke = false;
            cx.notify();
            return;
        }
        let timeout = self.streaming_timeout(&request);
        let settings = self.settings.clone();
        self.streaming.grpc.generation += 1;
        let generation = self.streaming.grpc.generation;
        self.streaming.grpc.loading = true;
        self.status = if use_reflection {
            format!("Mengambil skema reflection dari {}…", request.url)
        } else {
            format!("Mengompilasi {proto_path}…")
        };
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel::<Result<GrpcSchema, String>>();
        spawn_runtime(move || async move {
            let result = if use_reflection {
                grpc_reflection_schema(
                    &request.url,
                    None,
                    &request.headers,
                    &request.auth,
                    timeout,
                    &settings,
                )
                .await
            } else {
                GrpcSchema::from_proto_file(std::path::Path::new(&proto_path))
            };
            let _ = tx.send(result);
        });
        cx.spawn(async move |this, cx| {
            let result = rx
                .await
                .unwrap_or_else(|_| Err("pemuatan skema dibatalkan".to_string()));
            let _ = this.update(cx, |shell, cx| {
                shell.on_grpc_schema(generation, result, cx);
            });
        })
        .detach();
    }

    fn on_grpc_schema(
        &mut self,
        generation: u64,
        result: Result<GrpcSchema, String>,
        cx: &mut Context<Self>,
    ) {
        if generation != self.streaming.grpc.generation {
            return;
        }
        self.streaming.grpc.loading = false;
        match result {
            Ok(schema) => {
                let methods = schema.methods();
                let source = schema.source.clone();
                if !methods
                    .iter()
                    .any(|m| m.spec() == self.streaming.grpc.selected)
                {
                    self.streaming.grpc.selected = methods
                        .first()
                        .map_or_else(String::new, GrpcMethodInfo::spec);
                }
                push_log(
                    &mut self.streaming.grpc.log,
                    LogLine::new(
                        "--",
                        format!("skema dimuat dari {source}: {} method", methods.len()),
                        Tone::Info,
                    ),
                );
                self.streaming.grpc.methods = methods;
                self.streaming.grpc.schema = Some(schema);
                self.apply_editor_to_document();
                self.status = format!("Skema gRPC dimuat ({source})");
                if self.streaming.grpc.pending_invoke {
                    self.streaming.grpc.pending_invoke = false;
                    self.grpc_invoke(cx);
                    return;
                }
            }
            Err(error) => {
                self.streaming.grpc.pending_invoke = false;
                push_log(
                    &mut self.streaming.grpc.log,
                    LogLine::new("--", format!("skema gagal: {error}"), Tone::Danger),
                );
                self.status = format!("Skema gRPC gagal: {error}");
            }
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)]
    fn grpc_invoke(&mut self, cx: &mut Context<Self>) {
        if self.streaming.grpc.invoking || self.streaming.grpc.loading {
            return;
        }
        if self.streaming.grpc.schema.is_none() {
            // Invoke tanpa skema: muat skema dulu, lalu lanjut
            // invoke otomatis (pending_invoke).
            self.streaming.grpc.pending_invoke = true;
            self.grpc_load_schema(cx);
            return;
        }
        let Some(request) = self.prepare_streaming_request() else {
            self.status = "Buka request dulu".to_string();
            cx.notify();
            return;
        };
        let Some(schema) = self.streaming.grpc.schema.clone() else {
            return;
        };
        let spec = self.streaming.grpc.selected.clone();
        if spec.is_empty() {
            self.status = "Pilih method gRPC dulu".to_string();
            cx.notify();
            return;
        }
        let client_streaming = self
            .streaming
            .grpc
            .selected_method()
            .is_some_and(|method| method.client_streaming);
        let message_text = match &request.body {
            RequestBody::Json(text) => text.clone(),
            _ => self.body.value().to_string(),
        };
        let inputs = match parse_grpc_inputs(&message_text, client_streaming) {
            Ok(inputs) => inputs,
            Err(error) => {
                push_log(
                    &mut self.streaming.grpc.log,
                    LogLine::new("--", error.clone(), Tone::Danger),
                );
                self.status = error;
                cx.notify();
                return;
            }
        };
        let timeout = self.streaming_timeout(&request);
        let settings = self.settings.clone();
        self.streaming.grpc.invoking = true;
        push_log(
            &mut self.streaming.grpc.log,
            LogLine::new(
                ">>",
                format!("{} {} ({} pesan)", request.url, spec, inputs.len()),
                Tone::Accent,
            ),
        );
        for input in &inputs {
            push_log(
                &mut self.streaming.grpc.log,
                LogLine::new(
                    ">>",
                    serde_json::to_string_pretty(input).unwrap_or_else(|_| input.to_string()),
                    Tone::Accent,
                ),
            );
        }
        self.streaming.grpc.scroll.scroll_to_bottom();
        self.status = format!("Memanggil {spec}…");
        cx.notify();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<GrpcCallEvent>();
        spawn_runtime(move || async move {
            let message_tx = tx.clone();
            let result = grpc_call_streaming(
                &request.url,
                &schema,
                &spec,
                &inputs,
                &request.headers,
                &request.auth,
                timeout,
                &settings,
                move |value| {
                    let _ = message_tx.send(GrpcCallEvent::Message(value.clone()));
                },
            )
            .await
            .map(|result| (result.metadata, result.trailers))
            .map_err(|error| {
                let mut text = error.to_string();
                for header in &error.metadata {
                    use std::fmt::Write as _;
                    let _ = write!(text, "\n{}: {}", header.name, header.value);
                }
                text
            });
            let _ = tx.send(GrpcCallEvent::Done(result));
        });
        cx.spawn(async move |this, cx| {
            while let Some(event) = rx.recv().await {
                let keep = this
                    .update(cx, |shell, cx| shell.on_grpc_call_event(event, cx))
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }

    fn on_grpc_call_event(&mut self, event: GrpcCallEvent, cx: &mut Context<Self>) -> bool {
        match event {
            GrpcCallEvent::Message(value) => {
                push_log(
                    &mut self.streaming.grpc.log,
                    LogLine::new(
                        "<<",
                        serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string()),
                        Tone::Success,
                    ),
                );
                self.streaming.grpc.scroll.scroll_to_bottom();
                cx.notify();
                true
            }
            GrpcCallEvent::Done(result) => {
                self.streaming.grpc.invoking = false;
                match result {
                    Ok((metadata, trailers)) => {
                        for header in &metadata {
                            push_log(
                                &mut self.streaming.grpc.log,
                                LogLine::new(
                                    "--",
                                    format!("metadata {}: {}", header.name, header.value),
                                    Tone::Info,
                                ),
                            );
                        }
                        for header in &trailers {
                            push_log(
                                &mut self.streaming.grpc.log,
                                LogLine::new(
                                    "--",
                                    format!("trailer {}: {}", header.name, header.value),
                                    Tone::Info,
                                ),
                            );
                        }
                        push_log(
                            &mut self.streaming.grpc.log,
                            LogLine::new("--", "panggilan selesai (OK)", Tone::Success),
                        );
                        self.status = "gRPC selesai (OK)".to_string();
                    }
                    Err(error) => {
                        push_log(
                            &mut self.streaming.grpc.log,
                            LogLine::new("--", error.clone(), Tone::Danger),
                        );
                        self.status = format!("gRPC gagal: {error}");
                    }
                }
                self.streaming.grpc.scroll.scroll_to_bottom();
                cx.notify();
                false
            }
        }
    }

    /// Aksi utama mode streaming (tombol di URL bar / Ctrl+Enter):
    /// WS hubung/putus, SSE mulai/berhenti, gRPC invoke.
    pub(crate) fn streaming_primary_action(&mut self, cx: &mut Context<Self>) {
        match self.streaming_mode() {
            Some(StreamingMode::WebSocket) => {
                if self.streaming.ws.state.can_send()
                    || self.streaming.ws.state == WsState::Connecting
                {
                    self.ws_intent(WsIntent::Disconnect, cx);
                } else {
                    self.ws_intent(WsIntent::Connect, cx);
                }
            }
            Some(StreamingMode::Sse) => {
                if self.streaming.sse.running {
                    self.sse_intent(SseIntent::Stop, cx);
                } else {
                    self.sse_intent(SseIntent::Start, cx);
                }
            }
            Some(StreamingMode::Grpc) => self.grpc_intent(GrpcIntent::Invoke, cx),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------
// Render: selector jenis + panel streaming
// ---------------------------------------------------------------------

/// Baris selector jenis request (HTTP/GraphQL/WebSocket/gRPC/SSE)
/// di atas URL bar, dengan petunjuk singkat mode aktif.
pub(crate) fn kind_selector(
    shell: &Shell,
    entity: &Entity<Shell>,
    request: &ApiRequest,
) -> AnyElement {
    let theme = shell.theme.clone();
    let mode = StreamingMode::of(request);
    let mut row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(theme.spacing.sm))
        .px(px(theme.spacing.xl))
        .pt(px(theme.spacing.md));
    for candidate in StreamingMode::all() {
        row = row.child(
            Chip::new(format!("kind-{}", candidate.label()), candidate.label())
                .selected(mode == candidate)
                .tooltip(candidate.hint())
                .on_click(click(entity, move |shell, cx| {
                    shell.set_streaming_mode(candidate, cx);
                })),
        );
    }
    row.child(
        div()
            .text_size(px(theme.type_scale.small))
            .text_color(theme.colors.text_muted)
            .child(mode.hint()),
    )
    .into_any_element()
}

/// Label + keadaan tombol utama URL bar untuk mode aktif:
/// (label, glyph, loading). HTTP/GraphQL memakai Kirim biasa.
pub(crate) fn primary_action_label(shell: &Shell, mode: StreamingMode) -> (&'static str, bool) {
    match mode {
        StreamingMode::WebSocket => {
            if shell.streaming.ws.state.can_send() {
                ("Putus", false)
            } else if shell.streaming.ws.state == WsState::Connecting {
                ("Menghubungkan…", true)
            } else {
                ("Hubungkan", false)
            }
        }
        StreamingMode::Sse => {
            if shell.streaming.sse.running {
                ("Berhenti", false)
            } else {
                ("Mulai stream", false)
            }
        }
        StreamingMode::Grpc => {
            if shell.streaming.grpc.invoking || shell.streaming.grpc.loading {
                ("Memanggil…", true)
            } else {
                ("Invoke", false)
            }
        }
        StreamingMode::Http | StreamingMode::GraphQl => {
            if shell.sending {
                ("Mengirim…", true)
            } else {
                ("Kirim", false)
            }
        }
    }
}

pub(crate) fn url_placeholder(mode: StreamingMode) -> &'static str {
    mode.url_placeholder()
}

/// Panel streaming mode aktif (tab Streaming): mengisi ruang
/// editor, log scroll mengikuti pesan terbaru.
pub(crate) fn streaming_panel(
    shell: &Shell,
    entity: &Entity<Shell>,
    request: &ApiRequest,
) -> AnyElement {
    match StreamingMode::of(request) {
        StreamingMode::WebSocket => ws_panel(shell, entity),
        StreamingMode::Sse => sse_panel(shell, entity),
        StreamingMode::Grpc => grpc_panel(shell, entity),
        StreamingMode::Http | StreamingMode::GraphQl => EmptyState::message(
            "streaming-none",
            "Bukan mode streaming",
            "Pilih WebSocket, gRPC, atau SSE di selector jenis request.",
        )
        .into_any_element(),
    }
}

fn panel_column(shell: &Shell) -> gpui::Div {
    let theme = shell.theme.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(theme.spacing.md))
        .flex_1()
        .min_h_0()
}

fn header_row(shell: &Shell) -> gpui::Div {
    let theme = shell.theme.clone();
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(theme.spacing.md))
        .flex_none()
}

fn note(shell: &Shell, text: impl Into<String>) -> AnyElement {
    let theme = shell.theme.clone();
    div()
        .text_size(px(theme.type_scale.small))
        .text_color(theme.colors.text_muted)
        .child(text.into())
        .into_any_element()
}

/// Satu baris log: waktu (muted), penanda arah/jenis (berwarna),
/// teks mono yang membungkus.
fn log_row(shell: &Shell, at: &str, marker: &str, text: &str, tone: Tone) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(theme.spacing.md))
        .py(px(theme.spacing.xxs))
        .child(
            div()
                .flex_none()
                .w(px(64.0))
                .font_family(theme.mono_font.clone())
                .text_size(px(theme.type_scale.micro))
                .text_color(c.text_muted)
                .child(at.to_string()),
        )
        .child(
            div()
                .flex_none()
                .min_w(px(44.0))
                .font_family(theme.mono_font.clone())
                .text_size(px(theme.type_scale.small))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(tone.foreground(&theme))
                .child(marker.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(theme.mono_font.clone())
                .text_size(px(theme.type_scale.small))
                .text_color(c.text_secondary)
                .child(if text.is_empty() {
                    " ".to_string()
                } else {
                    text.to_string()
                }),
        )
        .into_any_element()
}

fn log_scroll(
    shell: &Shell,
    id: &'static str,
    handle: &ScrollHandle,
    rows: Vec<AnyElement>,
    empty: AnyElement,
) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    let mut column = div()
        .id(id)
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(handle)
        .p(px(theme.spacing.md))
        .rounded(px(theme.radius.md))
        .bg(c.app_bg)
        .border_1()
        .border_color(c.border_subtle);
    if rows.is_empty() {
        column = column.child(empty);
    }
    for row in rows {
        column = column.child(row);
    }
    column.into_any_element()
}

fn ws_state_tone(state: &WsState) -> Tone {
    match state {
        WsState::Connected => Tone::Success,
        WsState::Connecting | WsState::Closing => Tone::Info,
        WsState::Error { .. } => Tone::Danger,
        WsState::Disconnected | WsState::Closed => Tone::Neutral,
    }
}

#[allow(clippy::too_many_lines)]
fn ws_panel(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let model = &shell.streaming.ws;
    let connected = model.state.can_send();
    let connecting = model.state == WsState::Connecting;
    let mut header =
        header_row(shell)
            .child(div().flex_none().child(
                Badge::new("ws-state", model.state.label()).tone(ws_state_tone(&model.state)),
            ))
            .child(note(
                shell,
                if model.url.is_empty() {
                    "Headers & auth dari tab Headers/Auth ikut saat handshake.".to_string()
                } else {
                    model.url.clone()
                },
            ))
            .child(div().flex_1());
    if connected || connecting {
        header = header.child(
            Button::new("ws-disconnect", "Putus")
                .variant(ButtonVariant::Danger)
                .tooltip("Tutup koneksi WebSocket")
                .on_click(click(entity, |shell, cx| {
                    shell.ws_intent(WsIntent::Disconnect, cx);
                })),
        );
    } else {
        header = header.child(
            Button::new("ws-connect", "Hubungkan")
                .variant(ButtonVariant::Primary)
                .glyph("⇄")
                .tooltip("Hubungkan ke URL ws:// / wss:// di atas")
                .on_click(click(entity, |shell, cx| {
                    shell.ws_intent(WsIntent::Connect, cx);
                })),
        );
    }
    header = header
        .child(
            Button::new("ws-ping", "Ping")
                .variant(ButtonVariant::Ghost)
                .disabled(!connected)
                .tooltip("Kirim frame ping")
                .on_click(click(entity, |shell, cx| {
                    shell.ws_intent(WsIntent::Ping, cx);
                })),
        )
        .child(
            IconButton::new("ws-copy-log", "⧉")
                .tooltip("Salin log WebSocket")
                .on_click(click(entity, |shell, cx| {
                    shell.ws_intent(WsIntent::CopyLog, cx);
                })),
        )
        .child(
            Button::new("ws-clear-log", "Bersihkan log")
                .variant(ButtonVariant::Ghost)
                .on_click(click(entity, |shell, cx| {
                    shell.ws_intent(WsIntent::ClearLog, cx);
                })),
        );

    let rows: Vec<AnyElement> = model
        .log
        .entries
        .iter()
        .map(|entry| {
            let tone = match entry.direction {
                WsDirection::Sent => Tone::Accent,
                WsDirection::Received => Tone::Success,
                WsDirection::System => {
                    if entry.text.starts_with("error") {
                        Tone::Danger
                    } else {
                        Tone::Info
                    }
                }
            };
            let marker = format!("{} {}", entry.direction.marker(), entry.kind.label());
            log_row(shell, &entry.at, &marker, &entry.text, tone)
        })
        .collect();

    let theme = shell.theme.clone();
    panel_column(shell)
        .child(header)
        .child(log_scroll(
            shell,
            "ws-log-scroll",
            &model.scroll,
            rows,
            EmptyState::message(
                "ws-log-empty",
                "Belum ada pesan",
                "Tekan Hubungkan, lalu kirim pesan teks di bawah. \
                 Pesan masuk/keluar tampil di sini dengan arah dan waktu.",
            )
            .into_any_element(),
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.md))
                .flex_none()
                .child(div().flex_1().min_w_0().child(text_field(
                    shell,
                    entity,
                    "ws-draft",
                    model.draft.clone(),
                    FocusField::WsDraft,
                    "Pesan teks / JSON — Enter untuk kirim",
                    true,
                )))
                .child(
                    Button::new("ws-format", "Rapikan JSON")
                        .variant(ButtonVariant::Ghost)
                        .tooltip("Padatkan draft menjadi JSON satu baris bila valid")
                        .on_click(click(entity, |shell, cx| {
                            let text = shell.streaming.ws.draft.value().to_string();
                            match serde_json::from_str::<serde_json::Value>(&text) {
                                Ok(value) => {
                                    shell.streaming.ws.draft.set_value(value.to_string());
                                    shell.status = "Draft JSON dirapikan".to_string();
                                }
                                Err(_) => {
                                    shell.status = "Draft bukan JSON valid".to_string();
                                }
                            }
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("ws-send", "Kirim pesan")
                        .variant(ButtonVariant::Primary)
                        .glyph("➤")
                        .disabled(!connected)
                        .tooltip("Kirim pesan teks (Enter)")
                        .on_click(click(entity, |shell, cx| {
                            shell.ws_intent(WsIntent::SendMessage, cx);
                        })),
                ),
        )
        .into_any_element()
}

fn sse_panel(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let model = &shell.streaming.sse;
    let mut header = header_row(shell)
        .child(
            div().flex_none().child(
                Badge::new(
                    "sse-state",
                    if model.running {
                        "streaming"
                    } else {
                        "berhenti"
                    },
                )
                .tone(if model.running {
                    Tone::Success
                } else {
                    Tone::Neutral
                }),
            ),
        )
        .child(note(
            shell,
            format!(
                "{} event{}",
                model.events,
                if model.url.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", model.url)
                }
            ),
        ))
        .child(div().flex_1());
    if model.running {
        header = header.child(
            Button::new("sse-stop", "Berhenti")
                .variant(ButtonVariant::Danger)
                .tooltip("Hentikan stream SSE")
                .on_click(click(entity, |shell, cx| {
                    shell.sse_intent(SseIntent::Stop, cx);
                })),
        );
    } else {
        header = header.child(
            Button::new("sse-start", "Mulai stream")
                .variant(ButtonVariant::Primary)
                .glyph("≋")
                .tooltip("Buka stream text/event-stream dari URL di atas")
                .on_click(click(entity, |shell, cx| {
                    shell.sse_intent(SseIntent::Start, cx);
                })),
        );
    }
    header = header
        .child(
            IconButton::new("sse-copy-log", "⧉")
                .tooltip("Salin log SSE")
                .on_click(click(entity, |shell, cx| {
                    shell.sse_intent(SseIntent::CopyLog, cx);
                })),
        )
        .child(
            Button::new("sse-clear-log", "Bersihkan log")
                .variant(ButtonVariant::Ghost)
                .on_click(click(entity, |shell, cx| {
                    shell.sse_intent(SseIntent::ClearLog, cx);
                })),
        );

    let rows: Vec<AnyElement> = model
        .log
        .iter()
        .map(|line| log_row(shell, &line.at, &line.marker, &line.text, line.tone))
        .collect();

    panel_column(shell)
        .child(header)
        .child(log_scroll(
            shell,
            "sse-log-scroll",
            &model.scroll,
            rows,
            EmptyState::message(
                "sse-log-empty",
                "Belum ada event",
                "Tekan Mulai stream. Event tampil per baris dengan nama event, \
                 data, id, dan waktu terima.",
            )
            .into_any_element(),
        ))
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn grpc_panel(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    let model = &shell.streaming.grpc;

    // Baris sumber skema: reflection / file .proto + muat.
    let schema_row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(theme.spacing.md))
        .flex_none()
        .child(
            Switch::new("grpc-reflection")
                .label("Server reflection")
                .checked(model.use_reflection)
                .on_click(click(entity, |shell, cx| {
                    shell.grpc_intent(GrpcIntent::ToggleReflection, cx);
                })),
        )
        .child(div().flex_1().min_w_0().child(text_field(
            shell,
            entity,
            "grpc-proto-path",
            model.proto_path.clone(),
            FocusField::GrpcProtoPath,
            "/path/ke/service.proto (Enter untuk muat)",
            true,
        )))
        .child(
            Button::new(
                "grpc-load-schema",
                if model.loading {
                    "Memuat…"
                } else {
                    "Muat skema"
                },
            )
            .variant(ButtonVariant::Secondary)
            .loading(model.loading)
            .tooltip("Kompilasi .proto atau ambil skema dari reflection server")
            .on_click(click(entity, |shell, cx| {
                shell.grpc_intent(GrpcIntent::LoadSchema, cx);
            })),
        )
        .child(note(
            shell,
            model.schema.as_ref().map_or_else(
                || "Skema belum dimuat".to_string(),
                |schema| format!("Skema: {}", schema.source),
            ),
        ));

    // Daftar service/method dari skema (klik untuk memilih).
    let mut method_list = div()
        .id("grpc-method-scroll")
        .flex()
        .flex_col()
        .gap(px(theme.spacing.xxs))
        .h(px(132.0))
        .flex_none()
        .overflow_y_scroll()
        .track_scroll(&model.method_scroll)
        .p(px(theme.spacing.sm))
        .rounded(px(theme.radius.md))
        .bg(c.app_bg)
        .border_1()
        .border_color(c.border_subtle);
    if model.methods.is_empty() {
        method_list = method_list.child(note(
            shell,
            "Belum ada method. Muat skema dari file .proto atau server reflection; \
             method yang tersimpan di request tetap bisa di-invoke setelah skema dimuat.",
        ));
        if !model.selected.is_empty() {
            method_list =
                method_list.child(note(shell, format!("Method tersimpan: {}", model.selected)));
        }
    }
    for method in &model.methods {
        let spec = method.spec();
        let selected = model.selected == spec;
        let label = format!(
            "{}  ({}) → ({})  [{}]",
            spec,
            method.input_type,
            method.output_type,
            method.streaming_label()
        );
        method_list = method_list.child(
            div()
                .id(format!("grpc-method-{spec}"))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.md))
                .h(px(28.0))
                .px(px(theme.spacing.md))
                .rounded(px(theme.radius.sm))
                .bg(if selected { c.selected_bg } else { c.surface })
                .border_1()
                .border_color(if selected { c.accent } else { c.border_subtle })
                .cursor(gpui::CursorStyle::PointingHand)
                .hover(|style| style.bg(c.surface_hover))
                .child(div().flex_none().child(
                    Badge::new(format!("grpc-method-kind-{spec}"), method.streaming_label()).tone(
                        if method.client_streaming || method.server_streaming {
                            Tone::Info
                        } else {
                            Tone::Neutral
                        },
                    ),
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(theme.mono_font.clone())
                        .text_size(px(theme.type_scale.small))
                        .text_color(if selected { c.text } else { c.text_secondary })
                        .child(label),
                )
                .on_click(click(entity, move |shell, cx| {
                    shell.grpc_select_method(spec.clone(), cx);
                })),
        );
    }

    // Editor pesan JSON (model yang sama dengan tab Body) + aksi.
    let selected_label = model.selected_method().map_or_else(
        || {
            if model.selected.is_empty() {
                "belum ada method terpilih".to_string()
            } else {
                model.selected.clone()
            }
        },
        |method| format!("{} [{}]", method.spec(), method.streaming_label()),
    );
    let message_header = header_row(shell)
        .child(note(shell, format!("Pesan JSON untuk {selected_label}")))
        .child(div().flex_1())
        .child(
            Button::new("grpc-example", "Contoh dari skema")
                .variant(ButtonVariant::Ghost)
                .tooltip("Isi editor dengan skeleton JSON method terpilih")
                .on_click(click(entity, |shell, cx| {
                    shell.grpc_intent(GrpcIntent::FillExample, cx);
                })),
        )
        .child(
            Button::new("grpc-prettify", "Prettify JSON")
                .variant(ButtonVariant::Ghost)
                .on_click(click(entity, |shell, cx| {
                    shell.prettify_body(cx);
                })),
        )
        .child(
            Button::new(
                "grpc-invoke",
                if model.invoking {
                    "Memanggil…"
                } else {
                    "Invoke"
                },
            )
            .variant(ButtonVariant::Primary)
            .glyph("⬡")
            .loading(model.invoking || model.loading)
            .tooltip("Panggil method (Ctrl+Enter). Client/bidi-streaming: array objek JSON.")
            .on_click(click(entity, |shell, cx| {
                shell.grpc_intent(GrpcIntent::Invoke, cx);
            })),
        );

    let log_header = header_row(shell)
        .child(note(
            shell,
            "Log panggilan: >> request, << response (streaming tampil per pesan), \
             metadata/trailer di akhir.",
        ))
        .child(div().flex_1())
        .child(
            IconButton::new("grpc-copy-log", "⧉")
                .tooltip("Salin log gRPC")
                .on_click(click(entity, |shell, cx| {
                    shell.grpc_intent(GrpcIntent::CopyLog, cx);
                })),
        )
        .child(
            Button::new("grpc-clear-log", "Bersihkan log")
                .variant(ButtonVariant::Ghost)
                .on_click(click(entity, |shell, cx| {
                    shell.grpc_intent(GrpcIntent::ClearLog, cx);
                })),
        );

    let rows: Vec<AnyElement> = model
        .log
        .iter()
        .map(|line| log_row(shell, &line.at, &line.marker, &line.text, line.tone))
        .collect();

    panel_column(shell)
        .child(schema_row)
        .child(method_list)
        .child(message_header)
        .child(
            div()
                .flex()
                .flex_col()
                .h(px(150.0))
                .flex_none()
                .child(multiline_field(
                    shell,
                    entity,
                    "grpc-message",
                    shell.body.clone(),
                    FocusField::Body,
                    "{\"message\": \"halo\"}",
                )),
        )
        .child(log_header)
        .child(log_scroll(
            shell,
            "grpc-log-scroll",
            &model.scroll,
            rows,
            EmptyState::message(
                "grpc-log-empty",
                "Belum ada panggilan",
                "Muat skema, pilih method, isi pesan JSON, lalu Invoke. \
                 Response streaming tampil satu per satu di sini.",
            )
            .into_any_element(),
        ))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_dari_request() {
        let mut request = ApiRequest::new("r", Method::Get, "https://a.b");
        assert_eq!(StreamingMode::of(&request), StreamingMode::Http);
        request.settings.sse = true;
        assert_eq!(StreamingMode::of(&request), StreamingMode::Sse);
        request.kind = RequestKind::WebSocket;
        assert_eq!(StreamingMode::of(&request), StreamingMode::WebSocket);
        request.kind = RequestKind::Grpc;
        assert_eq!(StreamingMode::of(&request), StreamingMode::Grpc);
        request.kind = RequestKind::GraphQl;
        assert_eq!(StreamingMode::of(&request), StreamingMode::GraphQl);
    }

    #[test]
    fn konversi_skema_url() {
        assert_eq!(convert_scheme("https://a.b/x", true), "wss://a.b/x");
        assert_eq!(convert_scheme("http://a.b", true), "ws://a.b");
        assert_eq!(convert_scheme("wss://a.b/x", false), "https://a.b/x");
        assert_eq!(convert_scheme("ws://a.b", false), "http://a.b");
        assert_eq!(convert_scheme("localhost:50051", true), "localhost:50051");
        assert_eq!(convert_scheme("ws://a.b", true), "ws://a.b");
    }

    #[test]
    fn parse_pesan_grpc() {
        assert_eq!(
            parse_grpc_inputs("", false).expect("kosong"),
            vec![serde_json::json!({})]
        );
        assert_eq!(
            parse_grpc_inputs("{\"a\":1}", false).expect("objek"),
            vec![serde_json::json!({"a": 1})]
        );
        assert!(parse_grpc_inputs("[{\"a\":1}]", false).is_err());
        assert_eq!(
            parse_grpc_inputs("[{\"a\":1},{\"a\":2}]", true)
                .expect("array streaming")
                .len(),
            2
        );
        assert!(parse_grpc_inputs("[1]", true).is_err());
        assert!(parse_grpc_inputs("bukan json", false).is_err());
        assert!(parse_grpc_inputs("42", false).is_err());
    }

    #[test]
    fn identitas_screen_streaming() {
        assert_eq!(WsScreen::identity().route, "websocket");
        assert_eq!(SseScreen::identity().route, "sse");
        assert_eq!(GrpcScreen::identity().route, "grpc");
    }
}
