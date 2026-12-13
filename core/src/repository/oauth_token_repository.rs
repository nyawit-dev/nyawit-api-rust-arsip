//! `JsonOAuthTokenRepository`: implementasi contract domain `OAuth2TokenRepository`
//! (setara `class JsonOAuthTokenRepository : OAuth2TokenRepository` di Kotlin) di atas
//! penyimpanan JSON lokal bersama (`super::storage::Storage`).

use domain::contract::{OAuth2TokenRepository, RepositoryError};
use domain::service::auth::OAuth2TokenRecord;

use super::storage::Storage;

#[derive(Debug, Clone)]
pub struct JsonOAuthTokenRepository {
    storage: Storage,
}

/// Alias nama tanpa angka versi.
pub type JsonOAuth2TokenRepository = JsonOAuthTokenRepository;

impl JsonOAuthTokenRepository {
    #[must_use]
    pub fn new(storage: Storage) -> Self {
        Self { storage }
    }

    /// Penyimpanan JSON bersama di bawahnya.
    #[must_use]
    pub fn storage(&self) -> &Storage {
        &self.storage
    }
}

impl OAuth2TokenRepository for JsonOAuthTokenRepository {
    fn load_oauth2_tokens(&self) -> Result<Vec<OAuth2TokenRecord>, RepositoryError> {
        self.storage
            .load_oauth2_tokens()
            .map_err(RepositoryError::from)
    }

    fn save_oauth2_tokens(&self, records: &[OAuth2TokenRecord]) -> Result<(), RepositoryError> {
        self.storage
            .save_oauth2_tokens(records)
            .map_err(RepositoryError::from)
    }
}
