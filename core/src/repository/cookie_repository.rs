//! `YamlCookieRepository`: implementasi contract domain `CookieRepository`
//! (setara `class YamlCookieRepository : CookieRepository` di Kotlin) di atas
//! penyimpanan YAML lokal bersama (`super::storage::Storage`).

use domain::contract::{CookieRepository, RepositoryError};
use domain::model::cookies::CookieJar;

use super::storage::Storage;

#[derive(Debug, Clone)]
pub struct YamlCookieRepository {
    storage: Storage,
}

impl YamlCookieRepository {
    #[must_use]
    pub fn new(storage: Storage) -> Self {
        Self { storage }
    }

    /// Penyimpanan YAML bersama di bawahnya.
    #[must_use]
    pub fn storage(&self) -> &Storage {
        &self.storage
    }
}

impl CookieRepository for YamlCookieRepository {
    fn load_cookies(&self) -> Result<CookieJar, RepositoryError> {
        self.storage.load_cookies().map_err(RepositoryError::from)
    }

    fn save_cookies(&self, jar: &CookieJar) -> Result<(), RepositoryError> {
        self.storage
            .save_cookies(jar)
            .map_err(RepositoryError::from)
    }
}
