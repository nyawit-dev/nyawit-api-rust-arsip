//! DI (dependency injection) manual: composition root aplikasi.
//!
//! Peta pola Kotlin -> Rust untuk belajar:
//!
//! | Kotlin (Hilt/Koin)              | Rust di sini                              |
//! |---------------------------------|-------------------------------------------|
//! | `interface CollectionRepository`| `trait CollectionRepository` (domain/contract) |
//! | `class Json...Repository : ...` | `struct Json...Repository` + `impl ... for ...` (core/repository) |
//! | `@Binds` / `single<...>()`      | baris wiring eksplisit di `AppContainer::new` di bawah |
//! | `@Inject constructor(repo)`     | `UseCase::new(repo)` (constructor injection) |
//! | `class SendRequestUseCase`      | `struct SendRequestUseCase<T: HttpTransport>` |
//! | `suspend operator fun invoke()` | `async fn execute()`                      |
//! | `@Singleton`                    | satu `AppContainer` dibuat sekali di shell, di-`clone` seperlunya (struct-nya murah: handle folder + unit struct) |
//!
//! Rust tidak punya container DI runtime/reflection seperti
//! Hilt/Koin; binding interface->implementasi adalah tipe konkret
//! yang diisi ke parameter generik use case. Keuntungannya:
//! wiring salah = error compile, bukan crash runtime. Di sinilah
//! satu-satunya tempat yang tahu pasangan contract->implementasi;
//! feature/UI hanya menerima use case/repository jadi.

use domain::usecase::{
    ExecuteScriptUseCase, ExportCollectionUseCase, ImportCollectionUseCase,
    ManageCollectionsUseCase, ManageCookiesUseCase, ManageEnvironmentsUseCase,
    ManageHistoryUseCase, ManageSettingsUseCase, RunCollectionUseCase, SendRequestUseCase,
};
use nyawit_core::{
    JsonCollectionRepository, JsonCookieRepository, JsonEnvironmentRepository,
    JsonHistoryRepository, JsonOAuthTokenRepository, JsonSettingsRepository, ReqwestHttpTransport,
    ReqwestSseTransport, RquickJsScriptEngine, ScriptedRunner, Storage, TonicGrpcTransport,
    TungsteniteWebSocketTransport,
};

/// Container aplikasi desktop: semua dependensi yang sudah
/// ter-wiring. `storage`/`*_repository`/use case berbasis data
/// `Option` karena folder data bisa gagal dibuka (perilaku lama:
/// aplikasi tetap jalan tanpa persistensi).
// Sebagian field belum dipakai semua jalur UI/CLI; container
// sengaja mengekspos wiring lengkap agar feature berikutnya
// tinggal mengambilnya (setara binding Hilt yang belum terpakai).
#[allow(dead_code)]
#[derive(Clone)]
pub struct AppContainer {
    pub storage: Option<Storage>,
    pub collection_repository: Option<JsonCollectionRepository>,
    pub history_repository: Option<JsonHistoryRepository>,
    pub environment_repository: Option<JsonEnvironmentRepository>,
    pub cookie_repository: Option<JsonCookieRepository>,
    pub settings_repository: Option<JsonSettingsRepository>,
    pub oauth_token_repository: Option<JsonOAuthTokenRepository>,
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
    pub import_collection: Option<ImportCollectionUseCase<JsonCollectionRepository>>,
    pub manage_collections: Option<ManageCollectionsUseCase<JsonCollectionRepository>>,
    pub manage_environments: Option<ManageEnvironmentsUseCase<JsonEnvironmentRepository>>,
    pub manage_history: Option<ManageHistoryUseCase<JsonHistoryRepository>>,
    pub manage_cookies: Option<ManageCookiesUseCase<JsonCookieRepository>>,
    pub manage_settings: Option<ManageSettingsUseCase<JsonSettingsRepository>>,
}

impl AppContainer {
    /// Wiring contract -> implementasi -> use case (setara modul
    /// Hilt `@Module` / modul Koin `module { single { ... } }`).
    pub fn new() -> Self {
        let storage = Storage::open_default().ok();
        Self::with_storage(storage)
    }

    pub fn with_storage(storage: Option<Storage>) -> Self {
        // Binding repository: satu Storage bersama, satu struct
        // Json*Repository per contract.
        let collection_repository = storage.clone().map(JsonCollectionRepository::new);
        let history_repository = storage.clone().map(JsonHistoryRepository::new);
        let environment_repository = storage.clone().map(JsonEnvironmentRepository::new);
        let cookie_repository = storage.clone().map(JsonCookieRepository::new);
        let settings_repository = storage.clone().map(JsonSettingsRepository::new);
        let oauth_token_repository = storage.clone().map(JsonOAuthTokenRepository::new);

        // Binding transport (tanpa state, selalu tersedia).
        let http_transport = ReqwestHttpTransport;
        let websocket_transport = TungsteniteWebSocketTransport;
        let grpc_transport = TonicGrpcTransport;
        let sse_transport = ReqwestSseTransport;

        Self {
            // Constructor injection: use case menerima contract
            // (repository/transport) yang sudah ter-binding.
            send_request: SendRequestUseCase::new(http_transport),
            script_engine: RquickJsScriptEngine::new(),
            execute_script: ExecuteScriptUseCase::new(RquickJsScriptEngine::new()),
            scripted_runner: ScriptedRunner::new(storage.clone()),
            run_collection: RunCollectionUseCase::new(http_transport),
            export_collection: ExportCollectionUseCase::new(),
            import_collection: collection_repository
                .clone()
                .map(ImportCollectionUseCase::new),
            manage_collections: collection_repository
                .clone()
                .map(ManageCollectionsUseCase::new),
            manage_environments: environment_repository
                .clone()
                .map(ManageEnvironmentsUseCase::new),
            manage_history: history_repository.clone().map(ManageHistoryUseCase::new),
            manage_cookies: cookie_repository.clone().map(ManageCookiesUseCase::new),
            manage_settings: settings_repository.clone().map(ManageSettingsUseCase::new),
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

impl Default for AppContainer {
    fn default() -> Self {
        Self::new()
    }
}
