//! nyawit-core: infrastruktur Nyawit API.
//!
//! Mesin HTTP (reqwest + tokio), penyimpanan JSON lokal, dan logging.
//! Crate ini mengimplementasikan port dari `domain`
//! (`HttpTransport`, repository) dan tidak tahu soal tampilan.
//!
//! Pelajaran Rust di sini: async/await, error handling `Result` + `?`,
//! dan mengimplementasikan trait milik crate lain.

pub mod engine;
pub mod logging;
pub mod storage;

pub use engine::{send, send_with_settings, EngineError, HttpEngine};
pub use storage::{Storage, StorageError};

/// Stempel waktu lokal untuk riwayat (domain tidak membaca jam).
#[must_use]
pub fn now_timestamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}
