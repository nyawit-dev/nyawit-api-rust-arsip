//! domain: jantung murni Nyawit API.
//!
//! Model (Request, Response, Collection, Environment, Auth, Body,
//! Settings), substitusi variabel, assertion, encoding form/query,
//! import/export Postman, tokenizer JSON, use case, dan port
//! (trait) untuk HTTP dan penyimpanan. Crate ini TIDAK bergantung
//! reqwest/tokio/GPUI — aturan bisnis bisa dites tanpa jaringan.

pub mod assertions;
pub mod auth;
pub mod encoding;
pub mod highlight;
pub mod models;
pub mod ports;
pub mod postman;
pub mod usecases;

pub use assertions::{check_assertions, Assertion, AssertionResult};
pub use auth::{apply_auth, AppliedAuth};
pub use highlight::{highlight_json, validate_json, Token, TokenKind};
pub use models::{
    ApiKeyPlacement, ApiRequest, ApiResponse, Auth, Collection, Environment, FormField, FormValue,
    Header, HistoryEntry, KeyValue, Method, RequestBody, Settings,
};
pub use ports::{
    CollectionRepository, EnvironmentRepository, HistoryRepository, HttpTransport, RepositoryError,
    SettingsRepository, TransportError,
};
pub use postman::{export_postman, import_postman};
