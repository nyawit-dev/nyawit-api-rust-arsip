//! nyawit-core: infrastruktur Nyawit API.
//!
//! Mesin HTTP (reqwest + tokio) dengan auth lengkap, cookie jar,
//! `OAuth2` token store, proxy/CA/mTLS, penyimpanan JSON lokal, dan
//! logging. Crate ini mengimplementasikan port dari `domain`
//! (`HttpTransport`, repository) dan tidak tahu soal tampilan.
//!
//! Pelajaran Rust di sini: async/await, error handling `Result` + `?`,
//! dan mengimplementasikan trait milik crate lain.

pub mod engine;
pub mod logging;
pub mod oauth2;
pub mod storage;
pub mod tls;

pub use engine::{auth_context, send, send_with_settings, EngineError, HttpEngine};
pub use storage::{Storage, StorageError};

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
