//! Penyimpanan lokal (local-first): file JSON di `~/.nyawit-api/`
//! atau folder dari env `NYAWIT_API_HOME`.
//!
//! Pelajaran: error handling file I/O dengan `Result`, dan generics
//! sederhana lewat fungsi bantu `read_json`/`write_json`.

use std::fs;
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::Serialize;

use domain::auth::OAuth2TokenRecord;
use domain::contract::{
    CollectionRepository, CookieRepository, EnvironmentRepository, HistoryRepository,
    OAuth2TokenRepository, RepositoryError, SettingsRepository,
};
use domain::cookies::CookieJar;
use domain::models::{Collection, Environment, HistoryEntry, Settings};

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("gagal akses file: {0}")]
    Io(#[from] std::io::Error),
    #[error("gagal membaca JSON: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct Storage {
    root: PathBuf,
}

impl Storage {
    pub fn open_default() -> Result<Self, StorageError> {
        let root = if let Ok(dir) = std::env::var("NYAWIT_API_HOME") {
            PathBuf::from(dir)
        } else {
            let home = std::env::var("HOME")
                .or_else(|_| std::env::var("USERPROFILE"))
                .unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join(".nyawit-api")
        };
        Self::open(root)
    }

    pub fn open(root: PathBuf) -> Result<Self, StorageError> {
        fs::create_dir_all(root.join("collections"))?;
        fs::create_dir_all(root.join("environments"))?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &PathBuf {
        &self.root
    }

    pub fn save_collection(&self, collection: &Collection) -> Result<(), StorageError> {
        let path = self
            .root
            .join("collections")
            .join(format!("{}.json", slug(&collection.name)));
        write_json(&path, collection)
    }

    pub fn load_collections(&self) -> Result<Vec<Collection>, StorageError> {
        read_json_dir(&self.root.join("collections"))
    }

    pub fn save_environment(&self, env: &Environment) -> Result<(), StorageError> {
        let path = self
            .root
            .join("environments")
            .join(format!("{}.json", slug(&env.name)));
        write_json(&path, env)
    }

    pub fn load_environments(&self) -> Result<Vec<Environment>, StorageError> {
        read_json_dir(&self.root.join("environments"))
    }

    pub fn append_history(&self, entry: HistoryEntry) -> Result<(), StorageError> {
        let mut history = self.load_history()?;
        history.push(entry);
        write_json(&self.root.join("history.json"), &history)
    }

    pub fn load_history(&self) -> Result<Vec<HistoryEntry>, StorageError> {
        let path = self.root.join("history.json");
        if !path.exists() {
            return Ok(Vec::new());
        }
        read_json(&path)
    }

    pub fn clear_history(&self) -> Result<(), StorageError> {
        write_json(&self.root.join("history.json"), &Vec::<HistoryEntry>::new())
    }

    pub fn delete_environment(&self, name: &str) -> Result<(), StorageError> {
        let path = self
            .root
            .join("environments")
            .join(format!("{}.json", slug(name)));
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), StorageError> {
        write_json(&self.root.join("settings.json"), settings)
    }

    pub fn load_settings(&self) -> Result<Settings, StorageError> {
        let path = self.root.join("settings.json");
        if !path.exists() {
            return Ok(Settings::default());
        }
        read_json(&path)
    }

    pub fn load_cookies(&self) -> Result<CookieJar, StorageError> {
        let path = self.root.join("cookies.json");
        if !path.exists() {
            return Ok(CookieJar::default());
        }
        read_json(&path)
    }

    pub fn save_cookies(&self, jar: &CookieJar) -> Result<(), StorageError> {
        write_json(&self.root.join("cookies.json"), jar)
    }

    pub fn load_oauth2_tokens(&self) -> Result<Vec<OAuth2TokenRecord>, StorageError> {
        let path = self.root.join("oauth2-tokens.json");
        if !path.exists() {
            return Ok(Vec::new());
        }
        read_json(&path)
    }

    pub fn save_oauth2_tokens(&self, records: &[OAuth2TokenRecord]) -> Result<(), StorageError> {
        write_json(&self.root.join("oauth2-tokens.json"), &records)
    }

    /// Simpan/ganti satu token `OAuth2` di token store.
    pub fn upsert_oauth2_token(&self, record: OAuth2TokenRecord) -> Result<(), StorageError> {
        let mut records = self.load_oauth2_tokens()?;
        records.retain(|existing| existing.key != record.key);
        records.push(record);
        self.save_oauth2_tokens(&records)
    }
}

impl From<StorageError> for RepositoryError {
    fn from(error: StorageError) -> Self {
        RepositoryError(error.to_string())
    }
}

impl CollectionRepository for Storage {
    fn save_collection(&self, collection: &Collection) -> Result<(), RepositoryError> {
        Storage::save_collection(self, collection).map_err(RepositoryError::from)
    }

    fn load_collections(&self) -> Result<Vec<Collection>, RepositoryError> {
        Storage::load_collections(self).map_err(RepositoryError::from)
    }
}

impl EnvironmentRepository for Storage {
    fn save_environment(&self, env: &Environment) -> Result<(), RepositoryError> {
        Storage::save_environment(self, env).map_err(RepositoryError::from)
    }

    fn load_environments(&self) -> Result<Vec<Environment>, RepositoryError> {
        Storage::load_environments(self).map_err(RepositoryError::from)
    }

    fn delete_environment(&self, name: &str) -> Result<(), RepositoryError> {
        Storage::delete_environment(self, name).map_err(RepositoryError::from)
    }
}

impl HistoryRepository for Storage {
    fn append_history(&self, entry: HistoryEntry) -> Result<(), RepositoryError> {
        Storage::append_history(self, entry).map_err(RepositoryError::from)
    }

    fn load_history(&self) -> Result<Vec<HistoryEntry>, RepositoryError> {
        Storage::load_history(self).map_err(RepositoryError::from)
    }

    fn clear_history(&self) -> Result<(), RepositoryError> {
        Storage::clear_history(self).map_err(RepositoryError::from)
    }
}

impl SettingsRepository for Storage {
    fn save_settings(&self, settings: &Settings) -> Result<(), RepositoryError> {
        Storage::save_settings(self, settings).map_err(RepositoryError::from)
    }

    fn load_settings(&self) -> Result<Settings, RepositoryError> {
        Storage::load_settings(self).map_err(RepositoryError::from)
    }
}

fn slug(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

fn write_json<T: Serialize>(path: &PathBuf, value: &T) -> Result<(), StorageError> {
    let text = serde_json::to_string_pretty(value)?;
    fs::write(path, text)?;
    Ok(())
}

fn read_json<T: DeserializeOwned>(path: &PathBuf) -> Result<T, StorageError> {
    let text = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn read_json_dir<T: DeserializeOwned>(dir: &PathBuf) -> Result<Vec<T>, StorageError> {
    let mut items = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            items.push(read_json(&path)?);
        }
    }
    Ok(items)
}

impl CookieRepository for Storage {
    fn load_cookies(&self) -> Result<CookieJar, RepositoryError> {
        Storage::load_cookies(self).map_err(RepositoryError::from)
    }

    fn save_cookies(&self, jar: &CookieJar) -> Result<(), RepositoryError> {
        Storage::save_cookies(self, jar).map_err(RepositoryError::from)
    }
}

impl OAuth2TokenRepository for Storage {
    fn load_oauth2_tokens(&self) -> Result<Vec<OAuth2TokenRecord>, RepositoryError> {
        Storage::load_oauth2_tokens(self).map_err(RepositoryError::from)
    }

    fn save_oauth2_tokens(&self, records: &[OAuth2TokenRecord]) -> Result<(), RepositoryError> {
        Storage::save_oauth2_tokens(self, records).map_err(RepositoryError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::models::{ApiRequest, Method};

    #[test]
    fn simpan_dan_muat_collection() {
        let dir = std::env::temp_dir().join(format!("nyawit-test-{}", std::process::id()));
        let storage = Storage::open(dir.clone()).expect("buka storage");
        let collection = Collection {
            name: "Contoh API".to_string(),
            auth: domain::models::Auth::None,
            requests: vec![ApiRequest::new("ambil", Method::Get, "https://example.com")],
            ..Collection::default()
        };
        storage.save_collection(&collection).expect("simpan");
        let loaded = storage.load_collections().expect("muat");
        assert_eq!(loaded, vec![collection]);
        let _ = fs::remove_dir_all(dir);
    }
}
