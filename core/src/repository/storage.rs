//! Penyimpanan lokal (local-first) YAML di `~/.nyawit-api/` atau
//! folder dari env `NYAWIT_API_HOME` (keputusan pengguna
//! 2026-12-14, batch migrasi+YAML v0.8.0):
//!
//! - collection: `collections/<slug>.nyawit.yaml`
//! - environment: `environments/<slug>.nyawit-env.yaml`
//! - data aplikasi: `settings.yaml`, `history.yaml`,
//!   `cookies.yaml`, `oauth2-tokens.yaml`
//!
//! File JSON lama (`collections/<slug>.json`, `settings.json`,
//! dst) tetap dibaca (baca-mundur kompatibel) dan dimigrasi:
//! saat dimuat atau disimpan, isinya ditulis sebagai YAML lalu
//! file JSON lama dihapus. Serialisasi YAML lewat `pkg/migration`
//! (`migration::yaml`), modelnya tetap model domain.
//!
//! Pelajaran: error handling file I/O dengan `Result`, dan
//! generics sederhana lewat fungsi bantu `read_yaml`/`write_yaml`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;

use domain::auth::OAuth2TokenRecord;
use domain::contract::{
    CollectionRepository, CookieRepository, EnvironmentRepository, HistoryRepository,
    OAuth2TokenRepository, RepositoryError, SettingsRepository,
};
use domain::cookies::CookieJar;
use domain::mock::MockServerConfig;
use domain::models::{Collection, EnvScope, Environment, HistoryEntry, Settings};
use domain::workspace::{Workspace, WorkspaceRegistry};
use domain::SessionState;

/// Batas entri history yang disimpan (terbaru menang). Sejak
/// entri menyimpan response penuh, batasnya 200 entri dengan body
/// per entri dibatasi `domain::HISTORY_RESPONSE_BODY_MAX_BYTES`
/// (64 KiB): `history.yaml` terburuk ~13 MiB dan append menulis
/// ulang file itu, jadi kedua batas menjaga biayanya tetap wajar.
pub const MAX_HISTORY_ENTRIES: usize = 200;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("gagal akses file: {0}")]
    Io(#[from] std::io::Error),
    #[error("gagal membaca/menulis YAML: {0}")]
    Yaml(String),
}

impl From<String> for StorageError {
    fn from(message: String) -> Self {
        StorageError::Yaml(message)
    }
}

#[derive(Debug, Clone)]
pub struct Storage {
    /// Folder workspace aktif (collections/environments/session).
    root: PathBuf,
    /// Folder data akar (settings/history/cookies/
    /// `workspaces.yaml` + environment global); sama dengan
    /// `root` untuk workspace bawaan.
    data_root: PathBuf,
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
        Ok(Self {
            data_root: root.clone(),
            root,
        })
    }

    /// Storage untuk satu workspace di bawah folder data akar.
    pub fn open_workspace(data_root: PathBuf, workspace: &Workspace) -> Result<Self, StorageError> {
        let root = if workspace.dir.is_empty() {
            data_root.clone()
        } else {
            data_root.join(&workspace.dir)
        };
        fs::create_dir_all(root.join("collections"))?;
        fs::create_dir_all(root.join("environments"))?;
        Ok(Self { root, data_root })
    }

    pub fn root(&self) -> &PathBuf {
        &self.root
    }

    pub fn data_root(&self) -> &PathBuf {
        &self.data_root
    }

    fn data_storage(&self) -> Result<Storage, StorageError> {
        Storage::open(self.data_root.clone())
    }

    /// Muat registry workspace (`workspaces.yaml` di folder
    /// data); workspace bawaan dibuat dari data lama bila belum
    /// ada, cache daftar collection/environment disinkronkan.
    pub fn load_registry(&self) -> Result<WorkspaceRegistry, StorageError> {
        let data = self.data_storage()?;
        let mut registry: WorkspaceRegistry = data.load_app_file(
            "workspaces.yaml",
            "workspaces.json",
            WorkspaceRegistry::default(),
        )?;
        let collections: Vec<String> = data
            .load_collections()?
            .into_iter()
            .map(|collection| collection.name)
            .collect();
        let environments: Vec<String> = data
            .load_environments_local()?
            .into_iter()
            .filter(|env| env.scope == EnvScope::Workspace)
            .map(|env| env.name)
            .collect();
        registry.ensure_default(&collections, &environments);
        let names: Vec<String> = registry
            .workspaces
            .iter()
            .map(|workspace| workspace.name.clone())
            .collect();
        for name in names {
            let workspace = registry.get(&name).expect("nama dari registry").clone();
            if let Ok(storage) = Storage::open_workspace(self.data_root.clone(), &workspace) {
                let collections: Vec<String> = storage
                    .load_collections()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|collection| collection.name)
                    .collect();
                let environments: Vec<String> = storage
                    .load_environments_local()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|env| env.scope == EnvScope::Workspace)
                    .map(|env| env.name)
                    .collect();
                registry.sync_lists(&name, &collections, &environments);
            }
        }
        data.save_registry(&registry)?;
        Ok(registry)
    }

    pub fn save_registry(&self, registry: &WorkspaceRegistry) -> Result<(), StorageError> {
        write_yaml(&self.data_root.join("workspaces.yaml"), registry)
    }

    /// Storage workspace bernama; error bila tidak ada.
    pub fn workspace_storage(
        &self,
        name: &str,
    ) -> Result<(WorkspaceRegistry, Storage), StorageError> {
        let registry = self.load_registry()?;
        let workspace = registry
            .get(name)
            .cloned()
            .ok_or_else(|| StorageError::Yaml(format!("workspace {name} tidak ditemukan")))?;
        let storage = Storage::open_workspace(self.data_root.clone(), &workspace)?;
        Ok((registry, storage))
    }

    /// Storage workspace aktif menurut registry.
    pub fn active_workspace_storage(&self) -> Result<(WorkspaceRegistry, Storage), StorageError> {
        let registry = self.load_registry()?;
        let workspace = registry.active_workspace().clone();
        let storage = Storage::open_workspace(self.data_root.clone(), &workspace)?;
        Ok((registry, storage))
    }

    /// Pindahkan collection dari workspace ini ke workspace
    /// tujuan (file dipindah, registry diperbarui pemanggil).
    pub fn move_collection_to(
        &self,
        name: &str,
        target: &Storage,
    ) -> Result<Collection, StorageError> {
        let collection = self
            .load_collections()?
            .into_iter()
            .find(|collection| collection.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| {
                StorageError::Yaml(format!(
                    "collection {name} tidak ditemukan di workspace ini"
                ))
            })?;
        if target
            .load_collections()?
            .iter()
            .any(|existing| existing.name.eq_ignore_ascii_case(&collection.name))
        {
            return Err(StorageError::Yaml(format!(
                "collection {} sudah ada di workspace tujuan",
                collection.name
            )));
        }
        target.save_collection(&collection)?;
        self.delete_collection(&collection.name)?;
        Ok(collection)
    }

    fn collection_path(&self, name: &str) -> PathBuf {
        self.root
            .join("collections")
            .join(format!("{}.nyawit.yaml", slug(name)))
    }

    fn environment_path(&self, name: &str) -> PathBuf {
        self.root
            .join("environments")
            .join(format!("{}.nyawit-env.yaml", slug(name)))
    }

    pub fn save_collection(&self, collection: &Collection) -> Result<(), StorageError> {
        write_yaml(&self.collection_path(&collection.name), collection)?;
        remove_legacy(
            &self
                .root
                .join("collections")
                .join(format!("{}.json", slug(&collection.name))),
        );
        Ok(())
    }

    pub fn load_collections(&self) -> Result<Vec<Collection>, StorageError> {
        let dir = self.root.join("collections");
        let loaded = read_dir_migrating::<Collection>(&dir, ".nyawit.yaml", |collection| {
            self.collection_path(&collection.name)
        })?;
        Ok(loaded)
    }

    pub fn delete_collection(&self, name: &str) -> Result<(), StorageError> {
        for path in [
            self.collection_path(name),
            self.root
                .join("collections")
                .join(format!("{}.json", slug(name))),
        ] {
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    /// Sesi GUI (tab/recent/runner config) di `session.yaml`.
    pub fn save_session(&self, session: &SessionState) -> Result<(), StorageError> {
        write_yaml(&self.root.join("session.yaml"), session)
    }

    pub fn load_session(&self) -> Result<SessionState, StorageError> {
        self.load_app_file("session.yaml", "session.json", SessionState::default())
    }

    /// Path file `.env` di folder data (dotenv watcher).
    pub fn dotenv_path(&self) -> PathBuf {
        self.root.join(".env")
    }

    pub fn collections_dir(&self) -> PathBuf {
        self.root.join("collections")
    }

    pub fn save_environment(&self, env: &Environment) -> Result<(), StorageError> {
        // Environment global tinggal di folder data akar agar
        // tersedia di semua workspace.
        if env.scope == EnvScope::Global && self.root != self.data_root {
            return self.data_storage()?.save_environment(env);
        }
        write_yaml(&self.environment_path(&env.name), env)?;
        remove_legacy(
            &self
                .root
                .join("environments")
                .join(format!("{}.json", slug(&env.name))),
        );
        Ok(())
    }

    fn load_environments_local(&self) -> Result<Vec<Environment>, StorageError> {
        let dir = self.root.join("environments");
        read_dir_migrating::<Environment>(&dir, ".nyawit-env.yaml", |env| {
            self.environment_path(&env.name)
        })
    }

    /// Environment workspace ini + environment global folder
    /// data (workspace menang bila nama sama).
    pub fn load_environments(&self) -> Result<Vec<Environment>, StorageError> {
        let mut envs = self.load_environments_local()?;
        if self.root != self.data_root {
            for env in self.data_storage()?.load_environments_local()? {
                if env.scope == EnvScope::Global
                    && !envs.iter().any(|existing| existing.name == env.name)
                {
                    envs.push(env);
                }
            }
        }
        Ok(envs)
    }

    pub fn delete_environment(&self, name: &str) -> Result<(), StorageError> {
        // Hapus juga salinan global di folder data bila ada.
        if self.root != self.data_root {
            let _ = self.data_storage()?.delete_environment(name);
        }
        for path in [
            self.environment_path(name),
            self.root
                .join("environments")
                .join(format!("{}.json", slug(name))),
        ] {
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    pub fn append_history(&self, entry: HistoryEntry) -> Result<(), StorageError> {
        let mut history = self.load_history()?;
        history.push(entry);
        // Prune ke entri terbaru + batasi body response tiap entri
        // (entri literal/lama yang belum dibatasi ikut dirapikan):
        // append menulis ulang history.yaml, jadi tanpa batas biaya
        // tiap kiriman tumbuh tanpa henti.
        if history.len() > MAX_HISTORY_ENTRIES {
            history.drain(..history.len() - MAX_HISTORY_ENTRIES);
        }
        for entry in &mut history {
            entry.cap_response_body(domain::HISTORY_RESPONSE_BODY_MAX_BYTES);
        }
        write_yaml(&self.data_root.join("history.yaml"), &history)?;
        remove_legacy(&self.data_root.join("history.json"));
        Ok(())
    }

    pub fn load_history(&self) -> Result<Vec<HistoryEntry>, StorageError> {
        self.load_data_file("history.yaml", "history.json", Vec::new())
    }

    pub fn clear_history(&self) -> Result<(), StorageError> {
        write_yaml(
            &self.data_root.join("history.yaml"),
            &Vec::<HistoryEntry>::new(),
        )?;
        remove_legacy(&self.data_root.join("history.json"));
        Ok(())
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), StorageError> {
        write_yaml(&self.data_root.join("settings.yaml"), settings)?;
        remove_legacy(&self.data_root.join("settings.json"));
        Ok(())
    }

    pub fn load_settings(&self) -> Result<Settings, StorageError> {
        self.load_data_file("settings.yaml", "settings.json", Settings::default())
    }

    pub fn load_cookies(&self) -> Result<CookieJar, StorageError> {
        self.load_data_file("cookies.yaml", "cookies.json", CookieJar::default())
    }

    pub fn save_cookies(&self, jar: &CookieJar) -> Result<(), StorageError> {
        write_yaml(&self.data_root.join("cookies.yaml"), jar)?;
        remove_legacy(&self.data_root.join("cookies.json"));
        Ok(())
    }

    pub fn load_oauth2_tokens(&self) -> Result<Vec<OAuth2TokenRecord>, StorageError> {
        self.load_data_file("oauth2-tokens.yaml", "oauth2-tokens.json", Vec::new())
    }

    pub fn save_oauth2_tokens(&self, records: &[OAuth2TokenRecord]) -> Result<(), StorageError> {
        write_yaml(&self.data_root.join("oauth2-tokens.yaml"), &records)?;
        remove_legacy(&self.data_root.join("oauth2-tokens.json"));
        Ok(())
    }

    /// Simpan/ganti satu token `OAuth2` di token store.
    pub fn upsert_oauth2_token(&self, record: OAuth2TokenRecord) -> Result<(), StorageError> {
        let mut records = self.load_oauth2_tokens()?;
        records.retain(|existing| existing.key != record.key);
        records.push(record);
        self.save_oauth2_tokens(&records)
    }

    /// Konfigurasi mock server tersimpan di `mocks.yaml`.
    pub fn save_mocks(&self, mocks: &[MockServerConfig]) -> Result<(), StorageError> {
        write_yaml(&self.root.join("mocks.yaml"), &mocks)
    }

    pub fn load_mocks(&self) -> Result<Vec<MockServerConfig>, StorageError> {
        self.load_app_file("mocks.yaml", "mocks.json", Vec::new())
    }

    /// Folder cache/exports yang boleh dibersihkan dari
    /// Preferences > Cache (bukan collection/settings).
    pub fn cache_dirs(&self) -> Vec<PathBuf> {
        vec![self.data_root.join("cache"), self.root.join("exports")]
    }

    /// Ukuran total cache+exports dalam byte.
    pub fn cache_size_bytes(&self) -> u64 {
        self.cache_dirs().iter().map(|dir| dir_size(dir)).sum()
    }

    /// Hapus isi cache+exports; mengembalikan byte yang bebas.
    pub fn clear_cache(&self) -> Result<u64, StorageError> {
        let before = self.cache_size_bytes();
        for dir in self.cache_dirs() {
            if dir.exists() {
                fs::remove_dir_all(&dir)?;
            }
            fs::create_dir_all(&dir)?;
        }
        Ok(before)
    }

    /// Muat file data aplikasi: YAML bila ada; JSON lama bila
    /// hanya itu yang ada (lalu migrasi ke YAML + hapus JSON);
    /// nilai default bila keduanya tidak ada.
    fn load_data_file<T>(
        &self,
        yaml_name: &str,
        json_name: &str,
        default: T,
    ) -> Result<T, StorageError>
    where
        T: Serialize + DeserializeOwned,
    {
        Self::load_app_file_at(&self.data_root.clone(), yaml_name, json_name, default)
    }

    fn load_app_file<T>(
        &self,
        yaml_name: &str,
        json_name: &str,
        default: T,
    ) -> Result<T, StorageError>
    where
        T: Serialize + DeserializeOwned,
    {
        Self::load_app_file_at(&self.root.clone(), yaml_name, json_name, default)
    }

    fn load_app_file_at<T>(
        base: &Path,
        yaml_name: &str,
        json_name: &str,
        default: T,
    ) -> Result<T, StorageError>
    where
        T: Serialize + DeserializeOwned,
    {
        let yaml_path = base.join(yaml_name);
        if yaml_path.exists() {
            return read_yaml(&yaml_path);
        }
        let json_path = base.join(json_name);
        if json_path.exists() {
            let value: T = read_yaml(&json_path)?;
            // Migrasi saat muat; gagal tulis tidak menggagalkan baca.
            if write_yaml(&yaml_path, &value).is_ok() {
                remove_legacy(&json_path);
            }
            return Ok(value);
        }
        Ok(default)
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

fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                dir_size(&path)
            } else {
                entry.metadata().map_or(0, |meta| meta.len())
            }
        })
        .sum()
}

fn slug(name: &str) -> String {
    domain::encoding::slugify(name)
}

fn write_yaml<T: Serialize>(path: &Path, value: &T) -> Result<(), StorageError> {
    let text = migration::yaml::to_yaml(value)?;
    fs::write(path, text)?;
    Ok(())
}

/// Baca YAML, atau JSON lama (isi file lama adalah JSON).
fn read_yaml<T: DeserializeOwned>(path: &Path) -> Result<T, StorageError> {
    let text = fs::read_to_string(path)?;
    Ok(migration::yaml::from_yaml_or_json(&text)?)
}

fn remove_legacy(path: &Path) {
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

/// Baca semua entri folder: `*.nyawit.yaml`/`*.nyawit-env.yaml`
/// (juga `.yaml`/`.yml` polos) dan JSON lama. Entri JSON lama
/// dimigrasi ke nama YAML kanonis lalu file JSON dihapus; bila
/// YAML dan JSON untuk slug yang sama sama-sama ada, YAML menang.
fn read_dir_migrating<T>(
    dir: &Path,
    canonical_suffix: &str,
    canonical_path: impl Fn(&T) -> PathBuf,
) -> Result<Vec<T>, StorageError>
where
    T: Serialize + DeserializeOwned,
{
    let mut yaml_files: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut json_files: BTreeMap<String, PathBuf> = BTreeMap::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if let Some(stem) = file_name.strip_suffix(canonical_suffix) {
            yaml_files.insert(stem.to_string(), path);
        } else if let Some(stem) = file_name
            .strip_suffix(".yaml")
            .or_else(|| file_name.strip_suffix(".yml"))
        {
            yaml_files.entry(stem.to_string()).or_insert(path);
        } else if let Some(stem) = file_name.strip_suffix(".json") {
            json_files.insert(stem.to_string(), path);
        }
    }
    let mut items = Vec::new();
    for (stem, path) in &yaml_files {
        items.push(read_yaml::<T>(path)?);
        if let Some(legacy) = json_files.get(stem) {
            remove_legacy(legacy);
        }
    }
    for (stem, path) in &json_files {
        if yaml_files.contains_key(stem) {
            continue;
        }
        let value: T = read_yaml(path)?;
        // Migrasi saat muat; gagal tulis tidak menggagalkan baca.
        if write_yaml(&canonical_path(&value), &value).is_ok() {
            remove_legacy(path);
        }
        items.push(value);
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::models::ThemeStyle;
    use domain::models::{ApiRequest, Method};

    fn temp_storage(tag: &str) -> (Storage, PathBuf) {
        let dir = std::env::temp_dir().join(format!("nyawit-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let storage = Storage::open(dir.clone()).expect("buka storage");
        (storage, dir)
    }

    #[test]
    fn simpan_dan_muat_collection_yaml() {
        let (storage, dir) = temp_storage("yaml");
        let collection = Collection {
            name: "Contoh API".to_string(),
            auth: domain::models::Auth::None,
            requests: vec![ApiRequest::new("ambil", Method::Get, "https://example.com")],
            ..Collection::default()
        };
        storage.save_collection(&collection).expect("simpan");
        assert!(dir.join("collections/contoh-api.nyawit.yaml").exists());
        assert!(!dir.join("collections/contoh-api.json").exists());
        let loaded = storage.load_collections().expect("muat");
        assert_eq!(loaded, vec![collection]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn json_lama_dimigrasi_ke_yaml_saat_muat() {
        let (storage, dir) = temp_storage("migrasi");
        let collection = Collection {
            name: "Lama".to_string(),
            requests: vec![ApiRequest::new("ambil", Method::Get, "https://example.com")],
            ..Collection::default()
        };
        fs::write(
            dir.join("collections/lama.json"),
            serde_json::to_string_pretty(&collection).expect("json lama"),
        )
        .expect("tulis json lama");
        let mut env = Environment::new("lokal");
        env.variables
            .insert("baseUrl".to_string(), "http://localhost".to_string());
        fs::write(
            dir.join("environments/lokal.json"),
            serde_json::to_string_pretty(&env).expect("env json lama"),
        )
        .expect("tulis env lama");
        fs::write(
            dir.join("settings.json"),
            serde_json::to_string_pretty(&Settings::default()).expect("settings lama"),
        )
        .expect("tulis settings lama");

        assert_eq!(storage.load_collections().expect("muat"), vec![collection]);
        assert!(dir.join("collections/lama.nyawit.yaml").exists());
        assert!(!dir.join("collections/lama.json").exists());

        assert_eq!(storage.load_environments().expect("env"), vec![env]);
        assert!(dir.join("environments/lokal.nyawit-env.yaml").exists());
        assert!(!dir.join("environments/lokal.json").exists());

        storage.load_settings().expect("settings");
        assert!(dir.join("settings.yaml").exists());
        assert!(!dir.join("settings.json").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn workspace_registry_env_global_dan_pindah_collection() {
        let (storage, dir) = temp_storage("workspace");
        let collection = Collection {
            name: "API Pindah".to_string(),
            ..Collection::default()
        };
        storage.save_collection(&collection).expect("simpan");
        let mut global_env = Environment::new("global-env");
        global_env.scope = EnvScope::Global;
        storage.save_environment(&global_env).expect("env global");

        let mut registry = storage.load_registry().expect("registry");
        assert!(dir.join("workspaces.yaml").exists());
        assert_eq!(registry.active, domain::DEFAULT_WORKSPACE);
        registry.create("Tim B").expect("buat workspace");
        storage.save_registry(&registry).expect("simpan registry");

        let (_, tim_b) = storage.workspace_storage("Tim B").expect("storage Tim B");
        assert!(dir.join("workspaces/tim-b/collections").is_dir());
        // Env global terlihat dari workspace lain, collection belum.
        assert!(tim_b
            .load_environments()
            .expect("env gabungan")
            .iter()
            .any(|env| env.name == "global-env"));
        assert_eq!(tim_b.load_collections().expect("kosong").len(), 0);

        let moved = storage
            .move_collection_to("API Pindah", &tim_b)
            .expect("pindah collection");
        assert_eq!(moved.name, "API Pindah");
        assert_eq!(storage.load_collections().expect("asal kosong").len(), 0);
        assert_eq!(tim_b.load_collections().expect("tujuan").len(), 1);
        assert!(dir
            .join("workspaces/tim-b/collections/api-pindah.nyawit.yaml")
            .exists());

        // Settings dari workspace mana pun tetap di folder data.
        tim_b.save_settings(&Settings::default()).expect("settings");
        assert!(dir.join("settings.yaml").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn history_settings_cookies_yaml() {
        let (storage, dir) = temp_storage("appdata");
        storage
            .append_history(HistoryEntry {
                at: "2026-12-14 01:00:00".to_string(),
                request: ApiRequest::new("ambil", Method::Get, "https://example.com"),
                status: 200,
                duration_ms: 42,
                response: None,
                response_body_truncated: false,
            })
            .expect("history");
        assert!(dir.join("history.yaml").exists());
        assert_eq!(storage.load_history().expect("muat history").len(), 1);
        storage
            .save_settings(&Settings {
                theme_style: ThemeStyle::HutanMalam,
                ..Settings::default()
            })
            .expect("settings");
        assert!(dir.join("settings.yaml").exists());
        // Style tema tersimpan sebagai slug di settings.yaml dan
        // terbaca kembali persis (switch live di Settings).
        let yaml = fs::read_to_string(dir.join("settings.yaml")).expect("baca settings.yaml");
        assert!(yaml.contains("theme_style: hutan-malam"), "{yaml}");
        assert_eq!(
            storage.load_settings().expect("muat settings").theme_style,
            ThemeStyle::HutanMalam
        );
        storage
            .save_cookies(&CookieJar::default())
            .expect("cookies");
        assert!(dir.join("cookies.yaml").exists());
        storage.save_oauth2_tokens(&[]).expect("tokens");
        assert!(dir.join("oauth2-tokens.yaml").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn history_dibatasi_200_entri_terbaru() {
        let (storage, dir) = temp_storage("historycap");
        let seed: Vec<HistoryEntry> = (0..MAX_HISTORY_ENTRIES)
            .map(|index| HistoryEntry {
                at: format!("t{index}"),
                request: ApiRequest::new("r", Method::Get, "https://example.com"),
                status: 200,
                duration_ms: 1,
                response: None,
                response_body_truncated: false,
            })
            .collect();
        write_yaml(&dir.join("history.yaml"), &seed).expect("seed history");
        storage
            .append_history(HistoryEntry {
                at: format!("t{MAX_HISTORY_ENTRIES}"),
                request: ApiRequest::new("r", Method::Get, "https://example.com"),
                status: 200,
                duration_ms: 1,
                response: None,
                response_body_truncated: false,
            })
            .expect("append history");
        let history = storage.load_history().expect("muat history");
        assert_eq!(history.len(), MAX_HISTORY_ENTRIES);
        assert_eq!(history.first().expect("pertama").at, "t1");
        assert_eq!(
            history.last().expect("terakhir").at,
            format!("t{MAX_HISTORY_ENTRIES}")
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn history_response_penuh_roundtrip_dan_yaml_lama() {
        use domain::models::{ApiResponse, Header};

        let (storage, dir) = temp_storage("historyfull");
        // File lama: entri tanpa response sama sekali.
        fs::write(
            dir.join("history.yaml"),
            "- at: '2026-12-14 01:00:00'\n  request:\n    name: lama\n    method: GET\n    url: https://example.com/lama\n  status: 200\n  duration_ms: 42\n",
        )
        .expect("tulis history lama");
        let lama = storage.load_history().expect("muat history lama");
        assert_eq!(lama.len(), 1);
        assert_eq!(lama[0].response, None);
        assert_eq!(lama[0].restored_response().status, 200);

        // Entri baru menyimpan response penuh (headers/body/timing).
        let response = ApiResponse {
            status: 201,
            headers: vec![Header::new("content-type", "application/json")],
            body: "{\"ok\":true}".to_string(),
            duration_ms: 9,
            size_bytes: 11,
            timing: None,
        };
        storage
            .append_history(HistoryEntry::new(
                "2026-12-14 02:00:00".to_string(),
                ApiRequest::new("buat", Method::Post, "https://example.com/buat"),
                &response,
            ))
            .expect("append history penuh");
        let history = storage.load_history().expect("muat history");
        assert_eq!(history.len(), 2);
        assert_eq!(history[1].restored_response(), response);
        let yaml = fs::read_to_string(dir.join("history.yaml")).expect("baca history.yaml");
        assert!(yaml.contains("response:"), "{yaml}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn history_body_besar_dipotong_saat_append() {
        use domain::models::ApiResponse;

        let (storage, dir) = temp_storage("historytrunc");
        // Entri literal yang body-nya belum dibatasi (melewati
        // HistoryEntry::new) tetap dirapikan storage saat append.
        let big = "x".repeat(domain::HISTORY_RESPONSE_BODY_MAX_BYTES + 1000);
        storage
            .append_history(HistoryEntry {
                at: "t".to_string(),
                request: ApiRequest::new("besar", Method::Get, "https://example.com"),
                status: 200,
                duration_ms: 1,
                response: Some(ApiResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: big.clone(),
                    duration_ms: 1,
                    size_bytes: big.len(),
                    timing: None,
                }),
                response_body_truncated: false,
            })
            .expect("append history besar");
        let history = storage.load_history().expect("muat history");
        let entry = &history[0];
        assert!(entry.response_body_truncated);
        let stored = entry.response.as_ref().expect("response tersimpan");
        assert!(stored
            .body
            .ends_with(domain::HISTORY_BODY_TRUNCATION_MARKER));
        assert!(
            stored.body.len()
                <= domain::HISTORY_RESPONSE_BODY_MAX_BYTES
                    + domain::HISTORY_BODY_TRUNCATION_MARKER.len()
        );
        assert_eq!(stored.size_bytes, big.len());
        let _ = fs::remove_dir_all(dir);
    }
}
