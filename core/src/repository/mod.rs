//! Repository: implementasi contract repository domain di atas
//! file JSON lokal. Satu struct per contract
//! (`JsonCollectionRepository`, `JsonHistoryRepository`,
//! `JsonEnvironmentRepository`, `JsonCookieRepository`,
//! `JsonSettingsRepository`, `JsonOAuthTokenRepository`), semuanya
//! berbagi `Storage` yang sama (folder data yang sama) — setara
//! beberapa kelas repository Kotlin yang berbagi satu database.

pub mod collection_repository;
pub mod cookie_repository;
pub mod environment_repository;
pub mod history_repository;
pub mod oauth_token_repository;
pub mod settings_repository;
pub mod storage;

pub use collection_repository::JsonCollectionRepository;
pub use cookie_repository::JsonCookieRepository;
pub use environment_repository::JsonEnvironmentRepository;
pub use history_repository::JsonHistoryRepository;
pub use oauth_token_repository::{JsonOAuth2TokenRepository, JsonOAuthTokenRepository};
pub use settings_repository::JsonSettingsRepository;
pub use storage::{Storage, StorageError};
