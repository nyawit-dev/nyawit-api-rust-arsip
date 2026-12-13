//! Multi-workspace (batch 7): satu workspace = kumpulan
//! collection + environment workspace + dokumen overview +
//! variabel scope workspace. Registry tersimpan di
//! `workspaces.yaml` folder data; tiap workspace (selain bawaan
//! "Utama" yang memakai folder data lama agar data lama tidak
//! berpindah) punya folder sendiri `workspaces/<slug>/` dengan
//! `collections/` + `environments/` di dalamnya. Environment
//! scope global tinggal di folder data akar dan tersedia di
//! semua workspace.

use serde::{Deserialize, Serialize};

use crate::model::scripting::Variable;

/// Nama workspace bawaan (folder data akar, kompatibel lama).
pub const DEFAULT_WORKSPACE: &str = "Utama";

/// Slug folder workspace dari nama (huruf kecil, non-alfanumerik
/// menjadi `-`, tanpa `-` di ujung).
pub fn workspace_slug(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.chars() {
        if ch.is_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-').to_string();
    if slug.is_empty() {
        "workspace".to_string()
    } else {
        slug
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Workspace {
    pub name: String,
    /// Dokumen overview Markdown workspace (home).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub docs: String,
    /// Folder relatif terhadap folder data; kosong = akar
    /// (workspace bawaan, data lama tidak berpindah).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dir: String,
    /// Nama collection di workspace ini (cache daftar untuk
    /// overview/CLI; sumber kebenaran tetap file collection).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<String>,
    /// Nama environment scope workspace.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub environments: Vec<String>,
    /// Variabel scope workspace: di bawah environment, di atas
    /// global (runtime>folder>collection>environment>workspace>
    /// global>dynamic).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<Variable>,
}

impl Workspace {
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        let dir = if name == DEFAULT_WORKSPACE {
            String::new()
        } else {
            format!("workspaces/{}", workspace_slug(&name))
        };
        Self {
            name,
            docs: String::new(),
            dir,
            collections: Vec::new(),
            environments: Vec::new(),
            variables: Vec::new(),
        }
    }

    pub fn is_default(&self) -> bool {
        self.dir.is_empty()
    }
}

/// Registry semua workspace + yang aktif (`workspaces.yaml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceRegistry {
    #[serde(default = "default_active")]
    pub active: String,
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
}

fn default_active() -> String {
    DEFAULT_WORKSPACE.to_string()
}

impl Default for WorkspaceRegistry {
    fn default() -> Self {
        Self {
            active: DEFAULT_WORKSPACE.to_string(),
            workspaces: vec![Workspace::new(DEFAULT_WORKSPACE)],
        }
    }
}

impl WorkspaceRegistry {
    /// Pastikan workspace bawaan ada + aktif menunjuk workspace
    /// yang ada; daftar collection/environment bawaan diisi dari
    /// data yang sudah ada di folder akar (migrasi sekali jalan).
    pub fn ensure_default(&mut self, collections: &[String], environments: &[String]) {
        if !self
            .workspaces
            .iter()
            .any(|workspace| workspace.name == DEFAULT_WORKSPACE)
        {
            self.workspaces.insert(0, Workspace::new(DEFAULT_WORKSPACE));
        }
        if let Some(default) = self
            .workspaces
            .iter_mut()
            .find(|workspace| workspace.name == DEFAULT_WORKSPACE)
        {
            if default.collections.is_empty() {
                default.collections = collections.to_vec();
            }
            if default.environments.is_empty() {
                default.environments = environments.to_vec();
            }
        }
        if self.get(&self.active).is_none() {
            self.active = DEFAULT_WORKSPACE.to_string();
        }
    }

    pub fn get(&self, name: &str) -> Option<&Workspace> {
        self.workspaces
            .iter()
            .find(|workspace| workspace.name.eq_ignore_ascii_case(name.trim()))
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut Workspace> {
        self.workspaces
            .iter_mut()
            .find(|workspace| workspace.name.eq_ignore_ascii_case(name.trim()))
    }

    pub fn active_workspace(&self) -> &Workspace {
        self.get(&self.active)
            .or_else(|| self.workspaces.first())
            .expect("registry selalu punya workspace bawaan")
    }

    /// Buat workspace baru (nama unik, tidak kosong) dan
    /// kembalikan namanya. Folder slug bentrok diberi akhiran.
    pub fn create(&mut self, name: &str) -> Result<String, String> {
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err("nama workspace kosong".to_string());
        }
        if self.get(&name).is_some() {
            return Err(format!("workspace {name} sudah ada"));
        }
        let mut workspace = Workspace::new(&name);
        if self
            .workspaces
            .iter()
            .any(|other| other.dir == workspace.dir && !workspace.dir.is_empty())
        {
            for index in 2..100 {
                let candidate = format!("workspaces/{}-{index}", workspace_slug(&name));
                if !self.workspaces.iter().any(|other| other.dir == candidate) {
                    workspace.dir = candidate;
                    break;
                }
            }
        }
        self.workspaces.push(workspace);
        Ok(name)
    }

    /// Ganti workspace aktif; mengembalikan nama kanonisnya.
    pub fn switch(&mut self, name: &str) -> Result<String, String> {
        let canonical = self
            .get(name)
            .map(|workspace| workspace.name.clone())
            .ok_or_else(|| format!("workspace {name} tidak ditemukan"))?;
        self.active.clone_from(&canonical);
        Ok(canonical)
    }

    /// Hapus workspace (bukan bawaan, bukan yang aktif). File di
    /// foldernya tidak dihapus pemanggil kecuali diminta.
    pub fn remove(&mut self, name: &str) -> Result<Workspace, String> {
        if name.eq_ignore_ascii_case(DEFAULT_WORKSPACE) {
            return Err("workspace bawaan tidak bisa dihapus".to_string());
        }
        if self.active.eq_ignore_ascii_case(name) {
            return Err("workspace aktif tidak bisa dihapus; pindah dulu".to_string());
        }
        let index = self
            .workspaces
            .iter()
            .position(|workspace| workspace.name.eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| format!("workspace {name} tidak ditemukan"))?;
        Ok(self.workspaces.remove(index))
    }

    /// Catat collection berpindah workspace di daftar cache
    /// (file-nya dipindah lapisan storage).
    pub fn move_collection(
        &mut self,
        collection: &str,
        from: &str,
        to: &str,
    ) -> Result<(), String> {
        if self.get(to).is_none() {
            return Err(format!("workspace tujuan {to} tidak ditemukan"));
        }
        if let Some(source) = self.get_mut(from) {
            source
                .collections
                .retain(|name| !name.eq_ignore_ascii_case(collection));
        }
        let target = self.get_mut(to).expect("tujuan sudah dicek");
        if !target
            .collections
            .iter()
            .any(|name| name.eq_ignore_ascii_case(collection))
        {
            target.collections.push(collection.to_string());
            target.collections.sort();
        }
        Ok(())
    }

    /// Sinkronkan cache daftar collection/environment satu
    /// workspace dengan isi foldernya saat ini.
    pub fn sync_lists(&mut self, name: &str, collections: &[String], environments: &[String]) {
        if let Some(workspace) = self.get_mut(name) {
            workspace.collections = collections.to_vec();
            workspace.environments = environments.to_vec();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_buat_pindah_dan_pindah_collection() {
        let mut registry = WorkspaceRegistry::default();
        registry.ensure_default(&["API Lama".to_string()], &["lokal".to_string()]);
        assert_eq!(registry.active, DEFAULT_WORKSPACE);
        assert_eq!(
            registry.active_workspace().collections,
            vec!["API Lama".to_string()]
        );
        assert!(registry.active_workspace().is_default());

        let name = registry.create("Proyek Sawit").expect("buat");
        assert_eq!(name, "Proyek Sawit");
        assert_eq!(
            registry.get("proyek sawit").expect("ada").dir,
            "workspaces/proyek-sawit"
        );
        assert!(registry.create("Proyek Sawit").is_err());
        assert!(registry.create("  ").is_err());

        registry.switch("proyek sawit").expect("pindah");
        assert_eq!(registry.active, "Proyek Sawit");
        assert!(registry.switch("tidak-ada").is_err());

        registry
            .move_collection("API Lama", DEFAULT_WORKSPACE, "Proyek Sawit")
            .expect("pindah collection");
        assert_eq!(
            registry.get(DEFAULT_WORKSPACE).expect("bawaan").collections,
            Vec::<String>::new()
        );
        assert_eq!(
            registry.get("Proyek Sawit").expect("tujuan").collections,
            vec!["API Lama".to_string()]
        );
        assert!(registry.remove("Proyek Sawit").is_err()); // aktif
        registry.switch(DEFAULT_WORKSPACE).expect("kembali");
        assert!(registry.remove(DEFAULT_WORKSPACE).is_err());
        assert!(registry.remove("Proyek Sawit").is_ok());
    }

    #[test]
    fn slug_workspace_aman() {
        assert_eq!(workspace_slug("API / Produk #2"), "api-produk-2");
        assert_eq!(workspace_slug("!!!"), "workspace");
        // Roundtrip YAML/JSON registry.
        let mut registry = WorkspaceRegistry::default();
        registry.create("Tim B").expect("buat");
        let text = serde_json::to_string(&registry).expect("serialisasi");
        let back: WorkspaceRegistry = serde_json::from_str(&text).expect("deserialisasi");
        assert_eq!(back, registry);
    }
}
