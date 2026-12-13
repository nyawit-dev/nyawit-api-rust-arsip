//! DI (dependency injection) manual: composition root CLI.
//!
//! Sama seperti `app/src/di.rs` (lihat peta Kotlin Hilt/Koin ->
//! Rust di sana): binding contract (trait domain) -> implementasi
//! (struct core) ditulis eksplisit di `AppContainer::new`, lalu
//! use case menerima dependensinya lewat `UseCase::new(...)`
//! (constructor injection). Bedanya dengan aplikasi desktop:
//! CLI gagal keras bila folder data tidak bisa dibuka, jadi
//! repository/use case di sini bukan `Option`.

use domain::usecase::{
    ExecuteScriptUseCase, ExportCollectionUseCase, ImportCollectionUseCase,
    ManageCollectionsUseCase, ManageCookiesUseCase, ManageEnvironmentsUseCase,
    ManageHistoryUseCase, ManageSettingsUseCase, RunCollectionUseCase, SendRequestUseCase,
};
use nyawit_core::{
    JsonCollectionRepository, JsonCookieRepository, JsonEnvironmentRepository,
    JsonHistoryRepository, JsonOAuthTokenRepository, JsonSettingsRepository, ReqwestHttpTransport,
    ReqwestSseTransport, RquickJsScriptEngine, ScriptedRunner, Storage, StorageError,
    TonicGrpcTransport, TungsteniteWebSocketTransport,
};

/// Container CLI: semua dependensi yang sudah ter-wiring.
// Sebagian field belum dipakai semua jalur UI/CLI; container
// sengaja mengekspos wiring lengkap agar feature berikutnya
// tinggal mengambilnya (setara binding Hilt yang belum terpakai).
#[allow(dead_code)]
#[derive(Clone)]
pub struct AppContainer {
    pub storage: Storage,
    pub collection_repository: JsonCollectionRepository,
    pub history_repository: JsonHistoryRepository,
    pub environment_repository: JsonEnvironmentRepository,
    pub cookie_repository: JsonCookieRepository,
    pub settings_repository: JsonSettingsRepository,
    pub oauth_token_repository: JsonOAuthTokenRepository,
    pub http_transport: ReqwestHttpTransport,
    pub websocket_transport: TungsteniteWebSocketTransport,
    pub grpc_transport: TonicGrpcTransport,
    pub sse_transport: ReqwestSseTransport,
    pub send_request: SendRequestUseCase<ReqwestHttpTransport>,
    pub script_engine: RquickJsScriptEngine,
    pub execute_script: ExecuteScriptUseCase<RquickJsScriptEngine>,
    pub scripted_runner: ScriptedRunner,
    pub run_collection: RunCollectionUseCase<ReqwestHttpTransport>,
    pub export_collection: ExportCollectionUseCase,
    pub import_collection: ImportCollectionUseCase<JsonCollectionRepository>,
    pub manage_collections: ManageCollectionsUseCase<JsonCollectionRepository>,
    pub manage_environments: ManageEnvironmentsUseCase<JsonEnvironmentRepository>,
    pub manage_history: ManageHistoryUseCase<JsonHistoryRepository>,
    pub manage_cookies: ManageCookiesUseCase<JsonCookieRepository>,
    pub manage_settings: ManageSettingsUseCase<JsonSettingsRepository>,
}

impl AppContainer {
    /// Wiring contract -> implementasi -> use case (setara modul
    /// Hilt `@Module` / modul Koin `module { single { ... } }`).
    pub fn new() -> Result<Self, StorageError> {
        Ok(Self::with_storage(Storage::open_default()?))
    }

    pub fn with_storage(storage: Storage) -> Self {
        // Binding repository: satu Storage bersama, satu struct
        // Json*Repository per contract.
        let collection_repository = JsonCollectionRepository::new(storage.clone());
        let history_repository = JsonHistoryRepository::new(storage.clone());
        let environment_repository = JsonEnvironmentRepository::new(storage.clone());
        let cookie_repository = JsonCookieRepository::new(storage.clone());
        let settings_repository = JsonSettingsRepository::new(storage.clone());
        let oauth_token_repository = JsonOAuthTokenRepository::new(storage.clone());

        // Binding transport (tanpa state).
        let http_transport = ReqwestHttpTransport;
        let websocket_transport = TungsteniteWebSocketTransport;
        let grpc_transport = TonicGrpcTransport;
        let sse_transport = ReqwestSseTransport;

        Self {
            // Constructor injection ke use case.
            send_request: SendRequestUseCase::new(http_transport),
            script_engine: RquickJsScriptEngine::new(),
            execute_script: ExecuteScriptUseCase::new(RquickJsScriptEngine::new()),
            scripted_runner: ScriptedRunner::new(Some(storage.clone())),
            run_collection: RunCollectionUseCase::new(http_transport),
            export_collection: ExportCollectionUseCase::new(),
            import_collection: ImportCollectionUseCase::new(collection_repository.clone()),
            manage_collections: ManageCollectionsUseCase::new(collection_repository.clone()),
            manage_environments: ManageEnvironmentsUseCase::new(environment_repository.clone()),
            manage_history: ManageHistoryUseCase::new(history_repository.clone()),
            manage_cookies: ManageCookiesUseCase::new(cookie_repository.clone()),
            manage_settings: ManageSettingsUseCase::new(settings_repository.clone()),
            storage,
            collection_repository,
            history_repository,
            environment_repository,
            cookie_repository,
            settings_repository,
            oauth_token_repository,
            http_transport,
            websocket_transport,
            grpc_transport,
            sse_transport,
        }
    }
}
