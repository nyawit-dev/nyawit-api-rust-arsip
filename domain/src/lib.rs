//! domain: jantung murni Nyawit API.
//!
//! Model (Request, Response, Collection, Environment, Auth, Body,
//! Settings, Cookie), substitusi variabel, assertion, encoding
//! form/query, signing auth (Digest/OAuth1/OAuth2/AWS SigV4/WSSE/
//! EdgeGrid/NTLM), cookie jar, import/export Postman, tokenizer JSON,
//! model WebSocket/SSE, skema GraphQL, dan parser .proto,
//! use case, dan port (trait) untuk HTTP dan penyimpanan. Crate ini
//! TIDAK bergantung reqwest/tokio/GPUI — aturan bisnis bisa dites
//! tanpa jaringan. Crypto (sha1/sha2/md-5/hmac) boleh di sini karena
//! signing adalah aturan murni.

pub mod assertions;
pub mod auth;
pub mod cookies;
pub mod encoding;
pub mod graphql;
pub mod grpc;
pub mod highlight;
pub mod models;
pub mod ntlm;
pub mod ports;
pub mod postman;
pub mod sse;
pub mod usecases;
pub mod websocket;

pub use assertions::{check_assertions, Assertion, AssertionResult};
pub use auth::{apply_auth, apply_auth_with_context, AppliedAuth, AuthContext};
pub use cookies::{Cookie, CookieJar};
pub use graphql::{parse_introspection, GqlOperation, GqlSchema, INTROSPECTION_QUERY};
pub use grpc::{parse_proto, ProtoFile};
pub use highlight::{highlight_json, validate_json, Token, TokenKind};
pub use models::{
    soap_action_header, soap_envelope, ApiKeyPlacement, ApiRequest, ApiResponse, Auth, ClientCert,
    Collection, Environment, FormField, FormValue, GrpcConfig, Header, HistoryEntry, KeyValue,
    Method, OAuth2Grant, ProxyMode, RequestBody, RequestKind, Settings,
};
pub use ports::{
    CollectionRepository, CookieRepository, EnvironmentRepository, HistoryRepository,
    HttpTransport, OAuth2TokenRepository, RepositoryError, SettingsRepository, TransportError,
};
pub use postman::{export_postman, import_postman};
pub use sse::{parse_sse, SseEvent, SseParser};
pub use websocket::{WsConfig, WsDirection, WsLog, WsLogEntry, WsMessageKind, WsState};
