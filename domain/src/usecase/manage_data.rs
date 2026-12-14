//! Use case pengelolaan data lokal lewat contract repository:
//! collection, environment, history, settings. Masing-masing
//! struct dengan repository diinjeksi di `new()` (constructor
//! injection ala Kotlin) dan operasi bernama jelas.

use crate::contract::{
    CollectionRepository, EnvironmentRepository, HistoryRepository, RepositoryError,
    SettingsRepository,
};
use crate::model::models::{
    ApiRequest, ApiResponse, Collection, Environment, HistoryEntry, Settings,
};

#[derive(Debug, Clone)]
pub struct ManageCollectionsUseCase<R: CollectionRepository> {
    collections: R,
}

impl<R: CollectionRepository> ManageCollectionsUseCase<R> {
    pub fn new(collections: R) -> Self {
        Self { collections }
    }

    pub fn execute_list(&self) -> Result<Vec<Collection>, RepositoryError> {
        self.collections.load_collections()
    }

    pub fn execute_save(&self, collection: &Collection) -> Result<(), RepositoryError> {
        self.collections.save_collection(collection)
    }
}

#[derive(Debug, Clone)]
pub struct ManageEnvironmentsUseCase<R: EnvironmentRepository> {
    environments: R,
}

impl<R: EnvironmentRepository> ManageEnvironmentsUseCase<R> {
    pub fn new(environments: R) -> Self {
        Self { environments }
    }

    pub fn execute_list(&self) -> Result<Vec<Environment>, RepositoryError> {
        self.environments.load_environments()
    }

    pub fn execute_save(&self, env: &Environment) -> Result<(), RepositoryError> {
        self.environments.save_environment(env)
    }

    pub fn execute_delete(&self, name: &str) -> Result<(), RepositoryError> {
        self.environments.delete_environment(name)
    }
}

#[derive(Debug, Clone)]
pub struct ManageHistoryUseCase<R: HistoryRepository> {
    history: R,
}

impl<R: HistoryRepository> ManageHistoryUseCase<R> {
    pub fn new(history: R) -> Self {
        Self { history }
    }

    pub fn execute_list(&self) -> Result<Vec<HistoryEntry>, RepositoryError> {
        self.history.load_history()
    }

    pub fn execute_clear(&self) -> Result<(), RepositoryError> {
        self.history.clear_history()
    }

    /// Catat satu pengiriman ke riwayat beserta response penuhnya
    /// (body dibatasi saat entri dibuat + di-prune storage); `at`
    /// dari pemanggil (infrastruktur yang membaca jam, domain tidak).
    pub fn execute_record(
        &self,
        at: String,
        request: ApiRequest,
        response: &ApiResponse,
    ) -> Result<(), RepositoryError> {
        self.history
            .append_history(HistoryEntry::new(at, request, response))
    }
}

#[derive(Debug, Clone)]
pub struct ManageSettingsUseCase<R: SettingsRepository> {
    settings: R,
}

impl<R: SettingsRepository> ManageSettingsUseCase<R> {
    pub fn new(settings: R) -> Self {
        Self { settings }
    }

    pub fn execute_load(&self) -> Result<Settings, RepositoryError> {
        self.settings.load_settings()
    }

    pub fn execute_save(&self, settings: &Settings) -> Result<(), RepositoryError> {
        self.settings.save_settings(settings)
    }
}
