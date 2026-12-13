//! `YamlSettingsRepository`: implementasi contract domain `SettingsRepository`
//! (setara `class YamlSettingsRepository : SettingsRepository` di Kotlin) di atas
//! penyimpanan YAML lokal bersama (`super::storage::Storage`).

use domain::contract::{RepositoryError, SettingsRepository};
use domain::model::models::Settings;

use super::storage::Storage;

#[derive(Debug, Clone)]
pub struct YamlSettingsRepository {
    storage: Storage,
}

impl YamlSettingsRepository {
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

impl SettingsRepository for YamlSettingsRepository {
    fn save_settings(&self, settings: &Settings) -> Result<(), RepositoryError> {
        self.storage
            .save_settings(settings)
            .map_err(RepositoryError::from)
    }

    fn load_settings(&self) -> Result<Settings, RepositoryError> {
        self.storage.load_settings().map_err(RepositoryError::from)
    }
}
