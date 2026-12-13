//! Port: trait yang didefinisikan domain, diimplementasikan `core`.
//!
//! Pelajaran: dependency inversion — domain menentukan kontraknya,
//! infrastruktur (HTTP, file) yang menyesuaikan. Domain tidak tahu
//! reqwest, tokio, atau GPUI sama sekali.

use std::future::Future;

use crate::auth::OAuth2TokenRecord;
use crate::cookies::CookieJar;
use crate::models::{ApiRequest, ApiResponse, Collection, Environment, HistoryEntry, Settings};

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
