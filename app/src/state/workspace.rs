//! Manajemen workspace: buat, buka (pindah aktif), impor (daftarkan
//! folder yang sudah ada), ganti nama, hapus, dan daftar terakhir
//! dibuka (MRU). Murni di atas [`WorkspaceRegistry`] domain — folder
//! di disk tidak disentuh di sini; lapisan storage yang membuat/
//! memindah folder mengikuti hasil operasi ini.

use domain::workspace::{Workspace, WorkspaceRegistry, DEFAULT_WORKSPACE};

use super::{clean_name, eq_ci, StoreError, StoreResult};

/// Batas bawaan daftar workspace terakhir dibuka.
pub(crate) const DEFAULT_RECENT_CAP: usize = 10;

/// Store workspace: registry domain + urutan terakhir dibuka.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WorkspaceStore {
    registry: WorkspaceRegistry,
    recent: Vec<String>,
    recent_cap: usize,
}

impl Default for WorkspaceStore {
    fn default() -> Self {
        Self::new(WorkspaceRegistry::default())
    }
}

impl WorkspaceStore {
    /// Bungkus registry hasil muatan storage. Registry dinormalisasi
    /// (workspace bawaan selalu ada, aktif selalu menunjuk yang ada)
    /// dan daftar terakhir dibuka diawali workspace aktif.
    pub(crate) fn new(registry: WorkspaceRegistry) -> Self {
        Self::with_recent(registry, Vec::new(), DEFAULT_RECENT_CAP)
    }

    /// Seperti [`WorkspaceStore::new`], dengan daftar terakhir dibuka
    /// dan batasnya dari sesi tersimpan. Entri yang tidak dikenal,
    /// duplikat (tidak peka huruf), dan kelebihan batas dibuang;
    /// nama disimpan dalam bentuk kanonisnya.
    pub(crate) fn with_recent(
        mut registry: WorkspaceRegistry,
        recent: Vec<String>,
        recent_cap: usize,
    ) -> Self {
        registry.ensure_default(&[], &[]);
        let mut store = Self {
            registry,
            recent: Vec::new(),
            recent_cap: recent_cap.max(1),
        };
        for name in recent {
            if let Some(canonical) = store.canonical_name(&name) {
                if !store.recent.iter().any(|entry| eq_ci(entry, &canonical)) {
                    store.recent.push(canonical);
                }
            }
        }
        store.recent.truncate(store.recent_cap);
        if store.recent.is_empty() {
            let active = store.registry.active.clone();
            store.recent.push(active);
        }
        store
    }

    /// Registry untuk disimpan lapisan storage apa adanya.
    pub(crate) fn registry(&self) -> &WorkspaceRegistry {
        &self.registry
    }

    /// Semua workspace, urutan pendaftaran (bawaan pertama).
    pub(crate) fn list(&self) -> &[Workspace] {
        &self.registry.workspaces
    }

    /// Cari workspace berdasarkan nama (tidak peka huruf).
    pub(crate) fn get(&self, name: &str) -> Option<&Workspace> {
        self.registry.get(name)
    }

    /// Workspace yang sedang aktif.
    pub(crate) fn active(&self) -> &Workspace {
        self.registry.active_workspace()
    }

    /// Nama kanonis workspace aktif.
    pub(crate) fn active_name(&self) -> &str {
        &self.registry.active
    }

    /// Nama workspace terakhir dibuka, terbaru dulu (MRU, tanpa duplikat).
    pub(crate) fn recent(&self) -> &[String] {
        &self.recent
    }

    /// Batas jumlah entri daftar terakhir dibuka.
    pub(crate) fn recent_cap(&self) -> usize {
        self.recent_cap
    }

    /// Ubah batas daftar terakhir dibuka (minimal 1); kelebihan entri
    /// terlama langsung dibuang.
    pub(crate) fn set_recent_cap(&mut self, cap: usize) {
        self.recent_cap = cap.max(1);
        self.recent.truncate(self.recent_cap);
    }

    /// Kosongkan daftar terakhir dibuka kecuali workspace aktif.
    pub(crate) fn clear_recent(&mut self) {
        let active = self.registry.active.clone();
        self.recent.clear();
        self.recent.push(active);
    }

    /// Buat workspace baru (folder slug-nya ditentukan registry domain).
    /// Tidak otomatis berpindah; panggil [`WorkspaceStore::open`] untuk
    /// membukanya. Mengembalikan nama kanonisnya.
    pub(crate) fn create(&mut self, name: &str) -> StoreResult<String> {
        let name = clean_name("workspace", name)?;
        if self.registry.get(&name).is_some() {
            return Err(StoreError::AlreadyExists {
                what: "Workspace",
                name,
            });
        }
        self.registry
            .create(&name)
            .map_err(StoreError::InvalidOperation)
    }

    /// Buka workspace lain: jadikan aktif dan naikkan ke depan daftar
    /// terakhir dibuka. Mengembalikan nama kanonisnya.
    pub(crate) fn open(&mut self, name: &str) -> StoreResult<String> {
        let canonical = self
            .canonical_name(name)
            .ok_or_else(|| StoreError::NotFound {
                what: "Workspace",
                name: name.trim().to_string(),
            })?;
        self.registry
            .switch(&canonical)
            .map_err(StoreError::InvalidOperation)?;
        self.push_recent(&canonical);
        Ok(canonical)
    }

    /// Alias [`WorkspaceStore::open`] untuk pemanggil yang memakai
    /// istilah pindah/switch.
    pub(crate) fn switch(&mut self, name: &str) -> StoreResult<String> {
        self.open(name)
    }

    /// Daftarkan workspace yang foldernya sudah ada di disk (impor):
    /// nama + folder relatif/absolutnya dicatat apa adanya, isi folder
    /// tidak disentuh. Tidak otomatis berpindah. Folder kosong ditolak
    /// karena itu milik workspace bawaan di folder data akar.
    pub(crate) fn import(&mut self, name: &str, dir: &str) -> StoreResult<String> {
        let name = clean_name("workspace", name)?;
        let dir = normalize_dir(dir);
        if dir.is_empty() {
            return Err(StoreError::InvalidOperation(
                "Folder workspace impor tidak boleh kosong".to_string(),
            ));
        }
        if self.registry.get(&name).is_some() {
            return Err(StoreError::AlreadyExists {
                what: "Workspace",
                name,
            });
        }
        if self
            .registry
            .workspaces
            .iter()
            .any(|workspace| normalize_dir(&workspace.dir) == dir)
        {
            return Err(StoreError::AlreadyExists {
                what: "Folder workspace",
                name: dir,
            });
        }
        self.registry.workspaces.push(Workspace {
            name: name.clone(),
            docs: String::new(),
            dir,
            collections: Vec::new(),
            environments: Vec::new(),
            variables: Vec::new(),
        });
        Ok(name)
    }

    /// Ganti nama workspace. Foldernya tidak ikut berganti (path tetap,
    /// agar file di dalamnya tidak perlu dipindah); workspace bawaan
    /// tidak bisa diganti namanya. Nama aktif dan daftar terakhir
    /// dibuka ikut diperbarui. Mengembalikan nama barunya.
    pub(crate) fn rename(&mut self, old: &str, new: &str) -> StoreResult<String> {
        let canonical = self
            .canonical_name(old)
            .ok_or_else(|| StoreError::NotFound {
                what: "Workspace",
                name: old.trim().to_string(),
            })?;
        let is_default = self.registry.get(&canonical).is_some_and(|workspace| {
            workspace.is_default() || eq_ci(&workspace.name, DEFAULT_WORKSPACE)
        });
        if is_default {
            return Err(StoreError::InvalidOperation(format!(
                "Workspace bawaan '{DEFAULT_WORKSPACE}' tidak bisa diganti namanya"
            )));
        }
        let new = clean_name("workspace", new)?;
        if !eq_ci(&new, &canonical) && self.registry.get(&new).is_some() {
            return Err(StoreError::AlreadyExists {
                what: "Workspace",
                name: new,
            });
        }
        if let Some(workspace) = self.registry.get_mut(&canonical) {
            workspace.name.clone_from(&new);
        }
        if eq_ci(&self.registry.active, &canonical) {
            self.registry.active.clone_from(&new);
        }
        for entry in &mut self.recent {
            if eq_ci(entry, &canonical) {
                entry.clone_from(&new);
            }
        }
        Ok(new)
    }

    /// Hapus workspace dari registry dan daftar terakhir dibuka.
    /// Workspace bawaan dan yang sedang aktif tidak bisa dihapus.
    /// Folder/file di disk tidak disentuh; mengembalikan workspace
    /// yang terhapus agar pemanggil bisa membersihkan foldernya.
    pub(crate) fn delete(&mut self, name: &str) -> StoreResult<Workspace> {
        let canonical = self
            .canonical_name(name)
            .ok_or_else(|| StoreError::NotFound {
                what: "Workspace",
                name: name.trim().to_string(),
            })?;
        if eq_ci(&canonical, DEFAULT_WORKSPACE) {
            return Err(StoreError::InvalidOperation(
                "Workspace bawaan tidak bisa dihapus".to_string(),
            ));
        }
        if eq_ci(&self.registry.active, &canonical) {
            return Err(StoreError::InvalidOperation(format!(
                "Workspace '{canonical}' sedang aktif; pindah ke workspace lain dulu sebelum menghapusnya"
            )));
        }
        let removed = self
            .registry
            .remove(&canonical)
            .map_err(StoreError::InvalidOperation)?;
        self.recent.retain(|entry| !eq_ci(entry, &canonical));
        Ok(removed)
    }

    /// Catat workspace sebagai baru saja dibuka tanpa berpindah
    /// (mis. dibuka dari jendela lain).
    pub(crate) fn touch_recent(&mut self, name: &str) -> StoreResult<String> {
        let canonical = self
            .canonical_name(name)
            .ok_or_else(|| StoreError::NotFound {
                what: "Workspace",
                name: name.trim().to_string(),
            })?;
        self.push_recent(&canonical);
        Ok(canonical)
    }

    /// Sinkronkan cache daftar koleksi/environment workspace aktif
    /// dengan isi foldernya saat ini (untuk overview/CLI).
    pub(crate) fn sync_active_lists(&mut self, collections: &[String], environments: &[String]) {
        let active = self.registry.active.clone();
        self.registry.sync_lists(&active, collections, environments);
    }

    fn canonical_name(&self, name: &str) -> Option<String> {
        self.registry
            .get(name)
            .map(|workspace| workspace.name.clone())
    }

    fn push_recent(&mut self, canonical: &str) {
        self.recent.retain(|entry| !eq_ci(entry, canonical));
        self.recent.insert(0, canonical.to_string());
        self.recent.truncate(self.recent_cap);
    }
}

/// Samakan penulisan folder untuk perbandingan duplikat: pangkas spasi
/// dan slash penutup (kecuali folder akar seperti `/` atau `C:\`).
fn normalize_dir(dir: &str) -> String {
    let trimmed = dir.trim();
    let stripped = trimmed.trim_end_matches(['/', '\\']);
    if stripped.is_empty() {
        trimmed.to_string()
    } else {
        stripped.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_with(names: &[&str]) -> WorkspaceStore {
        let mut store = WorkspaceStore::default();
        for name in names {
            store.create(name).expect("buat workspace");
        }
        store
    }

    #[test]
    fn bawaan_aktif_dan_recent_awal() {
        let store = WorkspaceStore::default();
        assert_eq!(store.active_name(), DEFAULT_WORKSPACE);
        assert_eq!(store.recent(), [DEFAULT_WORKSPACE.to_string()]);
        assert_eq!(store.list().len(), 1);
    }

    #[test]
    fn buat_tidak_berpindah_dan_menolak_duplikat() {
        let mut store = WorkspaceStore::default();
        let created = store.create("  Proyek Sawit ").expect("buat");
        assert_eq!(created, "Proyek Sawit");
        assert_eq!(store.active_name(), DEFAULT_WORKSPACE);
        assert_eq!(
            store.get("proyek sawit").expect("ada").dir,
            "workspaces/proyek-sawit"
        );
        assert!(matches!(
            store.create("PROYEK SAWIT"),
            Err(StoreError::AlreadyExists { .. })
        ));
        assert!(matches!(
            store.create("   "),
            Err(StoreError::EmptyName("workspace"))
        ));
    }

    #[test]
    fn buka_mru_dedup_dan_batas() {
        let mut store = store_with(&["Satu", "Dua", "Tiga", "Empat"]);
        store.set_recent_cap(3);
        store.open("Satu").expect("buka satu");
        store.open("Dua").expect("buka dua");
        store.open("satu").expect("buka satu lagi");
        assert_eq!(store.active_name(), "Satu");
        assert_eq!(
            store.recent(),
            [
                "Satu".to_string(),
                "Dua".to_string(),
                DEFAULT_WORKSPACE.to_string()
            ]
        );
        store.open("Tiga").expect("buka tiga");
        store.open("Empat").expect("buka empat");
        assert_eq!(
            store.recent(),
            ["Empat".to_string(), "Tiga".to_string(), "Satu".to_string()]
        );
        assert!(matches!(
            store.open("Tidak Ada"),
            Err(StoreError::NotFound { .. })
        ));
        assert_eq!(store.active_name(), "Empat");
    }

    #[test]
    fn impor_mendaftarkan_nama_dan_folder_yang_sudah_ada() {
        let mut store = WorkspaceStore::default();
        let imported = store
            .import("Dari Disk", "workspaces/dari-disk/")
            .expect("impor");
        assert_eq!(imported, "Dari Disk");
        assert_eq!(
            store.get("Dari Disk").expect("ada").dir,
            "workspaces/dari-disk"
        );
        assert_eq!(store.active_name(), DEFAULT_WORKSPACE);
        assert!(store.import("dari disk", "workspaces/lain").is_err());
        assert!(store.import("Lain", "workspaces/dari-disk").is_err());
        assert!(store.import("Kosong", "  ").is_err());
        store.open("Dari Disk").expect("buka hasil impor");
        assert_eq!(store.active_name(), "Dari Disk");
    }

    #[test]
    fn rename_memperbarui_aktif_recent_dan_folder_tetap() {
        let mut store = store_with(&["Lama"]);
        store.open("Lama").expect("buka");
        let dir_before = store.get("Lama").expect("ada").dir.clone();
        let renamed = store.rename("lama", "Baru").expect("rename");
        assert_eq!(renamed, "Baru");
        assert_eq!(store.active_name(), "Baru");
        assert_eq!(store.recent()[0], "Baru");
        assert_eq!(store.get("Baru").expect("ada").dir, dir_before);
        assert!(store.rename(DEFAULT_WORKSPACE, "Pokok").is_err());
        assert!(store.rename("Baru", DEFAULT_WORKSPACE).is_err());
        assert!(store.rename("Hilang", "X").is_err());
        assert_eq!(store.rename("Baru", "BARU").expect("ganti huruf"), "BARU");
    }

    #[test]
    fn hapus_menolak_bawaan_dan_aktif_lalu_membersihkan_recent() {
        let mut store = store_with(&["Sementara"]);
        store.open("Sementara").expect("buka");
        assert!(store.delete("Sementara").is_err());
        assert!(store.delete(DEFAULT_WORKSPACE).is_err());
        store.open(DEFAULT_WORKSPACE).expect("kembali");
        let removed = store.delete("sementara").expect("hapus");
        assert_eq!(removed.name, "Sementara");
        assert!(store.get("Sementara").is_none());
        assert_eq!(store.recent(), [DEFAULT_WORKSPACE.to_string()]);
        assert!(store.delete("Sementara").is_err());
    }

    #[test]
    fn with_recent_membersihkan_duplikat_dan_yang_tidak_dikenal() {
        let mut registry = WorkspaceRegistry::default();
        registry.create("Tim A").expect("buat");
        registry.create("Tim B").expect("buat");
        let store = WorkspaceStore::with_recent(
            registry,
            vec![
                "tim b".to_string(),
                "Hantu".to_string(),
                "TIM B".to_string(),
                "Tim A".to_string(),
                DEFAULT_WORKSPACE.to_string(),
            ],
            2,
        );
        assert_eq!(store.recent(), ["Tim B".to_string(), "Tim A".to_string()]);
    }

    #[test]
    fn registry_kosong_dinormalisasi() {
        let registry = WorkspaceRegistry {
            active: "Hantu".to_string(),
            workspaces: Vec::new(),
        };
        let store = WorkspaceStore::new(registry);
        assert_eq!(store.active_name(), DEFAULT_WORKSPACE);
        assert_eq!(store.list().len(), 1);
    }
}
