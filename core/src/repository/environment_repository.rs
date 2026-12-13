//! `JsonEnvironmentRepository`: implementasi contract domain `EnvironmentRepository`
//! (setara `class JsonEnvironmentRepository : EnvironmentRepository` di Kotlin) di atas
//! penyimpanan JSON lokal bersama (`super::storage::Storage`).

use domain::contract::{EnvironmentRepository, RepositoryError};
use domain::model::models::Environment;

use super::storage::Storage;

#[derive(Debug, Clone)]
pub struct JsonEnvironmentRepository {
    storage: Storage,
}

impl JsonEnvironmentRepository {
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

impl EnvironmentRepository for JsonEnvironmentRepository {
    fn save_environment(&self, env: &Environment) -> Result<(), RepositoryError> {
        self.storage
            .save_environment(env)
            .map_err(RepositoryError::from)
    }

    fn load_environments(&self) -> Result<Vec<Environment>, RepositoryError> {
        self.storage
            .load_environments()
            .map_err(RepositoryError::from)
    }

    fn delete_environment(&self, name: &str) -> Result<(), RepositoryError> {
        self.storage
            .delete_environment(name)
            .map_err(RepositoryError::from)
    }
}
