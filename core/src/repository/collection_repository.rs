//! `JsonCollectionRepository`: implementasi contract domain `CollectionRepository`
//! (setara `class JsonCollectionRepository : CollectionRepository` di Kotlin) di atas
//! penyimpanan JSON lokal bersama (`super::storage::Storage`).

use domain::contract::{CollectionRepository, RepositoryError};
use domain::model::models::Collection;

use super::storage::Storage;

#[derive(Debug, Clone)]
pub struct JsonCollectionRepository {
    storage: Storage,
}

impl JsonCollectionRepository {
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

impl CollectionRepository for JsonCollectionRepository {
    fn save_collection(&self, collection: &Collection) -> Result<(), RepositoryError> {
        self.storage
            .save_collection(collection)
            .map_err(RepositoryError::from)
    }

    fn load_collections(&self) -> Result<Vec<Collection>, RepositoryError> {
        self.storage
            .load_collections()
            .map_err(RepositoryError::from)
    }
}
