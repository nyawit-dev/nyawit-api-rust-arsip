//! `ImportCollectionUseCase` / `ExportCollectionUseCase`:
//! konverter format di crate ini, import opsional menyimpan
//! lewat contract repository domain yang diinjeksi
//! (constructor injection, pola yang sama seperti use case
//! domain). Use case ini tinggal di `pkg/migration`, bukan
//! domain, karena domain tidak boleh bergantung konverter.

use std::path::Path;

use domain::contract::{CollectionRepository, EnvironmentRepository, RepositoryError};
use domain::models::Collection;

use crate::{ExportFormat, ImportedCollection};

#[derive(Debug, Clone)]
pub struct ImportCollectionUseCase<R: CollectionRepository, E: EnvironmentRepository> {
    collections: R,
    environments: E,
}

impl<R: CollectionRepository, E: EnvironmentRepository> ImportCollectionUseCase<R, E> {
    pub fn new(collections: R, environments: E) -> Self {
        Self {
            collections,
            environments,
        }
    }

    /// Parse teks saja (auto-detect format), tanpa menyimpan.
    pub fn execute(&self, text: &str) -> Result<ImportedCollection, String> {
        crate::import_text(text, None)
    }

    /// Parse path saja (folder Bruno / file apa pun), tanpa menyimpan.
    pub fn execute_path(&self, path: &Path) -> Result<ImportedCollection, String> {
        crate::import_path(path)
    }

    /// Simpan hasil import: collection (bila ada request) +
    /// semua environment yang ikut terbawa.
    pub fn execute_save(&self, imported: &ImportedCollection) -> Result<(), String> {
        if !imported.collection.requests.is_empty() {
            self.collections
                .save_collection(&imported.collection)
                .map_err(|e: RepositoryError| e.to_string())?;
        }
        for env in &imported.environments {
            self.environments
                .save_environment(env)
                .map_err(|e: RepositoryError| e.to_string())?;
        }
        Ok(())
    }

    /// Parse teks lalu simpan ke repository yang diinjeksi.
    pub fn execute_and_save(&self, text: &str) -> Result<ImportedCollection, String> {
        let imported = self.execute(text)?;
        self.execute_save(&imported)?;
        Ok(imported)
    }

    /// Parse path lalu simpan ke repository yang diinjeksi.
    pub fn execute_path_and_save(&self, path: &Path) -> Result<ImportedCollection, String> {
        let imported = self.execute_path(path)?;
        self.execute_save(&imported)?;
        Ok(imported)
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct ExportCollectionUseCase;

impl ExportCollectionUseCase {
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    pub fn execute(&self, collection: &Collection, format: ExportFormat) -> Result<String, String> {
        crate::export_collection(collection, format)
    }
}
