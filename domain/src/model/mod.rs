//! Model domain (setara `data class` / `sealed class` di Kotlin):
//! struktur data murni tanpa I/O. Logika yang bekerja di atas model
//! ini tinggal di `crate::service`, kontrak di `crate::contract`,
//! dan alur aplikasi di `crate::usecase`.

pub mod actions;
pub mod ai;
pub mod cookies;
pub mod deeplink;
pub mod dotenv;
pub mod git;
pub mod graphql;
pub mod grpc;
pub mod mock;
pub mod models;
pub mod pac;
pub mod scripting;
pub mod session;
pub mod spec;
pub mod sse;
pub mod websocket;
pub mod workspace;
