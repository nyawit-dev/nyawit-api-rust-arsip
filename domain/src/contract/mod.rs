//! Contract: trait yang didefinisikan domain, diimplementasikan
//! `core` — setara `interface` di Kotlin (mis.
//! `interface CollectionRepository`).
//!
//! Pelajaran: dependency inversion — domain menentukan kontraknya,
//! infrastruktur (HTTP, file) yang menyesuaikan. Domain tidak tahu
//! reqwest, tokio, atau GPUI sama sekali. Di Kotlin binding
//! interface->implementasi didaftarkan ke Hilt/Koin; di Rust
//! binding itu ditulis eksplisit di composition root
//! (`app/src/di.rs`, `pkg/cli/src/di.rs`): tipe konkret diisi ke
//! parameter generik use case, tanpa container/reflection.

use std::future::Future;
use std::time::Duration;

use crate::auth::OAuth2TokenRecord;
use crate::cookies::CookieJar;
use crate::model::scripting::{ScriptHost, ScriptOutcome, ScriptPhase, ScriptState};
use crate::models::{
    ApiRequest, ApiResponse, Auth, Collection, Environment, Header, HistoryEntry, Settings,
};
use crate::websocket::WsConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError(pub String);

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for TransportError {}

/// Kontrak pengiriman HTTP. `impl Future` di trait (RPITIT) membuat
/// trait async tanpa crate tambahan.
pub trait HttpTransport {
    fn send(
        &self,
        request: &ApiRequest,
    ) -> impl Future<Output = Result<ApiResponse, TransportError>> + Send;

    fn send_with_settings(
        &self,
        request: &ApiRequest,
        settings: &Settings,
    ) -> impl Future<Output = Result<ApiResponse, TransportError>> + Send;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryError(pub String);

impl std::fmt::Display for RepositoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for RepositoryError {}

pub trait CollectionRepository {
    fn save_collection(&self, collection: &Collection) -> Result<(), RepositoryError>;
    fn load_collections(&self) -> Result<Vec<Collection>, RepositoryError>;
}

pub trait EnvironmentRepository {
    fn save_environment(&self, env: &Environment) -> Result<(), RepositoryError>;
    fn load_environments(&self) -> Result<Vec<Environment>, RepositoryError>;
    fn delete_environment(&self, name: &str) -> Result<(), RepositoryError>;
}

pub trait HistoryRepository {
    fn append_history(&self, entry: HistoryEntry) -> Result<(), RepositoryError>;
    fn load_history(&self) -> Result<Vec<HistoryEntry>, RepositoryError>;
    fn clear_history(&self) -> Result<(), RepositoryError>;
}

pub trait SettingsRepository {
    fn save_settings(&self, settings: &Settings) -> Result<(), RepositoryError>;
    fn load_settings(&self) -> Result<Settings, RepositoryError>;
}

pub trait CookieRepository {
    fn load_cookies(&self) -> Result<CookieJar, RepositoryError>;
    fn save_cookies(&self, jar: &CookieJar) -> Result<(), RepositoryError>;
}

pub trait OAuth2TokenRepository {
    fn load_oauth2_tokens(&self) -> Result<Vec<OAuth2TokenRecord>, RepositoryError>;
    fn save_oauth2_tokens(&self, records: &[OAuth2TokenRecord]) -> Result<(), RepositoryError>;
}

/// Alias nama tanpa angka versi (penamaan pola repository).
pub use OAuth2TokenRepository as OAuthTokenRepository;

/// Kontrak transport WebSocket. Tipe sesi/penerima log adalah
/// associated type karena implementasinya (channel tokio) milik
/// `core` — domain hanya menentukan bentuk kontraknya, sama
/// seperti `interface` generik di Kotlin.
pub trait WebSocketTransport {
    type Session;
    type LogReceiver;

    fn connect(
        &self,
        config: &WsConfig,
        settings: &Settings,
    ) -> impl Future<Output = Result<(Self::Session, Self::LogReceiver), TransportError>> + Send;
}

/// Kontrak transport gRPC dinamis. Skema hasil kompilasi .proto /
/// reflection dan hasil panggilan adalah associated type milik
/// implementasi (`core`, tonic); domain hanya tahu kontraknya.
pub trait GrpcTransport {
    type Schema;
    type CallResult;
    type Error;

    #[allow(clippy::too_many_arguments)]
    fn call(
        &self,
        url: &str,
        schema: &Self::Schema,
        method_spec: &str,
        inputs: &[serde_json::Value],
        metadata_headers: &[Header],
        auth: &Auth,
        timeout: Duration,
        settings: &Settings,
    ) -> impl Future<Output = Result<Self::CallResult, Self::Error>> + Send;
}

/// Kontrak transport SSE (streaming text/event-stream).
pub trait SseTransport {
    fn collect(
        &self,
        request: &ApiRequest,
        settings: &Settings,
        max_events: usize,
    ) -> impl Future<Output = Result<Vec<crate::sse::SseEvent>, TransportError>> + Send;
}

/// Kontrak mesin script JS `bru.*`: domain menentukan bentuknya
/// (fase, state scope/cookie, callback host sinkron), `core`
/// mengimplementasikannya dengan `QuickJS` (sandbox safe/developer,
/// timeout + batas memori). Setara `interface ScriptEngine` Kotlin.
pub trait ScriptEngine {
    /// Jalankan satu script. `request` boleh dimutasi script
    /// (fase pre-request: `req.setUrl` dst); `response` ada pada
    /// fase post-response/tests. State (variabel/cookie) dimutasi
    /// di tempat agar berlaku ke fase/request berikutnya.
    fn execute(
        &self,
        script: &str,
        phase: ScriptPhase,
        request: &mut ApiRequest,
        response: Option<&ApiResponse>,
        state: &mut ScriptState,
        host: &ScriptHost,
    ) -> ScriptOutcome;
}
