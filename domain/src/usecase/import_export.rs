//! `ImportCollectionUseCase` / `ExportCollectionUseCase`:
//! format Postman Collection v2.1 (parser murni di
//! `crate::service::postman`), import opsional menyimpan lewat
//! contract `CollectionRepository` yang diinjeksi.

use crate::contract::{CollectionRepository, RepositoryError};
use crate::model::models::Collection;
use crate::service::postman::{export_postman, import_postman};

#[derive(Debug, Clone)]
pub struct ImportCollectionUseCase<R: CollectionRepository> {
    collections: R,
}

impl<R: CollectionRepository> ImportCollectionUseCase<R> {
    pub fn new(collections: R) -> Self {
        Self { collections }
    }

    /// Parse saja, tanpa menyimpan.
    pub fn execute(&self, text: &str) -> Result<Collection, String> {
        import_postman(text)
    }

    /// Parse lalu simpan ke repository yang diinjeksi.
    pub fn execute_and_save(&self, text: &str) -> Result<Collection, String> {
        let collection = self.execute(text)?;
        self.collections
            .save_collection(&collection)
            .map_err(|e: RepositoryError| e.to_string())?;
        Ok(collection)
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct ExportCollectionUseCase;

impl ExportCollectionUseCase {
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    #[must_use]
    pub fn execute(&self, collection: &Collection) -> String {
        export_postman(collection)
    }
}
