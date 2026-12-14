//! state: logika manajemen murni aplikasi (tanpa GPUI, tanpa I/O).
//!
//! Tiga store kecil di atas model domain:
//! - [`WorkspaceStore`] — registry workspace + daftar terakhir dibuka (MRU).
//! - [`CollectionStore`] — koleksi, folder bersarang, request, environment,
//!   dan pencarian lintas ketiganya.
//! - [`DocumentStore`] — dokumen/tab request yang sedang terbuka.
//!
//! [`StateStore`] menggabungkan ketiganya dan menjaga dokumen terbuka
//! tetap sinkron saat koleksi/folder/request diganti nama, dipindah,
//! atau dihapus. Persistensi (file YAML) adalah urusan lapisan storage;
//! store ini hanya memegang data di memori dan memvalidasi aturan
//! manajemennya. Identitas semua entitas adalah nama/path-nya
//! (perbandingan tidak peka huruf besar/kecil).

pub(crate) mod collections;
pub(crate) mod document;
pub(crate) mod workspace;

pub(crate) use collections::CollectionStore;
pub(crate) use document::{DocumentOrigin, DocumentStore};
pub(crate) use workspace::WorkspaceStore;

use std::fmt;

use domain::models::{ApiRequest, Collection, Environment, Folder};
use domain::workspace::WorkspaceRegistry;

/// Hasil operasi store; error-nya selalu [`StoreError`] berbahasa Indonesia.
pub(crate) type StoreResult<T> = Result<T, StoreError>;

/// Error manajemen state, siap ditampilkan ke pengguna apa adanya.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StoreError {
    /// Nama kosong setelah dipangkas spasi, mis. nama koleksi kosong.
    EmptyName(&'static str),
    /// Nama mengandung karakter yang tidak diizinkan untuk identitasnya.
    InvalidName {
        what: &'static str,
        name: String,
        reason: &'static str,
    },
    /// Entitas bernama sama (tidak peka huruf) sudah ada.
    AlreadyExists { what: &'static str, name: String },
    /// Entitas yang dirujuk tidak ditemukan.
    NotFound { what: &'static str, name: String },
    /// Path folder tidak valid, mis. mengandung segmen `.` atau `..`.
    InvalidPath(String),
    /// Operasi ditolak aturan manajemen, pesan sudah lengkap.
    InvalidOperation(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::EmptyName(what) => write!(f, "Nama {what} tidak boleh kosong"),
            StoreError::InvalidName { what, name, reason } => {
                write!(f, "Nama {what} '{name}' tidak valid: {reason}")
            }
            StoreError::AlreadyExists { what, name } => {
                write!(f, "{what} '{name}' sudah ada")
            }
            StoreError::NotFound { what, name } => {
                write!(f, "{what} '{name}' tidak ditemukan")
            }
            StoreError::InvalidPath(path) => write!(f, "Path folder '{path}' tidak valid"),
            StoreError::InvalidOperation(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<StoreError> for String {
    fn from(error: StoreError) -> Self {
        error.to_string()
    }
}

/// Bandingkan dua nama tanpa peka huruf besar/kecil (Unicode).
pub(crate) fn eq_ci(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Apakah `haystack` mengandung `needle` tanpa peka huruf besar/kecil.
pub(crate) fn contains_ci(haystack: &str, needle: &str) -> bool {
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

/// Pangkas spasi nama dan tolak nama kosong / mengandung karakter kontrol.
pub(crate) fn clean_name(what: &'static str, raw: &str) -> StoreResult<String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(StoreError::EmptyName(what));
    }
    if name.chars().any(char::is_control) {
        return Err(StoreError::InvalidName {
            what,
            name: name.to_string(),
            reason: "mengandung karakter kontrol",
        });
    }
    Ok(name.to_string())
}

/// Seperti [`clean_name`], tetapi nama daun (koleksi/request/environment/
/// folder) juga tidak boleh mengandung pemisah path karena identitasnya
/// adalah nama/path itu sendiri.
pub(crate) fn clean_leaf_name(what: &'static str, raw: &str) -> StoreResult<String> {
    let name = clean_name(what, raw)?;
    if name.contains('/') || name.contains('\\') {
        return Err(StoreError::InvalidName {
            what,
            name,
            reason: "tidak boleh mengandung '/' atau '\\'",
        });
    }
    Ok(name)
}

/// Normalisasi path folder `A/B/C`: spasi tiap segmen dipangkas, segmen
/// kosong (slash berlebih) dibuang, segmen `.`/`..` ditolak.
pub(crate) fn normalize_folder_path(raw: &str) -> StoreResult<String> {
    let mut segments = Vec::new();
    for segment in raw.split('/') {
        let segment = segment.trim();
        if segment.is_empty() {
            continue;
        }
        if segment == "." || segment == ".." || segment.contains('\\') {
            return Err(StoreError::InvalidPath(raw.trim().to_string()));
        }
        if segment.chars().any(char::is_control) {
            return Err(StoreError::InvalidPath(raw.trim().to_string()));
        }
        segments.push(segment);
    }
    if segments.is_empty() {
        return Err(StoreError::EmptyName("folder"));
    }
    Ok(segments.join("/"))
}

/// Apakah `path` adalah `ancestor` itu sendiri atau folder di bawahnya
/// (per segmen, tidak peka huruf).
pub(crate) fn is_same_or_descendant(path: &str, ancestor: &str) -> bool {
    let path_segments: Vec<&str> = path.split('/').collect();
    let ancestor_segments: Vec<&str> = ancestor.split('/').collect();
    path_segments.len() >= ancestor_segments.len()
        && path_segments
            .iter()
            .zip(&ancestor_segments)
            .all(|(segment, expected)| eq_ci(segment, expected))
}

/// Tulis ulang awalan path folder: `old`/`old/...` menjadi
/// `new`/`new/...`, sisa segmen dipertahankan apa adanya.
/// Mengembalikan `None` bila `path` tidak berada di bawah `old`.
pub(crate) fn rewrite_folder_prefix(path: &str, old: &str, new: &str) -> Option<String> {
    if !is_same_or_descendant(path, old) {
        return None;
    }
    let rest: Vec<&str> = path.split('/').skip(old.split('/').count()).collect();
    if rest.is_empty() {
        Some(new.to_string())
    } else {
        Some(format!("{new}/{}", rest.join("/")))
    }
}

/// Nama bebas pertama dari `base`: `base`, `base (2)`, `base (3)`, ...
pub(crate) fn unique_name(base: &str, exists: impl Fn(&str) -> bool) -> String {
    if !exists(base) {
        return base.to_string();
    }
    for index in 2.. {
        let candidate = format!("{base} ({index})");
        if !exists(&candidate) {
            return candidate;
        }
    }
    unreachable!("deret akhiran nama tidak berujung")
}

/// Gabungan ketiga store + operasi lintas store yang menjaga dokumen
/// terbuka tetap menunjuk entitas yang benar setelah rename/move/delete.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct StateStore {
    pub(crate) workspace: WorkspaceStore,
    pub(crate) collections: CollectionStore,
    pub(crate) documents: DocumentStore,
}

impl StateStore {
    /// Rakit store dari data yang sudah dimuat lapisan storage.
    pub(crate) fn new(
        registry: WorkspaceRegistry,
        collections: Vec<Collection>,
        environments: Vec<Environment>,
    ) -> Self {
        Self {
            workspace: WorkspaceStore::new(registry),
            collections: CollectionStore::new(collections, environments),
            documents: DocumentStore::default(),
        }
    }

    /// Ganti isi koleksi/environment (mis. setelah pindah workspace atau
    /// muat ulang dari disk) dan tutup semua dokumen terbuka, karena
    /// asal dokumen lama tidak berlaku lagi untuk data baru.
    pub(crate) fn load_workspace_data(
        &mut self,
        collections: Vec<Collection>,
        environments: Vec<Environment>,
    ) {
        self.collections.set_all(collections, environments);
        self.documents.clear();
    }

    /// Buka request sebagai dokumen (tab); request yang sama yang sudah
    /// terbuka cukup difokuskan, suntingan yang belum disimpan tidak
    /// ditimpa. Mengembalikan indeks dokumen aktif.
    pub(crate) fn open_request_document(
        &mut self,
        collection: &str,
        folder: Option<&str>,
        name: &str,
    ) -> StoreResult<usize> {
        let collection_name = self
            .collections
            .collection(collection)
            .map(|found| found.name.clone())
            .ok_or_else(|| StoreError::NotFound {
                what: "Koleksi",
                name: collection.trim().to_string(),
            })?;
        let request = self
            .collections
            .request(collection, folder, name)
            .cloned()
            .ok_or_else(|| StoreError::NotFound {
                what: "Request",
                name: name.trim().to_string(),
            })?;
        let origin = DocumentOrigin::new(
            collection_name,
            request.folder.clone(),
            request.name.clone(),
        );
        Ok(self.documents.open(origin, request))
    }

    /// Ganti nama koleksi; dokumen terbuka dari koleksi itu ikut berganti asal.
    pub(crate) fn rename_collection(&mut self, old: &str, new: &str) -> StoreResult<String> {
        let renamed = self.collections.rename_collection(old, new)?;
        self.documents.on_collection_renamed(old, &renamed);
        Ok(renamed)
    }

    /// Hapus koleksi; dokumen terbukanya dilepas asalnya (tab tetap ada
    /// sebagai salinan belum tersimpan, tidak ikut terhapus).
    pub(crate) fn delete_collection(&mut self, name: &str) -> StoreResult<Collection> {
        let removed = self.collections.delete_collection(name)?;
        self.documents.on_collection_deleted(&removed.name);
        Ok(removed)
    }

    /// Ganti nama daun folder; path turunan dan dokumen terbuka ikut berubah.
    pub(crate) fn rename_folder(
        &mut self,
        collection: &str,
        path: &str,
        new_name: &str,
    ) -> StoreResult<String> {
        let old_path = self.canonical_folder_path(collection, path)?;
        let new_path = self.collections.rename_folder(collection, path, new_name)?;
        self.documents
            .on_folder_path_changed(collection, &old_path, &new_path);
        Ok(new_path)
    }

    /// Pindah folder ke induk lain (`None` = akar koleksi); dokumen
    /// terbuka di bawahnya ikut berpindah asal.
    pub(crate) fn move_folder(
        &mut self,
        collection: &str,
        path: &str,
        new_parent: Option<&str>,
    ) -> StoreResult<String> {
        let old_path = self.canonical_folder_path(collection, path)?;
        let new_path = self.collections.move_folder(collection, path, new_parent)?;
        self.documents
            .on_folder_path_changed(collection, &old_path, &new_path);
        Ok(new_path)
    }

    /// Hapus folder beserta subfoldernya; request di dalamnya naik ke
    /// akar koleksi (tidak ikut terhapus), dokumen terbuka menyesuaikan.
    pub(crate) fn delete_folder(&mut self, collection: &str, path: &str) -> StoreResult<Folder> {
        let removed = self.collections.delete_folder(collection, path)?;
        self.documents.on_folder_deleted(collection, &removed.name);
        Ok(removed)
    }

    /// Ganti nama request; dokumen terbukanya ikut berganti nama.
    pub(crate) fn rename_request(
        &mut self,
        collection: &str,
        folder: Option<&str>,
        old: &str,
        new: &str,
    ) -> StoreResult<String> {
        let renamed = self
            .collections
            .rename_request(collection, folder, old, new)?;
        self.documents
            .on_request_renamed(collection, folder, old, &renamed);
        Ok(renamed)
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

    /// Pindah request ke koleksi (dan folder) lain; dokumen terbukanya
    /// ikut berpindah asal.
    pub(crate) fn move_request_to_collection(
        &mut self,
        from_collection: &str,
        from_folder: Option<&str>,
        name: &str,
        to_collection: &str,
        to_folder: Option<&str>,
    ) -> StoreResult<String> {
        let moved = self.collections.move_request_to_collection(
            from_collection,
            from_folder,
            name,
            to_collection,
            to_folder,
        )?;
        let destination_folder = self
            .collections
            .request(to_collection, to_folder, &moved)
            .and_then(|request| request.folder.clone());
        self.documents.on_request_moved(
            from_collection,
            from_folder,
            &moved,
            to_collection,
            destination_folder.as_deref(),
        );
        Ok(moved)
    }

    /// Hapus request; dokumen terbukanya dilepas asalnya (tab tetap ada
    /// sebagai salinan belum tersimpan).
    pub(crate) fn delete_request(
        &mut self,
        collection: &str,
        folder: Option<&str>,
        name: &str,
    ) -> StoreResult<ApiRequest> {
        let removed = self.collections.delete_request(collection, folder, name)?;
        self.documents
            .on_request_deleted(collection, folder, &removed.name);
        Ok(removed)
    }

    fn canonical_folder_path(&self, collection: &str, path: &str) -> StoreResult<String> {
        self.collections
            .folder(collection, path)
            .map(|folder| folder.name.clone())
            .ok_or_else(|| StoreError::NotFound {
                what: "Folder",
                name: path.trim().to_string(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::models::Method;

    fn store_with_request() -> StateStore {
        let mut store = StateStore::default();
        store
            .collections
            .create_collection("Sawit API")
            .expect("buat koleksi");
        store
            .collections
            .create_folder("Sawit API", "Produk/Detail")
            .expect("buat folder");
        store
            .collections
            .create_blank_request("Sawit API", Some("Produk/Detail"), "Ambil Produk")
            .expect("buat request");
        store
    }

    #[test]
    fn error_berbahasa_indonesia_dan_bisa_jadi_string() {
        let error = StoreError::NotFound {
            what: "Koleksi",
            name: "Hilang".to_string(),
        };
        assert_eq!(error.to_string(), "Koleksi 'Hilang' tidak ditemukan");
        let text: String = StoreError::EmptyName("request").into();
        assert_eq!(text, "Nama request tidak boleh kosong");
    }

    #[test]
    fn helper_path_folder() {
        assert_eq!(
            normalize_folder_path(" Produk // Detail ").expect("normal"),
            "Produk/Detail"
        );
        assert!(normalize_folder_path("../keluar").is_err());
        assert!(normalize_folder_path("  ").is_err());
        assert!(is_same_or_descendant("produk/detail/x", "Produk"));
        assert!(!is_same_or_descendant("ProdukLain", "Produk"));
        assert_eq!(
            rewrite_folder_prefix("Produk/Detail/X", "produk", "Katalog"),
            Some("Katalog/Detail/X".to_string())
        );
        assert_eq!(rewrite_folder_prefix("Lain", "Produk", "Katalog"), None);
    }

    #[test]
    fn buka_dokumen_dan_rename_koleksi_mengikuti() {
        let mut store = store_with_request();
        let index = store
            .open_request_document("sawit api", Some("produk/detail"), "ambil produk")
            .expect("buka dokumen");
        assert_eq!(index, 0);
        let again = store
            .open_request_document("Sawit API", Some("Produk/Detail"), "Ambil Produk")
            .expect("buka lagi");
        assert_eq!(again, 0);
        assert_eq!(store.documents.len(), 1);

        store
            .rename_collection("Sawit API", "Kebun API")
            .expect("rename koleksi");
        let origin = store.documents.active().expect("aktif").origin.clone();
        assert_eq!(
            origin.expect("punya asal").collection,
            "Kebun API".to_string()
        );
    }

    #[test]
    fn rename_folder_dan_request_mengikuti_dokumen() {
        let mut store = store_with_request();
        store
            .open_request_document("Sawit API", Some("Produk/Detail"), "Ambil Produk")
            .expect("buka");
        store
            .rename_folder("Sawit API", "Produk", "Katalog")
            .expect("rename folder");
        store
            .rename_request(
                "Sawit API",
                Some("Katalog/Detail"),
                "Ambil Produk",
                "Detail Produk",
            )
            .expect("rename request");
        let document = store.documents.active().expect("aktif");
        let origin = document.origin.clone().expect("punya asal");
        assert_eq!(origin.folder.as_deref(), Some("Katalog/Detail"));
        assert_eq!(origin.request_name, "Detail Produk");
        assert_eq!(document.request.name, "Detail Produk");
    }

    #[test]
    fn hapus_request_melepas_asal_dokumen_tanpa_menghapus_tab() {
        let mut store = store_with_request();
        store
            .open_request_document("Sawit API", Some("Produk/Detail"), "Ambil Produk")
            .expect("buka");
        store
            .delete_request("Sawit API", Some("Produk/Detail"), "Ambil Produk")
            .expect("hapus request");
        let document = store.documents.active().expect("tab tetap ada");
        assert!(document.origin.is_none());
        assert!(document.dirty);
        assert_eq!(document.request.method, Method::Get);
    }

    #[test]
    fn muat_data_workspace_menutup_dokumen() {
        let mut store = store_with_request();
        store
            .open_request_document("Sawit API", Some("Produk/Detail"), "Ambil Produk")
            .expect("buka");
        store.load_workspace_data(Vec::new(), Vec::new());
        assert!(store.documents.is_empty());
        assert_eq!(store.collections.collections().len(), 0);
    }
}
