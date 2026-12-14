//! Manajemen koleksi: buat/impor/ekspor/duplikat/ganti nama/hapus
//! koleksi, folder bersarang (path `A/B/C` sebagai identitas), request
//! di dalam folder atau akar koleksi, environment + pilihan aktifnya,
//! dan pencarian lintas koleksi/folder/request.
//!
//! Identitas entitas adalah nama/path-nya (tidak peka huruf). Nama
//! request hanya harus unik di folder yang sama, jadi request bernama
//! sama boleh hidup di folder berbeda. Semua operasi memvalidasi dulu
//! sebelum mengubah data, sehingga kegagalan tidak meninggalkan
//! keadaan setengah berubah.

use domain::models::{folder_leaf, ApiRequest, Collection, Environment, Folder, Method};

use super::{
    clean_leaf_name, contains_ci, eq_ci, is_same_or_descendant, normalize_folder_path,
    rewrite_folder_prefix, unique_name, StoreError, StoreResult,
};

/// Jenis entitas yang ditemukan pencarian.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchKind {
    Collection,
    Folder,
    Request,
}

impl SearchKind {
    /// Label Bahasa Indonesia untuk ditampilkan di UI.
    pub(crate) fn label(self) -> &'static str {
        match self {
            SearchKind::Collection => "Koleksi",
            SearchKind::Folder => "Folder",
            SearchKind::Request => "Request",
        }
    }
}

/// Satu hasil pencarian: cukup untuk menampilkan baris hasil dan
/// menavigasi ke entitasnya (koleksi + folder + nama).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SearchHit {
    pub(crate) kind: SearchKind,
    /// Nama kanonis koleksi pemilik entitas.
    pub(crate) collection: String,
    /// Path folder entitas; untuk folder itu sendiri berisi path
    /// lengkapnya, untuk koleksi `None`, untuk request foldernya
    /// (`None` bila di akar koleksi).
    pub(crate) folder: Option<String>,
    /// Nama tampilan entitas (folder: nama daunnya).
    pub(crate) name: String,
    /// Keterangan singkat: ringkasan isi koleksi, path folder,
    /// atau `METHOD url` request.
    pub(crate) detail: String,
}

/// Store koleksi + environment milik workspace aktif.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct CollectionStore {
    collections: Vec<Collection>,
    environments: Vec<Environment>,
    active_environment: Option<String>,
}

impl CollectionStore {
    /// Rakit dari data hasil muatan storage; belum ada environment
    /// terpilih sampai [`CollectionStore::select_environment`] dipanggil.
    pub(crate) fn new(collections: Vec<Collection>, environments: Vec<Environment>) -> Self {
        Self {
            collections,
            environments,
            active_environment: None,
        }
    }

    /// Ganti seluruh isi (pindah workspace / muat ulang); pilihan
    /// environment dibuang bila namanya tidak ada di data baru.
    pub(crate) fn set_all(&mut self, collections: Vec<Collection>, environments: Vec<Environment>) {
        self.collections = collections;
        self.replace_environments(environments);
    }

    /// Ganti daftar koleksi saja (muat ulang dari disk).
    pub(crate) fn replace_collections(&mut self, collections: Vec<Collection>) {
        self.collections = collections;
    }

    /// Ganti daftar environment saja; pilihan aktif dipertahankan
    /// (dalam bentuk kanonis baru) bila namanya masih ada.
    pub(crate) fn replace_environments(&mut self, environments: Vec<Environment>) {
        self.environments = environments;
        if let Some(active) = &self.active_environment {
            self.active_environment = self
                .environments
                .iter()
                .find(|environment| eq_ci(&environment.name, active))
                .map(|environment| environment.name.clone());
        }
    }

    /// Semua koleksi, urutan pendaftaran.
    pub(crate) fn collections(&self) -> &[Collection] {
        &self.collections
    }

    /// Semua environment, urutan pendaftaran.
    pub(crate) fn environments(&self) -> &[Environment] {
        &self.environments
    }

    /// Nama semua koleksi, urutan pendaftaran.
    pub(crate) fn collection_names(&self) -> Vec<String> {
        self.collections
            .iter()
            .map(|collection| collection.name.clone())
            .collect()
    }

    /// Nama semua environment, urutan pendaftaran.
    pub(crate) fn environment_names(&self) -> Vec<String> {
        self.environments
            .iter()
            .map(|environment| environment.name.clone())
            .collect()
    }

    /// Cari koleksi berdasarkan nama (tidak peka huruf).
    pub(crate) fn collection(&self, name: &str) -> Option<&Collection> {
        self.collections
            .iter()
            .find(|collection| eq_ci(&collection.name, name.trim()))
    }

    /// Koleksi yang bisa disunting langsung (editor koleksi/request).
    pub(crate) fn collection_mut(&mut self, name: &str) -> Option<&mut Collection> {
        self.collections
            .iter_mut()
            .find(|collection| eq_ci(&collection.name, name.trim()))
    }

    /// Cari environment berdasarkan nama (tidak peka huruf).
    pub(crate) fn environment(&self, name: &str) -> Option<&Environment> {
        self.environments
            .iter()
            .find(|environment| eq_ci(&environment.name, name.trim()))
    }

    /// Environment yang bisa disunting langsung.
    pub(crate) fn environment_mut(&mut self, name: &str) -> Option<&mut Environment> {
        self.environments
            .iter_mut()
            .find(|environment| eq_ci(&environment.name, name.trim()))
    }

    /// Environment terpilih saat ini, bila ada.
    pub(crate) fn active_environment(&self) -> Option<&Environment> {
        let active = self.active_environment.as_deref()?;
        self.environment(active)
    }

    /// Nama kanonis environment terpilih, bila ada.
    pub(crate) fn active_environment_name(&self) -> Option<&str> {
        self.active_environment.as_deref()
    }

    /// Buat koleksi kosong baru. Mengembalikan nama kanonisnya.
    pub(crate) fn create_collection(&mut self, name: &str) -> StoreResult<String> {
        let name = clean_leaf_name("koleksi", name)?;
        if self.collection(&name).is_some() {
            return Err(StoreError::AlreadyExists {
                what: "Koleksi",
                name,
            });
        }
        self.collections.push(Collection {
            name: name.clone(),
            ..Collection::default()
        });
        Ok(name)
    }

    /// Tambahkan koleksi hasil impor (dari file/format lain). Nama
    /// harus belum dipakai. Isi dinormalisasi agar pohonnya konsisten:
    /// path folder dirapikan, folder duplikat dibuang, folder yang
    /// dirujuk request tetapi belum terdaftar dibuatkan, dan request
    /// bernama sama dalam satu folder diberi akhiran `(2)`, `(3)`, ...
    /// agar tidak ada data yang hilang. Mengembalikan nama kanonisnya.
    pub(crate) fn import_collection(&mut self, mut collection: Collection) -> StoreResult<String> {
        collection.name = clean_leaf_name("koleksi", &collection.name)?;
        if self.collection(&collection.name).is_some() {
            return Err(StoreError::AlreadyExists {
                what: "Koleksi",
                name: collection.name,
            });
        }
        let mut folders: Vec<Folder> = Vec::new();
        for mut folder in collection.folders.drain(..) {
            folder.name = normalize_folder_path(&folder.name)?;
            if !folders.iter().any(|kept| eq_ci(&kept.name, &folder.name)) {
                folders.push(folder);
            }
        }
        collection.folders = folders;
        for request in &mut collection.requests {
            request.name = clean_leaf_name("request", &request.name)?;
            if let Some(path) = request.folder.take() {
                let path = normalize_folder_path(&path)?;
                let mut canonical = String::new();
                for segment in path.split('/') {
                    let candidate = if canonical.is_empty() {
                        segment.to_string()
                    } else {
                        format!("{canonical}/{segment}")
                    };
                    if let Some(existing) = collection
                        .folders
                        .iter()
                        .find(|folder| eq_ci(&folder.name, &candidate))
                    {
                        canonical.clone_from(&existing.name);
                    } else {
                        collection.folders.push(Folder {
                            name: candidate.clone(),
                            ..Folder::default()
                        });
                        canonical = candidate;
                    }
                }
                request.folder = Some(canonical);
            }
        }
        for index in 0..collection.requests.len() {
            let (folder, name) = {
                let request = &collection.requests[index];
                (request.folder.clone(), request.name.clone())
            };
            let clash = collection.requests[..index].iter().any(|earlier| {
                eq_ci(&earlier.name, &name)
                    && folder_eq(earlier.folder.as_deref(), folder.as_deref())
            });
            if clash {
                let taken: Vec<String> = collection.requests[..index]
                    .iter()
                    .filter(|earlier| folder_eq(earlier.folder.as_deref(), folder.as_deref()))
                    .map(|earlier| earlier.name.clone())
                    .collect();
                collection.requests[index].name =
                    unique_name(&name, |candidate| taken.iter().any(|t| eq_ci(t, candidate)));
            }
        }
        let name = collection.name.clone();
        self.collections.push(collection);
        Ok(name)
    }

    /// Salinan data koleksi untuk diekspor/ditulis lapisan storage;
    /// mengubah salinan tidak memengaruhi store.
    pub(crate) fn export_collection(&self, name: &str) -> StoreResult<Collection> {
        self.collection(name)
            .cloned()
            .ok_or_else(|| StoreError::NotFound {
                what: "Koleksi",
                name: name.trim().to_string(),
            })
    }

    /// Ganti nama koleksi. Mengembalikan nama barunya.
    pub(crate) fn rename_collection(&mut self, old: &str, new: &str) -> StoreResult<String> {
        let index = self.collection_index(old)?;
        let new = clean_leaf_name("koleksi", new)?;
        if !eq_ci(&new, &self.collections[index].name) && self.collection(&new).is_some() {
            return Err(StoreError::AlreadyExists {
                what: "Koleksi",
                name: new,
            });
        }
        self.collections[index].name.clone_from(&new);
        Ok(new)
    }

    /// Hapus koleksi; mengembalikan datanya agar pemanggil bisa
    /// menghapus file-nya atau membatalkan penghapusan.
    pub(crate) fn delete_collection(&mut self, name: &str) -> StoreResult<Collection> {
        let index = self.collection_index(name)?;
        Ok(self.collections.remove(index))
    }

    /// Duplikat koleksi beserta seluruh folder/request-nya. Tanpa
    /// nama baru, namanya `<nama> (salinan)` (diberi akhiran nomor
    /// bila sudah dipakai). Mengembalikan nama salinannya.
    pub(crate) fn duplicate_collection(
        &mut self,
        name: &str,
        new_name: Option<&str>,
    ) -> StoreResult<String> {
        let index = self.collection_index(name)?;
        let target = if let Some(requested) = new_name {
            let requested = clean_leaf_name("koleksi", requested)?;
            if self.collection(&requested).is_some() {
                return Err(StoreError::AlreadyExists {
                    what: "Koleksi",
                    name: requested,
                });
            }
            requested
        } else {
            let base = format!("{} (salinan)", self.collections[index].name);
            unique_name(&base, |candidate| self.collection(candidate).is_some())
        };
        let mut copy = self.collections[index].clone();
        copy.name.clone_from(&target);
        self.collections.push(copy);
        Ok(target)
    }

    /// Nama koleksi bebas pertama dari `base` (untuk usulan nama
    /// impor/duplikat di UI).
    pub(crate) fn unique_collection_name(&self, base: &str) -> String {
        let base = base.trim();
        let base = if base.is_empty() { "Koleksi" } else { base };
        unique_name(base, |candidate| self.collection(candidate).is_some())
    }

    /// Cari folder di koleksi berdasarkan path (tidak peka huruf).
    pub(crate) fn folder(&self, collection: &str, path: &str) -> Option<&Folder> {
        let normalized = normalize_folder_path(path).ok()?;
        self.collection(collection)?
            .folders
            .iter()
            .find(|folder| eq_ci(&folder.name, &normalized))
    }

    /// Buat folder bersarang dari path `A/B/C`; folder induk yang
    /// belum ada dibuatkan sekalian, dan huruf besar/kecil induk yang
    /// sudah ada dipertahankan. Mengembalikan path kanonisnya.
    pub(crate) fn create_folder(&mut self, collection: &str, path: &str) -> StoreResult<String> {
        let normalized = normalize_folder_path(path)?;
        let index = self.collection_index(collection)?;
        let target = &mut self.collections[index];
        if target
            .folders
            .iter()
            .any(|folder| eq_ci(&folder.name, &normalized))
        {
            return Err(StoreError::AlreadyExists {
                what: "Folder",
                name: normalized,
            });
        }
        let mut canonical = String::new();
        for segment in normalized.split('/') {
            let candidate = if canonical.is_empty() {
                segment.to_string()
            } else {
                format!("{canonical}/{segment}")
            };
            if let Some(existing) = target
                .folders
                .iter()
                .find(|folder| eq_ci(&folder.name, &candidate))
            {
                canonical.clone_from(&existing.name);
            } else {
                target.folders.push(Folder {
                    name: candidate.clone(),
                    ..Folder::default()
                });
                canonical = candidate;
            }
        }
        Ok(canonical)
    }

    /// Ganti nama daun folder; path semua subfolder dan rujukan
    /// folder pada request ikut berubah. Mengembalikan path barunya.
    pub(crate) fn rename_folder(
        &mut self,
        collection: &str,
        path: &str,
        new_name: &str,
    ) -> StoreResult<String> {
        let new_leaf = clean_leaf_name("folder", new_name)?;
        let index = self.collection_index(collection)?;
        let old_path = canonical_folder(&self.collections[index], path)?;
        let new_path = match old_path.rsplit_once('/') {
            Some((parent, _)) => format!("{parent}/{new_leaf}"),
            None => new_leaf,
        };
        self.rewrite_folder_path(index, &old_path, &new_path)
    }

    /// Pindah folder (beserta isinya) ke induk lain; `None` berarti
    /// akar koleksi. Folder tidak bisa dipindah ke dalam dirinya
    /// sendiri atau subfoldernya. Mengembalikan path barunya.
    pub(crate) fn move_folder(
        &mut self,
        collection: &str,
        path: &str,
        new_parent: Option<&str>,
    ) -> StoreResult<String> {
        let index = self.collection_index(collection)?;
        let old_path = canonical_folder(&self.collections[index], path)?;
        let leaf = folder_leaf(&old_path).to_string();
        let new_path = match new_parent {
            None => leaf,
            Some(parent) => {
                let parent = canonical_folder(&self.collections[index], parent)?;
                if is_same_or_descendant(&parent, &old_path) {
                    return Err(StoreError::InvalidOperation(format!(
                        "Folder '{old_path}' tidak bisa dipindah ke dalam dirinya sendiri"
                    )));
                }
                format!("{parent}/{leaf}")
            }
        };
        self.rewrite_folder_path(index, &old_path, &new_path)
    }

    /// Hapus folder beserta subfoldernya. Request di dalamnya tidak
    /// ikut terhapus: mereka naik ke akar koleksi. Mengembalikan
    /// folder yang dihapus.
    pub(crate) fn delete_folder(&mut self, collection: &str, path: &str) -> StoreResult<Folder> {
        let index = self.collection_index(collection)?;
        let old_path = canonical_folder(&self.collections[index], path)?;
        let target = &mut self.collections[index];
        let removed = target
            .folders
            .iter()
            .find(|folder| eq_ci(&folder.name, &old_path))
            .cloned()
            .expect("folder sudah ditemukan canonical_folder");
        target
            .folders
            .retain(|folder| !is_same_or_descendant(&folder.name, &old_path));
        for request in &mut target.requests {
            if let Some(folder) = &request.folder {
                if is_same_or_descendant(folder, &old_path) {
                    request.folder = None;
                }
            }
        }
        Ok(removed)
    }

    /// Cari request berdasarkan koleksi + folder (`None` = akar) + nama.
    pub(crate) fn request(
        &self,
        collection: &str,
        folder: Option<&str>,
        name: &str,
    ) -> Option<&ApiRequest> {
        let collection = self.collection(collection)?;
        let folder = canonical_folder_opt(collection, folder).ok()?;
        collection.requests.iter().find(|request| {
            eq_ci(&request.name, name.trim())
                && folder_eq(request.folder.as_deref(), folder.as_deref())
        })
    }

    /// Request yang bisa disunting langsung (editor).
    pub(crate) fn request_mut(
        &mut self,
        collection: &str,
        folder: Option<&str>,
        name: &str,
    ) -> Option<&mut ApiRequest> {
        let index = self.collection_index(collection).ok()?;
        let collection = &mut self.collections[index];
        let folder = canonical_folder_opt(collection, folder).ok()?;
        collection.requests.iter_mut().find(|request| {
            eq_ci(&request.name, name.trim())
                && folder_eq(request.folder.as_deref(), folder.as_deref())
        })
    }

    /// Tambahkan request ke folder (`None` = akar koleksi). Folder
    /// harus sudah ada dan nama request belum dipakai di folder itu;
    /// field `folder` request diisi path kanonisnya.
    pub(crate) fn create_request(
        &mut self,
        collection: &str,
        folder: Option<&str>,
        mut request: ApiRequest,
    ) -> StoreResult<String> {
        request.name = clean_leaf_name("request", &request.name)?;
        let index = self.collection_index(collection)?;
        let folder = canonical_folder_opt(&self.collections[index], folder)?;
        ensure_request_name_free(
            &self.collections[index],
            folder.as_deref(),
            &request.name,
            None,
        )?;
        request.folder = folder;
        let name = request.name.clone();
        self.collections[index].requests.push(request);
        Ok(name)
    }

    /// Buat request kosong (`GET`, URL kosong) bernama `name`.
    pub(crate) fn create_blank_request(
        &mut self,
        collection: &str,
        folder: Option<&str>,
        name: &str,
    ) -> StoreResult<String> {
        self.create_request(
            collection,
            folder,
            ApiRequest::new(name.trim(), Method::Get, ""),
        )
    }

    /// Ganti nama request di foldernya. Mengembalikan nama barunya.
    pub(crate) fn rename_request(
        &mut self,
        collection: &str,
        folder: Option<&str>,
        old: &str,
        new: &str,
    ) -> StoreResult<String> {
        let new = clean_leaf_name("request", new)?;
        let index = self.collection_index(collection)?;
        let folder = canonical_folder_opt(&self.collections[index], folder)?;
        let request_index = request_index(&self.collections[index], folder.as_deref(), old)?;
        if !eq_ci(&new, &self.collections[index].requests[request_index].name) {
            ensure_request_name_free(
                &self.collections[index],
                folder.as_deref(),
                &new,
                Some(request_index),
            )?;
        }
        self.collections[index].requests[request_index]
            .name
            .clone_from(&new);
        Ok(new)
    }

    /// Duplikat request tepat di bawah aslinya. Tanpa nama baru,
    /// namanya `<nama> (salinan)` (diberi akhiran nomor bila sudah
    /// dipakai di folder itu). Mengembalikan nama salinannya.
    pub(crate) fn duplicate_request(
        &mut self,
        collection: &str,
        folder: Option<&str>,
        name: &str,
        new_name: Option<&str>,
    ) -> StoreResult<String> {
        let index = self.collection_index(collection)?;
        let folder = canonical_folder_opt(&self.collections[index], folder)?;
        let request_index = request_index(&self.collections[index], folder.as_deref(), name)?;
        let target = if let Some(requested) = new_name {
            let requested = clean_leaf_name("request", requested)?;
            ensure_request_name_free(
                &self.collections[index],
                folder.as_deref(),
                &requested,
                None,
            )?;
            requested
        } else {
            let base = format!(
                "{} (salinan)",
                self.collections[index].requests[request_index].name
            );
            let collection_ref = &self.collections[index];
            unique_name(&base, |candidate| {
                collection_ref.requests.iter().any(|request| {
                    eq_ci(&request.name, candidate)
                        && folder_eq(request.folder.as_deref(), folder.as_deref())
                })
            })
        };
        let mut copy = self.collections[index].requests[request_index].clone();
        copy.name.clone_from(&target);
        self.collections[index]
            .requests
            .insert(request_index + 1, copy);
        Ok(target)
    }

    /// Hapus request; mengembalikan datanya.
    pub(crate) fn delete_request(
        &mut self,
        collection: &str,
        folder: Option<&str>,
        name: &str,
    ) -> StoreResult<ApiRequest> {
        let index = self.collection_index(collection)?;
        let folder = canonical_folder_opt(&self.collections[index], folder)?;
        let request_index = request_index(&self.collections[index], folder.as_deref(), name)?;
        Ok(self.collections[index].requests.remove(request_index))
    }

    /// Pindah request antar folder dalam satu koleksi (`None` = akar).
    pub(crate) fn move_request(
        &mut self,
        collection: &str,
        from_folder: Option<&str>,
        name: &str,
        to_folder: Option<&str>,
    ) -> StoreResult<String> {
        self.move_request_to_collection(collection, from_folder, name, collection, to_folder)
    }

    /// Pindah request ke koleksi (dan folder) lain. Nama request
    /// harus belum dipakai di folder tujuan. Mengembalikan nama
    /// kanonis request yang dipindah.
    pub(crate) fn move_request_to_collection(
        &mut self,
        from_collection: &str,
        from_folder: Option<&str>,
        name: &str,
        to_collection: &str,
        to_folder: Option<&str>,
    ) -> StoreResult<String> {
        let from_index = self.collection_index(from_collection)?;
        let to_index = self.collection_index(to_collection)?;
        let from_folder = canonical_folder_opt(&self.collections[from_index], from_folder)?;
        let to_folder = canonical_folder_opt(&self.collections[to_index], to_folder)?;
        let request_index =
            request_index(&self.collections[from_index], from_folder.as_deref(), name)?;
        let canonical_name = self.collections[from_index].requests[request_index]
            .name
            .clone();
        if from_index == to_index && folder_eq(from_folder.as_deref(), to_folder.as_deref()) {
            return Ok(canonical_name);
        }
        ensure_request_name_free(
            &self.collections[to_index],
            to_folder.as_deref(),
            &canonical_name,
            None,
        )?;
        let mut request = self.collections[from_index].requests.remove(request_index);
        request.folder = to_folder;
        self.collections[to_index].requests.push(request);
        Ok(canonical_name)
    }

    /// Nama request bebas pertama dari `base` di folder tujuan
    /// (untuk usulan nama duplikat/impor di UI).
    pub(crate) fn unique_request_name(
        &self,
        collection: &str,
        folder: Option<&str>,
        base: &str,
    ) -> StoreResult<String> {
        let index = self.collection_index(collection)?;
        let folder = canonical_folder_opt(&self.collections[index], folder)?;
        let base = base.trim();
        let base = if base.is_empty() { "Request" } else { base };
        let collection_ref = &self.collections[index];
        Ok(unique_name(base, |candidate| {
            collection_ref.requests.iter().any(|request| {
                eq_ci(&request.name, candidate)
                    && folder_eq(request.folder.as_deref(), folder.as_deref())
            })
        }))
    }

    /// Buat environment kosong baru; tidak otomatis terpilih.
    pub(crate) fn create_environment(&mut self, name: &str) -> StoreResult<String> {
        self.add_environment(Environment::new(name.trim()))
    }

    /// Tambahkan environment hasil impor/buatan UI.
    pub(crate) fn add_environment(&mut self, mut environment: Environment) -> StoreResult<String> {
        environment.name = clean_leaf_name("environment", &environment.name)?;
        if self.environment(&environment.name).is_some() {
            return Err(StoreError::AlreadyExists {
                what: "Environment",
                name: environment.name,
            });
        }
        let name = environment.name.clone();
        self.environments.push(environment);
        Ok(name)
    }

    /// Ganti nama environment; pilihan aktif ikut berganti nama.
    pub(crate) fn rename_environment(&mut self, old: &str, new: &str) -> StoreResult<String> {
        let index = self.environment_index(old)?;
        let new = clean_leaf_name("environment", new)?;
        if !eq_ci(&new, &self.environments[index].name) && self.environment(&new).is_some() {
            return Err(StoreError::AlreadyExists {
                what: "Environment",
                name: new,
            });
        }
        let canonical_old = self.environments[index].name.clone();
        self.environments[index].name.clone_from(&new);
        if self
            .active_environment
            .as_deref()
            .is_some_and(|active| eq_ci(active, &canonical_old))
        {
            self.active_environment = Some(new.clone());
        }
        Ok(new)
    }

    /// Hapus environment; bila sedang terpilih, pilihan dikosongkan.
    /// Mengembalikan datanya.
    pub(crate) fn delete_environment(&mut self, name: &str) -> StoreResult<Environment> {
        let index = self.environment_index(name)?;
        let removed = self.environments.remove(index);
        if self
            .active_environment
            .as_deref()
            .is_some_and(|active| eq_ci(active, &removed.name))
        {
            self.active_environment = None;
        }
        Ok(removed)
    }

    /// Pilih environment aktif berdasarkan nama, atau kosongkan
    /// pilihan dengan `None`. Mengembalikan nama kanonis terpilih.
    pub(crate) fn select_environment(&mut self, name: Option<&str>) -> StoreResult<Option<String>> {
        match name {
            None => {
                self.active_environment = None;
                Ok(None)
            }
            Some(name) => {
                let index = self.environment_index(name)?;
                let canonical = self.environments[index].name.clone();
                self.active_environment = Some(canonical.clone());
                Ok(Some(canonical))
            }
        }
    }

    /// Cari di semua koleksi, folder, dan request (nama request juga
    /// dicocokkan dengan method + URL-nya), tidak peka huruf.
    /// Query kosong menghasilkan daftar kosong. Urutan hasil: per
    /// koleksi sesuai urutan pendaftaran — koleksi, folder, request.
    pub(crate) fn search(&self, query: &str) -> Vec<SearchHit> {
        let query = query.trim();
        if query.is_empty() {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for collection in &self.collections {
            if contains_ci(&collection.name, query) {
                hits.push(SearchHit {
                    kind: SearchKind::Collection,
                    collection: collection.name.clone(),
                    folder: None,
                    name: collection.name.clone(),
                    detail: format!(
                        "{} request · {} folder",
                        collection.requests.len(),
                        collection.folders.len()
                    ),
                });
            }
            for folder in &collection.folders {
                if contains_ci(&folder.name, query) {
                    hits.push(SearchHit {
                        kind: SearchKind::Folder,
                        collection: collection.name.clone(),
                        folder: Some(folder.name.clone()),
                        name: folder_leaf(&folder.name).to_string(),
                        detail: folder.name.clone(),
                    });
                }
            }
            for request in &collection.requests {
                let method = request.method.to_string();
                if contains_ci(&request.name, query)
                    || contains_ci(&request.url, query)
                    || contains_ci(&method, query)
                {
                    hits.push(SearchHit {
                        kind: SearchKind::Request,
                        collection: collection.name.clone(),
                        folder: request
                            .folder
                            .clone()
                            .filter(|folder| !folder.trim().is_empty()),
                        name: request.name.clone(),
                        detail: format!("{method} {}", request.url).trim().to_string(),
                    });
                }
            }
        }
        hits
    }

    fn collection_index(&self, name: &str) -> StoreResult<usize> {
        self.collections
            .iter()
            .position(|collection| eq_ci(&collection.name, name.trim()))
            .ok_or_else(|| StoreError::NotFound {
                what: "Koleksi",
                name: name.trim().to_string(),
            })
    }

    fn environment_index(&self, name: &str) -> StoreResult<usize> {
        self.environments
            .iter()
            .position(|environment| eq_ci(&environment.name, name.trim()))
            .ok_or_else(|| StoreError::NotFound {
                what: "Environment",
                name: name.trim().to_string(),
            })
    }

    fn rewrite_folder_path(
        &mut self,
        collection_index: usize,
        old_path: &str,
        new_path: &str,
    ) -> StoreResult<String> {
        let target = &mut self.collections[collection_index];
        if eq_ci(old_path, new_path) {
            for folder in &mut target.folders {
                if let Some(rewritten) = rewrite_folder_prefix(&folder.name, old_path, new_path) {
                    folder.name = rewritten;
                }
            }
            for request in &mut target.requests {
                if let Some(folder) = &request.folder {
                    if let Some(rewritten) = rewrite_folder_prefix(folder, old_path, new_path) {
                        request.folder = Some(rewritten);
                    }
                }
            }
            return Ok(new_path.to_string());
        }
        if target
            .folders
            .iter()
            .any(|folder| eq_ci(&folder.name, new_path))
        {
            return Err(StoreError::AlreadyExists {
                what: "Folder",
                name: new_path.to_string(),
            });
        }
        for folder in &mut target.folders {
            if let Some(rewritten) = rewrite_folder_prefix(&folder.name, old_path, new_path) {
                folder.name = rewritten;
            }
        }
        for request in &mut target.requests {
            if let Some(folder) = &request.folder {
                if let Some(rewritten) = rewrite_folder_prefix(folder, old_path, new_path) {
                    request.folder = Some(rewritten);
                }
            }
        }
        Ok(new_path.to_string())
    }
}

/// Path kanonis folder yang sudah ada, atau error tidak ditemukan.
fn canonical_folder(collection: &Collection, path: &str) -> StoreResult<String> {
    let normalized = normalize_folder_path(path)?;
    collection
        .folders
        .iter()
        .find(|folder| eq_ci(&folder.name, &normalized))
        .map(|folder| folder.name.clone())
        .ok_or(StoreError::NotFound {
            what: "Folder",
            name: normalized,
        })
}

/// Seperti [`canonical_folder`], tetapi `None` (akar koleksi) lolos.
fn canonical_folder_opt(
    collection: &Collection,
    folder: Option<&str>,
) -> StoreResult<Option<String>> {
    match folder {
        None => Ok(None),
        Some(path) if path.trim().is_empty() => Ok(None),
        Some(path) => canonical_folder(collection, path).map(Some),
    }
}

/// Dua rujukan folder menunjuk tempat yang sama (`None`/kosong = akar).
fn folder_eq(a: Option<&str>, b: Option<&str>) -> bool {
    let a = a.map(str::trim).filter(|folder| !folder.is_empty());
    let b = b.map(str::trim).filter(|folder| !folder.is_empty());
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => eq_ci(a, b),
        _ => false,
    }
}

/// Indeks request bernama `name` di folder itu, atau error.
fn request_index(collection: &Collection, folder: Option<&str>, name: &str) -> StoreResult<usize> {
    collection
        .requests
        .iter()
        .position(|request| {
            eq_ci(&request.name, name.trim()) && folder_eq(request.folder.as_deref(), folder)
        })
        .ok_or_else(|| StoreError::NotFound {
            what: "Request",
            name: name.trim().to_string(),
        })
}

/// Tolak nama request yang sudah dipakai request lain di folder sama.
fn ensure_request_name_free(
    collection: &Collection,
    folder: Option<&str>,
    name: &str,
    except_index: Option<usize>,
) -> StoreResult<()> {
    let clash = collection
        .requests
        .iter()
        .enumerate()
        .any(|(index, request)| {
            Some(index) != except_index
                && eq_ci(&request.name, name)
                && folder_eq(request.folder.as_deref(), folder)
        });
    if clash {
        return Err(StoreError::AlreadyExists {
            what: "Request",
            name: name.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> CollectionStore {
        let mut store = CollectionStore::default();
        store.create_collection("Sawit API").expect("koleksi");
        store
            .create_folder("Sawit API", "Produk/Detail")
            .expect("folder bersarang");
        store
            .create_blank_request("Sawit API", Some("Produk/Detail"), "Ambil Produk")
            .expect("request folder");
        store
            .create_blank_request("Sawit API", None, "Kesehatan")
            .expect("request akar");
        store
    }

    #[test]
    fn koleksi_buat_duplikat_rename_hapus() {
        let mut store = store();
        assert!(matches!(
            store.create_collection("sawit api"),
            Err(StoreError::AlreadyExists { .. })
        ));
        assert!(store.create_collection("  ").is_err());
        assert!(store.create_collection("A/B").is_err());
        assert_eq!(
            store
                .rename_collection("SAWIT API", "Kebun API")
                .expect("rename"),
            "Kebun API"
        );
        assert!(store.collection("Sawit API").is_none());
        let removed = store.delete_collection("Kebun API").expect("hapus");
        assert_eq!(removed.requests.len(), 2);
        assert!(store.delete_collection("Kebun API").is_err());
    }

    #[test]
    fn impor_menormalisasi_folder_dan_request_duplikat() {
        let mut collection = Collection {
            name: " Impor ".to_string(),
            ..Collection::default()
        };
        collection.folders.push(Folder {
            name: "Produk".to_string(),
            ..Folder::default()
        });
        collection.folders.push(Folder {
            name: "produk".to_string(),
            ..Folder::default()
        });
        let mut first = ApiRequest::new("Ambil", Method::Get, "https://contoh.test/1");
        first.folder = Some("produk".to_string());
        let mut second = ApiRequest::new("ambil", Method::Get, "https://contoh.test/2");
        second.folder = Some("Baru/Sub".to_string());
        let third = ApiRequest::new("Ambil", Method::Post, "https://contoh.test/3");
        let fourth = ApiRequest::new("ambil", Method::Post, "https://contoh.test/4");
        collection.requests = vec![first, second, third, fourth];

        let mut store = CollectionStore::default();
        assert_eq!(store.import_collection(collection).expect("impor"), "Impor");
        let imported = store.collection("Impor").expect("ada");
        assert_eq!(imported.folders.len(), 3);
        assert!(imported.folders.iter().any(|folder| folder.name == "Baru"));
        assert_eq!(imported.requests[0].folder.as_deref(), Some("Produk"));
        assert_eq!(imported.requests[1].folder.as_deref(), Some("Baru/Sub"));
        assert_eq!(imported.requests[2].name, "Ambil");
        assert_eq!(imported.requests[3].name, "ambil (2)");
        assert!(store
            .import_collection(Collection {
                name: "impor".to_string(),
                ..Collection::default()
            })
            .is_err());
    }

    #[test]
    fn ekspor_adalah_salinan_bebas() {
        let store = store();
        let mut exported = store.export_collection("sawit api").expect("ekspor");
        exported.name = "Berubah".to_string();
        exported.requests.clear();
        let original = store.collection("Sawit API").expect("asli utuh");
        assert_eq!(original.requests.len(), 2);
        assert!(store.export_collection("Hilang").is_err());
    }

    #[test]
    fn duplikat_koleksi_bernama_unik() {
        let mut store = store();
        assert_eq!(
            store
                .duplicate_collection("Sawit API", None)
                .expect("duplikat"),
            "Sawit API (salinan)"
        );
        assert_eq!(
            store
                .duplicate_collection("Sawit API", None)
                .expect("duplikat lagi"),
            "Sawit API (salinan) (2)"
        );
        assert_eq!(
            store
                .duplicate_collection("Sawit API", Some("Cadangan"))
                .expect("duplikat bernama"),
            "Cadangan"
        );
        assert!(store
            .duplicate_collection("Sawit API", Some("cadangan"))
            .is_err());
        let copy = store.collection("Cadangan").expect("salinan ada");
        assert_eq!(copy.requests.len(), 2);
        assert_eq!(copy.folders.len(), 2);
    }

    #[test]
    fn folder_bersarang_induk_dibuatkan_dan_huruf_induk_dipertahankan() {
        let mut store = store();
        assert_eq!(
            store
                .create_folder("Sawit API", "produk/Galeri/Foto")
                .expect("buat bersarang"),
            "Produk/Galeri/Foto"
        );
        let collection = store.collection("Sawit API").expect("ada");
        assert!(collection
            .folders
            .iter()
            .any(|folder| folder.name == "Produk/Galeri"));
        assert!(store.create_folder("Sawit API", "PRODUK").is_err());
        assert!(store.create_folder("Sawit API", "../keluar").is_err());
        assert!(store.create_folder("Hilang", "X").is_err());
    }

    #[test]
    fn rename_dan_pindah_folder_mengikuti_turunan_dan_request() {
        let mut store = store();
        assert_eq!(
            store
                .rename_folder("Sawit API", "produk", "Katalog")
                .expect("rename folder"),
            "Katalog"
        );
        let request = store
            .request("Sawit API", Some("Katalog/Detail"), "Ambil Produk")
            .expect("request ikut pindah path");
        assert_eq!(request.folder.as_deref(), Some("Katalog/Detail"));

        store.create_folder("Sawit API", "Arsip").expect("arsip");
        assert_eq!(
            store
                .move_folder("Sawit API", "Katalog/Detail", Some("Arsip"))
                .expect("pindah folder"),
            "Arsip/Detail"
        );
        assert!(store.folder("Sawit API", "Katalog/Detail").is_none());
        assert!(store
            .request("Sawit API", Some("Arsip/Detail"), "Ambil Produk")
            .is_some());
        assert!(store
            .move_folder("Sawit API", "Arsip", Some("Arsip/Detail"))
            .is_err());
        assert_eq!(
            store
                .move_folder("Sawit API", "Arsip/Detail", None)
                .expect("pindah ke akar"),
            "Detail"
        );
    }

    #[test]
    fn hapus_folder_request_naik_ke_akar() {
        let mut store = store();
        let removed = store.delete_folder("Sawit API", "Produk").expect("hapus");
        assert_eq!(removed.name, "Produk");
        let collection = store.collection("Sawit API").expect("ada");
        assert_eq!(collection.folders.len(), 0);
        let request = store
            .request("Sawit API", None, "Ambil Produk")
            .expect("request selamat di akar");
        assert!(request.folder.is_none());
        assert!(store.delete_folder("Sawit API", "Produk").is_err());
    }

    #[test]
    fn request_nama_sama_beda_folder_boleh_sama_folder_tidak() {
        let mut store = store();
        store
            .create_blank_request("Sawit API", None, "Ambil Produk")
            .expect("nama sama di akar boleh");
        assert!(store
            .create_blank_request("Sawit API", Some("Produk/Detail"), "ambil produk")
            .is_err());
        assert!(store
            .create_blank_request("Sawit API", Some("Tidak/Ada"), "X")
            .is_err());
        assert!(store.create_blank_request("Sawit API", None, " ").is_err());
    }

    #[test]
    fn request_rename_duplikat_pindah_hapus() {
        let mut store = store();
        store.create_collection("Lain").expect("koleksi lain");
        assert_eq!(
            store
                .duplicate_request("Sawit API", Some("Produk/Detail"), "Ambil Produk", None)
                .expect("duplikat"),
            "Ambil Produk (salinan)"
        );
        let collection = store.collection("Sawit API").expect("ada");
        assert_eq!(collection.requests[1].name, "Ambil Produk (salinan)");

        assert_eq!(
            store
                .rename_request("Sawit API", None, "Kesehatan", "Ping")
                .expect("rename"),
            "Ping"
        );
        assert_eq!(
            store
                .move_request("Sawit API", None, "Ping", Some("Produk"))
                .expect("pindah folder"),
            "Ping"
        );
        assert_eq!(
            store
                .move_request_to_collection("Sawit API", Some("Produk"), "Ping", "Lain", None)
                .expect("pindah koleksi"),
            "Ping"
        );
        assert!(store.request("Lain", None, "Ping").is_some());
        assert!(store.request("Sawit API", Some("Produk"), "Ping").is_none());

        store
            .create_blank_request("Sawit API", None, "Ping")
            .expect("ping lain");
        assert!(store
            .move_request_to_collection("Sawit API", None, "Ping", "Lain", None)
            .is_err());

        let removed = store
            .delete_request("Lain", None, "ping")
            .expect("hapus request");
        assert_eq!(removed.name, "Ping");
        assert!(store.delete_request("Lain", None, "Ping").is_err());
    }

    #[test]
    fn environment_buat_pilih_rename_hapus() {
        let mut store = store();
        store.create_environment("Lokal").expect("env lokal");
        store.create_environment("Produksi").expect("env produksi");
        assert!(store.create_environment("lokal").is_err());
        assert_eq!(store.active_environment_name(), None);
        assert_eq!(
            store.select_environment(Some("produksi")).expect("pilih"),
            Some("Produksi".to_string())
        );
        assert_eq!(
            store
                .rename_environment("Produksi", "Live")
                .expect("rename env"),
            "Live"
        );
        assert_eq!(store.active_environment_name(), Some("Live"));
        assert!(store.select_environment(Some("Hantu")).is_err());
        store.delete_environment("Live").expect("hapus env aktif");
        assert_eq!(store.active_environment_name(), None);
        assert_eq!(store.select_environment(None).expect("kosongkan"), None);
        assert!(store.delete_environment("Live").is_err());
    }

    #[test]
    fn pencarian_lintas_koleksi_folder_request_tidak_peka_huruf() {
        let mut store = store();
        store
            .create_request(
                "Sawit API",
                None,
                ApiRequest::new("Kirim Panen", Method::Post, "https://api.sawit.test/panen"),
            )
            .expect("request url");
        assert_eq!(store.search("   ").len(), 0);

        let hits = store.search("PRODUK");
        let kinds: Vec<SearchKind> = hits.iter().map(|hit| hit.kind).collect();
        assert_eq!(
            kinds,
            [SearchKind::Folder, SearchKind::Folder, SearchKind::Request]
        );
        assert_eq!(hits[0].name, "Produk");
        assert_eq!(hits[1].folder.as_deref(), Some("Produk/Detail"));
        assert_eq!(hits[2].name, "Ambil Produk");

        let by_collection = store.search("sawit");
        assert_eq!(by_collection[0].kind, SearchKind::Collection);
        assert!(by_collection
            .iter()
            .any(|hit| hit.kind == SearchKind::Request && hit.name == "Kirim Panen"));

        let by_method = store.search("post");
        assert_eq!(by_method.len(), 1);
        assert_eq!(by_method[0].detail, "POST https://api.sawit.test/panen");
    }

    #[test]
    fn set_all_mempertahankan_pilihan_environment_yang_masih_ada() {
        let mut store = store();
        store.create_environment("Lokal").expect("env");
        store.select_environment(Some("Lokal")).expect("pilih");
        store.set_all(Vec::new(), vec![Environment::new("lokal")]);
        assert_eq!(store.active_environment_name(), Some("lokal"));
        store.set_all(Vec::new(), Vec::new());
        assert_eq!(store.active_environment_name(), None);
    }
}
