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
    ExecuteScriptUseCase, ManageCollectionsUseCase, ManageCookiesUseCase,
    ManageEnvironmentsUseCase, ManageHistoryUseCase, ManageSettingsUseCase, RunCollectionUseCase,
    SendRequestUseCase,
};
use migration::{ExportCollectionUseCase, ImportCollectionUseCase};
use nyawit_core::{
    ReqwestHttpTransport, ReqwestSseTransport, RquickJsScriptEngine, ScriptedRunner, Storage,
    StorageError, TonicGrpcTransport, TungsteniteWebSocketTransport, YamlCollectionRepository,
    YamlCookieRepository, YamlEnvironmentRepository, YamlHistoryRepository,
    YamlOAuthTokenRepository, YamlSettingsRepository,
};

/// Container CLI: semua dependensi yang sudah ter-wiring.
// Sebagian field belum dipakai semua jalur UI/CLI; container
// sengaja mengekspos wiring lengkap agar feature berikutnya
// tinggal mengambilnya (setara binding Hilt yang belum terpakai).
#[allow(dead_code)]
#[derive(Clone)]
pub struct AppContainer {
    pub storage: Storage,
    pub collection_repository: YamlCollectionRepository,
    pub history_repository: YamlHistoryRepository,
    pub environment_repository: YamlEnvironmentRepository,
    pub cookie_repository: YamlCookieRepository,
    pub settings_repository: YamlSettingsRepository,
    pub oauth_token_repository: YamlOAuthTokenRepository,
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
    pub import_collection:
        ImportCollectionUseCase<YamlCollectionRepository, YamlEnvironmentRepository>,
    pub manage_collections: ManageCollectionsUseCase<YamlCollectionRepository>,
    pub manage_environments: ManageEnvironmentsUseCase<YamlEnvironmentRepository>,
    pub manage_history: ManageHistoryUseCase<YamlHistoryRepository>,
    pub manage_cookies: ManageCookiesUseCase<YamlCookieRepository>,
    pub manage_settings: ManageSettingsUseCase<YamlSettingsRepository>,
}

impl AppContainer {
    /// Wiring contract -> implementasi -> use case (setara modul
    /// Hilt `@Module` / modul Koin `module { single { ... } }`).
    pub fn new() -> Result<Self, StorageError> {
        let data = Storage::open_default()?;
        // `--workspace <nama>` CLI diteruskan lewat env proses
        // ini; tanpa itu workspace aktif registry yang dipakai.
        let storage = match std::env::var("NYAWIT_WORKSPACE") {
            Ok(name) if !name.trim().is_empty() => data.workspace_storage(&name)?.1,
            _ => data.active_workspace_storage()?.1,
        };
        Ok(Self::with_storage(storage))
    }

    pub fn with_storage(storage: Storage) -> Self {
        // Binding repository: satu Storage bersama, satu struct
        // Yaml*Repository per contract.
        let collection_repository = YamlCollectionRepository::new(storage.clone());
        let history_repository = YamlHistoryRepository::new(storage.clone());
        let environment_repository = YamlEnvironmentRepository::new(storage.clone());
        let cookie_repository = YamlCookieRepository::new(storage.clone());
        let settings_repository = YamlSettingsRepository::new(storage.clone());
        let oauth_token_repository = YamlOAuthTokenRepository::new(storage.clone());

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
            import_collection: ImportCollectionUseCase::new(
                collection_repository.clone(),
                environment_repository.clone(),
            ),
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
