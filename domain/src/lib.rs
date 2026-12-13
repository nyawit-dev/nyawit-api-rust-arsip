//! domain: jantung murni Nyawit API.
//!
//! Model (Request, Response, Collection, Environment, Auth, Body,
//! Settings, Cookie), substitusi variabel, assertion, encoding
//! form/query, signing auth (Digest/OAuth1/OAuth2/AWS SigV4/WSSE/
//! EdgeGrid/NTLM), cookie jar, import/export Postman, tokenizer JSON,
//! use case, dan port (trait) untuk HTTP dan penyimpanan. Crate ini
//! TIDAK bergantung reqwest/tokio/GPUI — aturan bisnis bisa dites
//! tanpa jaringan. Crypto (sha1/sha2/md-5/hmac) boleh di sini karena
//! signing adalah aturan murni.

pub mod assertions;
pub mod auth;
pub mod cookies;
pub mod encoding;
pub mod highlight;
pub mod models;
pub mod ntlm;
pub mod ports;
pub mod postman;
pub mod usecases;

pub use assertions::{check_assertions, Assertion, AssertionResult};
pub use auth::{apply_auth, apply_auth_with_context, AppliedAuth, AuthContext};
pub use cookies::{Cookie, CookieJar};
pub use highlight::{highlight_json, validate_json, Token, TokenKind};
pub use models::{
    ApiKeyPlacement, ApiRequest, ApiResponse, Auth, ClientCert, Collection, Environment, FormField,
    FormValue, Header, HistoryEntry, KeyValue, Method, OAuth2Grant, ProxyMode, RequestBody,
    Settings,
};
pub use ports::{
    CollectionRepository, CookieRepository, EnvironmentRepository, HistoryRepository,
    HttpTransport, OAuth2TokenRepository, RepositoryError, SettingsRepository, TransportError,
};
pub use postman::{export_postman, import_postman};
