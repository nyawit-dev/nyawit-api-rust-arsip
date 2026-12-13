//! `JsonHistoryRepository`: implementasi contract domain `HistoryRepository`
//! (setara `class JsonHistoryRepository : HistoryRepository` di Kotlin) di atas
//! penyimpanan JSON lokal bersama (`super::storage::Storage`).

use domain::contract::{HistoryRepository, RepositoryError};
use domain::model::models::HistoryEntry;

use super::storage::Storage;

#[derive(Debug, Clone)]
pub struct JsonHistoryRepository {
    storage: Storage,
}

impl JsonHistoryRepository {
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

impl HistoryRepository for JsonHistoryRepository {
    fn append_history(&self, entry: HistoryEntry) -> Result<(), RepositoryError> {
        self.storage
            .append_history(entry)
            .map_err(RepositoryError::from)
    }

    fn load_history(&self) -> Result<Vec<HistoryEntry>, RepositoryError> {
        self.storage.load_history().map_err(RepositoryError::from)
    }

    fn clear_history(&self) -> Result<(), RepositoryError> {
        self.storage.clear_history().map_err(RepositoryError::from)
    }
}
