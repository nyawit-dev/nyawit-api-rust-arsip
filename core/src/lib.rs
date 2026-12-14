//! nyawit-core: infrastruktur Nyawit API — implementasi contract
//! domain, diorganisasi seperti pola repository/transport:
//!
//! - `repository/` — `Json*Repository` per contract repository
//!   domain di atas file JSON lokal (`Storage` bersama).
//! - `transport/`  — `ReqwestHttpTransport`,
//!   `TungsteniteWebSocketTransport`, `TonicGrpcTransport`,
//!   `ReqwestSseTransport`, GraphQL introspection.
//! - `service/`    — token `OAuth2`, TLS (proxy/CA/mTLS), logging,
//!   mesin script `bru.*` `QuickJS` + runner scripting.
//!
//! Crate ini tidak tahu soal tampilan. Pelajaran Rust di sini:
//! async/await, error handling `Result` + `?`, dan
//! mengimplementasikan trait milik crate lain.
//!
//! Alias modul lama (`nyawit_core::grpc`, `::storage`, `::oauth2`,
//! ...) dipertahankan sebagai re-export.

pub mod repository;
pub mod service;
pub mod transport;

// Alias kompatibilitas jalur lama -> lokasi baru.
pub use repository::storage;
pub use service::ai::{chat_completion_blocking, fetch_text_blocking, test_connection_blocking};
pub use service::git::GitRepo;
pub use service::mock_server::{start_mock_server, MockServerHandle};
pub use service::scripting::runner::{ScriptedResult, ScriptedRunner, SyncSender};
pub use service::scripting::RquickJsScriptEngine;
pub use service::system::{
    check_latest_release, open_folder_in_explorer, open_html_in_browser, open_in_browser,
    process_stats, run_shell_command, ProcessStats, TerminalResult, UpdateInfo,
};
pub use service::watch::{load_dotenv, parse_dotenv, DataWatcher, WatchEvent};
pub use service::{ai, git, logging, mock_server, net, oauth2, scripting, system, tls, watch};
pub use transport::{engine, graphql, grpc, sse, websocket};

pub use repository::storage::MAX_HISTORY_ENTRIES;
pub use repository::{
    JsonCollectionRepository, JsonCookieRepository, JsonEnvironmentRepository,
    JsonHistoryRepository, JsonOAuth2TokenRepository, JsonOAuthTokenRepository,
    JsonSettingsRepository, Storage, StorageError, YamlCollectionRepository, YamlCookieRepository,
    YamlEnvironmentRepository, YamlHistoryRepository, YamlOAuth2TokenRepository,
    YamlOAuthTokenRepository, YamlSettingsRepository,
};
pub use transport::{
    auth_context, collect_sse, connect_ws, connect_ws_with_settings, graphql_introspect, send,
    send_with_settings, sse_request, stream_sse, stream_sse_cancellable, ws_roundtrip,
    ws_roundtrip_with_settings, EngineError, HttpEngine, ReqwestHttpTransport, ReqwestSseTransport,
    TonicGrpcTransport, TungsteniteWebSocketTransport, WsCommand, WsSessionHandle,
};

/// Stempel waktu lokal untuk riwayat (domain tidak membaca jam).
#[must_use]
pub fn now_timestamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// Unix timestamp sekarang (cookie kedaluwarsa, token `OAuth2`).
#[must_use]
pub fn now_unix() -> i64 {
    chrono::Utc::now().timestamp()
}
