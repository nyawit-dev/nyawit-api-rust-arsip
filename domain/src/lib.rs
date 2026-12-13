//! domain: jantung murni Nyawit API.
//!
//! Model (Request, Response, Collection, Environment), substitusi
//! variabel, assertion, use case, dan port (trait) untuk HTTP dan
//! penyimpanan. Crate ini TIDAK bergantung reqwest/tokio/GPUI —
//! aturan bisnis bisa dites tanpa jaringan dan tanpa layar.
//!
//! Pelajaran Rust di sini: struct/enum, ownership & borrowing,
//! trait sebagai kontrak, dan serialisasi JSON dengan serde.

pub mod assertions;
pub mod models;
pub mod ports;
pub mod usecases;

pub use assertions::{check_assertions, Assertion, AssertionResult};
pub use models::{ApiRequest, ApiResponse, Collection, Environment, Header, HistoryEntry, Method};
pub use ports::{
    CollectionRepository, EnvironmentRepository, HistoryRepository, HttpTransport, RepositoryError,
    TransportError,
};
