//! nyawit-core: infrastruktur Nyawit API.
//!
//! Mesin HTTP (reqwest + tokio) dengan auth lengkap, cookie jar,
//! WebSocket (tokio-tungstenite), SSE streaming, GraphQL
//! introspection, gRPC dinamis (tonic + protox + prost-reflect),
//! `OAuth2` token store, proxy/CA/mTLS, penyimpanan JSON lokal, dan
//! logging. Crate ini mengimplementasikan port dari `domain`
//! (`HttpTransport`, repository) dan tidak tahu soal tampilan.
//!
//! Pelajaran Rust di sini: async/await, error handling `Result` + `?`,
//! dan mengimplementasikan trait milik crate lain.

pub mod engine;
pub mod graphql;
pub mod grpc;
pub mod logging;
pub mod oauth2;
pub mod sse;
pub mod storage;
pub mod tls;
pub mod websocket;

pub use engine::{auth_context, send, send_with_settings, EngineError, HttpEngine};
pub use graphql::graphql_introspect;
pub use sse::{collect_sse, sse_request, stream_sse, stream_sse_cancellable};
pub use storage::{Storage, StorageError};
pub use websocket::{connect_ws, ws_roundtrip, WsCommand, WsSessionHandle};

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
