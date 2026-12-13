//! Model domain (setara `data class` / `sealed class` di Kotlin):
//! struktur data murni tanpa I/O. Logika yang bekerja di atas model
//! ini tinggal di `crate::service`, kontrak di `crate::contract`,
//! dan alur aplikasi di `crate::usecase`.

pub mod actions;
pub mod cookies;
pub mod graphql;
pub mod grpc;
pub mod mock;
pub mod models;
pub mod scripting;
pub mod session;
pub mod sse;
pub mod websocket;
