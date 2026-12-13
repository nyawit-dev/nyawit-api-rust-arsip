//! `JsonSettingsRepository`: implementasi contract domain `SettingsRepository`
//! (setara `class JsonSettingsRepository : SettingsRepository` di Kotlin) di atas
//! penyimpanan JSON lokal bersama (`super::storage::Storage`).

use domain::contract::{RepositoryError, SettingsRepository};
use domain::model::models::Settings;

use super::storage::Storage;

#[derive(Debug, Clone)]
pub struct JsonSettingsRepository {
    storage: Storage,
}

impl JsonSettingsRepository {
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

impl SettingsRepository for JsonSettingsRepository {
    fn save_settings(&self, settings: &Settings) -> Result<(), RepositoryError> {
        self.storage
            .save_settings(settings)
            .map_err(RepositoryError::from)
    }

    fn load_settings(&self) -> Result<Settings, RepositoryError> {
        self.storage.load_settings().map_err(RepositoryError::from)
    }
}
