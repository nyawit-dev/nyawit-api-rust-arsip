//! Repository: implementasi contract repository domain di atas
//! file YAML lokal (`*.nyawit.yaml`, JSON lama dimigrasi). Satu struct per contract
//! (`YamlCollectionRepository`, `YamlHistoryRepository`,
//! `YamlEnvironmentRepository`, `YamlCookieRepository`,
//! `YamlSettingsRepository`, `YamlOAuthTokenRepository`; alias
//! nama lama `Json*Repository` dipertahankan), semuanya
//! berbagi `Storage` yang sama (folder data yang sama) — setara
//! beberapa kelas repository Kotlin yang berbagi satu database.

pub mod collection_repository;
pub mod cookie_repository;
pub mod environment_repository;
pub mod history_repository;
pub mod oauth_token_repository;
pub mod settings_repository;
pub mod storage;

pub use collection_repository::YamlCollectionRepository;
pub use cookie_repository::YamlCookieRepository;
pub use environment_repository::YamlEnvironmentRepository;
pub use history_repository::YamlHistoryRepository;
pub use oauth_token_repository::{YamlOAuth2TokenRepository, YamlOAuthTokenRepository};
pub use settings_repository::YamlSettingsRepository;
pub use storage::{Storage, StorageError};

// Alias nama lama (era storage JSON) -> implementasi YAML.
pub type JsonCollectionRepository = YamlCollectionRepository;
pub type JsonHistoryRepository = YamlHistoryRepository;
pub type JsonEnvironmentRepository = YamlEnvironmentRepository;
pub type JsonCookieRepository = YamlCookieRepository;
pub type JsonSettingsRepository = YamlSettingsRepository;
pub type JsonOAuthTokenRepository = YamlOAuthTokenRepository;
pub type JsonOAuth2TokenRepository = YamlOAuthTokenRepository;
