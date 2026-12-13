//! `JsonCookieRepository`: implementasi contract domain `CookieRepository`
//! (setara `class JsonCookieRepository : CookieRepository` di Kotlin) di atas
//! penyimpanan JSON lokal bersama (`super::storage::Storage`).

use domain::contract::{CookieRepository, RepositoryError};
use domain::model::cookies::CookieJar;

use super::storage::Storage;

#[derive(Debug, Clone)]
pub struct JsonCookieRepository {
    storage: Storage,
}

impl JsonCookieRepository {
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

impl CookieRepository for JsonCookieRepository {
    fn load_cookies(&self) -> Result<CookieJar, RepositoryError> {
        self.storage.load_cookies().map_err(RepositoryError::from)
    }

    fn save_cookies(&self, jar: &CookieJar) -> Result<(), RepositoryError> {
        self.storage
            .save_cookies(jar)
            .map_err(RepositoryError::from)
    }
}
