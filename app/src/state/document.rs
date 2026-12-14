//! Dokumen terbuka: tab request yang sedang disunting, asal
//! (koleksi/folder/nama) tiap tab, status belum tersimpan, dan tab
//! tertutup yang bisa dibuka lagi. Murni logika daftar — rendering
//! tab dan editor adalah urusan GPUI di lapisan shell.

use domain::models::ApiRequest;

use super::{eq_ci, is_same_or_descendant, rewrite_folder_prefix, StoreError, StoreResult};

/// Batas tab tertutup yang diingat untuk dibuka lagi.
pub(crate) const MAX_CLOSED_DOCUMENTS: usize = 10;

/// Asal dokumen: request mana di koleksi mana yang sedang dibuka.
/// Identitasnya nama/path, sama seperti di [`super::CollectionStore`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DocumentOrigin {
    pub(crate) collection: String,
    /// Path folder request, `None` bila di akar koleksi.
    pub(crate) folder: Option<String>,
    pub(crate) request_name: String,
}

impl DocumentOrigin {
    /// Buat asal dokumen; folder kosong dianggap akar koleksi.
    pub(crate) fn new(
        collection: impl Into<String>,
        folder: Option<String>,
        request_name: impl Into<String>,
    ) -> Self {
        Self {
            collection: collection.into(),
            folder: folder.filter(|folder| !folder.trim().is_empty()),
            request_name: request_name.into(),
        }
    }

    /// Id stabil dokumen dari asalnya (untuk kunci tab/deep link),
    /// tidak peka huruf agar rename huruf saja tidak mengganti tab.
    pub(crate) fn id(&self) -> String {
        format!(
            "{}\u{1f}{}\u{1f}{}",
            self.collection.to_lowercase(),
            self.folder.as_deref().unwrap_or_default().to_lowercase(),
            self.request_name.to_lowercase()
        )
    }

    fn matches(&self, collection: &str, folder: Option<&str>, request_name: &str) -> bool {
        eq_ci(&self.collection, collection)
            && folder_eq(self.folder.as_deref(), folder)
            && eq_ci(&self.request_name, request_name)
    }
}

/// Satu tab request terbuka.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Document {
    /// Id stabil tab: dari asal dokumen, atau `baru-<n>` untuk tab
    /// yang belum punya asal.
    pub(crate) id: String,
    /// Asal request; `None` untuk tab baru / tab yang asalnya sudah
    /// dihapus (isinya tetap ada sebagai salinan belum tersimpan).
    pub(crate) origin: Option<DocumentOrigin>,
    /// Snapshot request yang sedang disunting.
    pub(crate) request: ApiRequest,
    /// Ada suntingan yang belum disimpan ke koleksinya.
    pub(crate) dirty: bool,
}

impl Document {
    /// Judul tab (nama request saat ini).
    pub(crate) fn title(&self) -> &str {
        &self.request.name
    }
}

/// Store dokumen terbuka + tab tertutup terakhir.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct DocumentStore {
    documents: Vec<Document>,
    active: Option<usize>,
    closed: Vec<Document>,
    next_untitled: usize,
}

impl DocumentStore {
    /// Semua dokumen terbuka, urutan tab.
    pub(crate) fn documents(&self) -> &[Document] {
        &self.documents
    }

    /// Jumlah dokumen terbuka.
    pub(crate) fn len(&self) -> usize {
        self.documents.len()
    }

    /// Apakah tidak ada dokumen terbuka.
    pub(crate) fn is_empty(&self) -> bool {
        self.documents.is_empty()
    }

    /// Indeks dokumen aktif, bila ada.
    pub(crate) fn active_index(&self) -> Option<usize> {
        self.active
    }

    /// Dokumen aktif, bila ada.
    pub(crate) fn active(&self) -> Option<&Document> {
        self.active.and_then(|index| self.documents.get(index))
    }

    /// Dokumen aktif yang bisa disunting.
    pub(crate) fn active_mut(&mut self) -> Option<&mut Document> {
        let index = self.active?;
        self.documents.get_mut(index)
    }

    /// Dokumen pada indeks tab tertentu.
    pub(crate) fn get(&self, index: usize) -> Option<&Document> {
        self.documents.get(index)
    }

    /// Dokumen pada indeks tab tertentu, bisa disunting.
    pub(crate) fn get_mut(&mut self, index: usize) -> Option<&mut Document> {
        self.documents.get_mut(index)
    }

    /// Cari indeks dokumen dari request tertentu (tidak peka huruf).
    pub(crate) fn index_of(
        &self,
        collection: &str,
        folder: Option<&str>,
        request_name: &str,
    ) -> Option<usize> {
        self.documents.iter().position(|document| {
            document
                .origin
                .as_ref()
                .is_some_and(|origin| origin.matches(collection, folder, request_name))
        })
    }

    /// Buka request sebagai dokumen dan jadikan aktif. Bila request
    /// yang sama sudah terbuka, tab itu cukup difokuskan dan isi/
    /// suntingannya tidak ditimpa snapshot baru. Mengembalikan
    /// indeks dokumennya.
    pub(crate) fn open(&mut self, origin: DocumentOrigin, request: ApiRequest) -> usize {
        if let Some(index) = self.index_of(
            &origin.collection,
            origin.folder.as_deref(),
            &origin.request_name,
        ) {
            self.active = Some(index);
            return index;
        }
        let id = origin.id();
        self.documents.push(Document {
            id,
            origin: Some(origin),
            request,
            dirty: false,
        });
        let index = self.documents.len() - 1;
        self.active = Some(index);
        index
    }

    /// Buka tab baru tanpa asal (request baru yang belum disimpan ke
    /// koleksi mana pun); selalu tab baru, ditandai belum tersimpan.
    pub(crate) fn open_untitled(&mut self, request: ApiRequest) -> usize {
        let id = self.fresh_untitled_id();
        self.documents.push(Document {
            id,
            origin: None,
            request,
            dirty: true,
        });
        let index = self.documents.len() - 1;
        self.active = Some(index);
        index
    }

    /// Jadikan dokumen pada indeks itu aktif.
    pub(crate) fn activate(&mut self, index: usize) -> StoreResult<()> {
        if index >= self.documents.len() {
            return Err(missing_document(index));
        }
        self.active = Some(index);
        Ok(())
    }

    /// Tutup dokumen; tab tetangganya menjadi aktif dan dokumen yang
    /// tertutup diingat untuk [`DocumentStore::reopen_closed`].
    /// Mengembalikan dokumen yang tertutup.
    pub(crate) fn close(&mut self, index: usize) -> StoreResult<Document> {
        if index >= self.documents.len() {
            return Err(missing_document(index));
        }
        let removed = self.documents.remove(index);
        self.active = if self.documents.is_empty() {
            None
        } else {
            match self.active {
                Some(active) if active > index => Some(active - 1),
                Some(active) if active == index => Some(index.min(self.documents.len() - 1)),
                other => other,
            }
        };
        self.closed.push(removed.clone());
        if self.closed.len() > MAX_CLOSED_DOCUMENTS {
            let excess = self.closed.len() - MAX_CLOSED_DOCUMENTS;
            self.closed.drain(..excess);
        }
        Ok(removed)
    }

    /// Tutup dokumen aktif, bila ada.
    pub(crate) fn close_active(&mut self) -> Option<Document> {
        let index = self.active?;
        self.close(index).ok()
    }

    /// Buka lagi tab tertutup terakhir. Bila request-nya ternyata
    /// sudah terbuka lagi, tab yang ada cukup difokuskan.
    /// Mengembalikan indeks dokumennya, `None` bila tidak ada riwayat.
    pub(crate) fn reopen_closed(&mut self) -> Option<usize> {
        let document = self.closed.pop()?;
        if let Some(origin) = &document.origin {
            if let Some(index) = self.index_of(
                &origin.collection,
                origin.folder.as_deref(),
                &origin.request_name,
            ) {
                self.active = Some(index);
                return Some(index);
            }
        }
        self.documents.push(document);
        let index = self.documents.len() - 1;
        self.active = Some(index);
        Some(index)
    }

    /// Ganti isi dokumen dari editor; ditandai belum tersimpan.
    /// Asal dokumen baru mengikuti setelah [`DocumentStore::mark_saved`].
    pub(crate) fn update_request(&mut self, index: usize, request: ApiRequest) -> StoreResult<()> {
        let document = self
            .documents
            .get_mut(index)
            .ok_or_else(|| missing_document(index))?;
        document.request = request;
        document.dirty = true;
        Ok(())
    }

    /// Tandai dokumen sudah disimpan ke koleksinya; asal dan id tab
    /// diselaraskan dengan nama/folder request saat ini.
    pub(crate) fn mark_saved(&mut self, index: usize) -> StoreResult<()> {
        let document = self
            .documents
            .get_mut(index)
            .ok_or_else(|| missing_document(index))?;
        document.dirty = false;
        if let Some(origin) = &mut document.origin {
            origin.request_name.clone_from(&document.request.name);
            origin.folder = document
                .request
                .folder
                .clone()
                .filter(|folder| !folder.trim().is_empty());
            document.id = origin.id();
        }
        Ok(())
    }

    /// Pasang/lepas asal dokumen (mis. setelah simpan-sebagai ke
    /// koleksi). Melepas asal mempertahankan id tab saat ini.
    pub(crate) fn set_origin(
        &mut self,
        index: usize,
        origin: Option<DocumentOrigin>,
    ) -> StoreResult<()> {
        let document = self
            .documents
            .get_mut(index)
            .ok_or_else(|| missing_document(index))?;
        if let Some(origin) = &origin {
            document.id = origin.id();
        }
        document.origin = origin;
        Ok(())
    }

    /// Apakah ada dokumen dengan suntingan belum tersimpan.
    pub(crate) fn any_dirty(&self) -> bool {
        self.documents.iter().any(|document| document.dirty)
    }

    /// Jumlah dokumen dengan suntingan belum tersimpan.
    pub(crate) fn dirty_count(&self) -> usize {
        self.documents
            .iter()
            .filter(|document| document.dirty)
            .count()
    }

    /// Tutup semua dokumen dan lupakan tab tertutup (pindah workspace).
    /// Penomoran tab baru tetap berlanjut agar id tidak dipakai ulang.
    pub(crate) fn clear(&mut self) {
        self.documents.clear();
        self.closed.clear();
        self.active = None;
    }

    /// Koleksi diganti nama: asal dokumen dari koleksi itu mengikuti.
    pub(crate) fn on_collection_renamed(&mut self, old: &str, new: &str) {
        for document in &mut self.documents {
            if let Some(origin) = &mut document.origin {
                if eq_ci(&origin.collection, old) {
                    origin.collection = new.to_string();
                    document.id = origin.id();
                }
            }
        }
    }

    /// Koleksi dihapus: dokumennya dilepas asalnya, tab dan isinya
    /// tetap ada sebagai salinan belum tersimpan.
    pub(crate) fn on_collection_deleted(&mut self, name: &str) {
        for index in 0..self.documents.len() {
            let matches = self.documents[index]
                .origin
                .as_ref()
                .is_some_and(|origin| eq_ci(&origin.collection, name));
            if matches {
                self.detach(index);
            }
        }
    }

    /// Path folder berubah (rename/pindah): asal dan snapshot folder
    /// dokumen di bawahnya mengikuti path baru.
    pub(crate) fn on_folder_path_changed(
        &mut self,
        collection: &str,
        old_path: &str,
        new_path: &str,
    ) {
        for document in &mut self.documents {
            let Some(origin) = &mut document.origin else {
                continue;
            };
            if !eq_ci(&origin.collection, collection) {
                continue;
            }
            if let Some(folder) = &origin.folder {
                if let Some(rewritten) = rewrite_folder_prefix(folder, old_path, new_path) {
                    origin.folder = Some(rewritten);
                    document.id = origin.id();
                }
            }
            if let Some(folder) = &document.request.folder {
                if let Some(rewritten) = rewrite_folder_prefix(folder, old_path, new_path) {
                    document.request.folder = Some(rewritten);
                }
            }
        }
    }

    /// Folder dihapus: dokumen di dalamnya naik ke akar koleksi,
    /// sama seperti request-nya di store koleksi.
    pub(crate) fn on_folder_deleted(&mut self, collection: &str, path: &str) {
        for document in &mut self.documents {
            let Some(origin) = &mut document.origin else {
                continue;
            };
            if !eq_ci(&origin.collection, collection) {
                continue;
            }
            if origin
                .folder
                .as_deref()
                .is_some_and(|folder| is_same_or_descendant(folder, path))
            {
                origin.folder = None;
                document.id = origin.id();
            }
            if document
                .request
                .folder
                .as_deref()
                .is_some_and(|folder| is_same_or_descendant(folder, path))
            {
                document.request.folder = None;
            }
        }
    }

    /// Request diganti nama: asal dan judul tab dokumennya mengikuti.
    pub(crate) fn on_request_renamed(
        &mut self,
        collection: &str,
        folder: Option<&str>,
        old: &str,
        new: &str,
    ) {
        for document in &mut self.documents {
            let Some(origin) = &mut document.origin else {
                continue;
            };
            if origin.matches(collection, folder, old) {
                origin.request_name = new.to_string();
                document.id = origin.id();
                if eq_ci(&document.request.name, old) {
                    document.request.name = new.to_string();
                }
            }
        }
    }

    /// Request dipindah koleksi/folder: asal dokumennya mengikuti.
    pub(crate) fn on_request_moved(
        &mut self,
        from_collection: &str,
        from_folder: Option<&str>,
        name: &str,
        to_collection: &str,
        to_folder: Option<&str>,
    ) {
        for document in &mut self.documents {
            let Some(origin) = &mut document.origin else {
                continue;
            };
            if origin.matches(from_collection, from_folder, name) {
                origin.collection = to_collection.to_string();
                origin.folder = to_folder
                    .map(str::to_string)
                    .filter(|folder| !folder.trim().is_empty());
                document.id = origin.id();
                document.request.folder = origin.folder.clone();
            }
        }
    }

    /// Request dihapus: dokumennya dilepas asalnya, tab dan isinya
    /// tetap ada sebagai salinan belum tersimpan.
    pub(crate) fn on_request_deleted(
        &mut self,
        collection: &str,
        folder: Option<&str>,
        name: &str,
    ) {
        for index in 0..self.documents.len() {
            let matches = self.documents[index]
                .origin
                .as_ref()
                .is_some_and(|origin| origin.matches(collection, folder, name));
            if matches {
                self.detach(index);
            }
        }
    }

    fn detach(&mut self, index: usize) {
        let id = self.fresh_untitled_id();
        let document = &mut self.documents[index];
        document.origin = None;
        document.id = id;
        document.dirty = true;
    }

    fn fresh_untitled_id(&mut self) -> String {
        self.next_untitled += 1;
        format!("baru-{}", self.next_untitled)
    }
}

fn missing_document(index: usize) -> StoreError {
    StoreError::InvalidOperation(format!("Dokumen pada indeks {index} tidak ditemukan"))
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

#[cfg(test)]
mod tests {
    use super::*;
    use domain::models::Method;

    fn request(name: &str) -> ApiRequest {
        ApiRequest::new(name, Method::Get, "https://contoh.test")
    }

    fn origin(folder: Option<&str>, name: &str) -> DocumentOrigin {
        DocumentOrigin::new("Sawit API", folder.map(str::to_string), name)
    }

    #[test]
    fn buka_yang_sama_memfokuskan_tanpa_menimpa_suntingan() {
        let mut store = DocumentStore::default();
        let first = store.open(origin(Some("Produk"), "Ambil"), request("Ambil"));
        store
            .update_request(first, request("Ambil (disunting)"))
            .expect("sunting");
        store.open_untitled(request("Baru"));
        let again = store.open(origin(Some("produk"), "ambil"), request("Ambil"));
        assert_eq!(again, first);
        assert_eq!(store.len(), 2);
        assert_eq!(store.active_index(), Some(first));
        assert_eq!(store.active().expect("aktif").title(), "Ambil (disunting)");
        assert!(store.active().expect("aktif").dirty);
    }

    #[test]
    fn tab_baru_id_unik_dan_belum_tersimpan() {
        let mut store = DocumentStore::default();
        store.open_untitled(request("Satu"));
        store.open_untitled(request("Dua"));
        assert_ne!(store.documents()[0].id, store.documents()[1].id);
        assert_eq!(store.dirty_count(), 2);
        assert!(store.any_dirty());
        store.clear();
        store.open_untitled(request("Tiga"));
        assert_eq!(store.documents()[0].id, "baru-3");
    }

    #[test]
    fn tutup_memilih_tetangga_dan_bisa_dibuka_lagi() {
        let mut store = DocumentStore::default();
        store.open(origin(None, "A"), request("A"));
        store.open(origin(None, "B"), request("B"));
        store.open(origin(None, "C"), request("C"));
        store.activate(1).expect("aktifkan B");
        let closed = store.close(1).expect("tutup B");
        assert_eq!(closed.title(), "B");
        assert_eq!(store.active().expect("aktif").title(), "C");
        assert_eq!(store.reopen_closed(), Some(2));
        assert_eq!(store.active().expect("aktif").title(), "B");
        assert_eq!(store.reopen_closed(), None);
        assert!(store.close(99).is_err());
        assert!(store.activate(99).is_err());
    }

    #[test]
    fn tutup_sebelum_aktif_menggeser_indeks_aktif() {
        let mut store = DocumentStore::default();
        store.open(origin(None, "A"), request("A"));
        store.open(origin(None, "B"), request("B"));
        store.close(0).expect("tutup A");
        assert_eq!(store.active_index(), Some(0));
        assert_eq!(store.active().expect("aktif").title(), "B");
        store.close_active().expect("tutup aktif");
        assert!(store.is_empty());
        assert_eq!(store.active_index(), None);
    }

    #[test]
    fn simpan_menyelaraskan_asal_dan_id() {
        let mut store = DocumentStore::default();
        let index = store.open(origin(Some("Produk"), "Ambil"), request("Ambil"));
        let mut edited = request("Ambil Semua");
        edited.folder = Some("Produk/Detail".to_string());
        store.update_request(index, edited).expect("sunting");
        store.mark_saved(index).expect("simpan");
        let document = store.active().expect("aktif");
        assert!(!document.dirty);
        let origin = document.origin.clone().expect("punya asal");
        assert_eq!(origin.request_name, "Ambil Semua");
        assert_eq!(origin.folder.as_deref(), Some("Produk/Detail"));
        assert_eq!(document.id, origin.id());
    }

    #[test]
    fn propagasi_rename_pindah_dan_hapus() {
        let mut store = DocumentStore::default();
        store.open(origin(Some("Produk/Detail"), "Ambil"), request("Ambil"));
        store.on_folder_path_changed("Sawit API", "Produk", "Katalog");
        store.on_request_renamed("Sawit API", Some("Katalog/Detail"), "Ambil", "Detail");
        store.on_collection_renamed("Sawit API", "Kebun API");
        let document = store.active().expect("aktif");
        let origin = document.origin.clone().expect("punya asal");
        assert_eq!(origin.collection, "Kebun API");
        assert_eq!(origin.folder.as_deref(), Some("Katalog/Detail"));
        assert_eq!(origin.request_name, "Detail");
        assert_eq!(document.title(), "Detail");

        store.on_folder_deleted("Kebun API", "Katalog");
        let document = store.active().expect("aktif");
        assert_eq!(document.origin.clone().expect("asal").folder, None);
        assert!(document.request.folder.is_none());

        store.on_request_deleted("Kebun API", None, "Detail");
        let document = store.active().expect("tab tetap ada");
        assert!(document.origin.is_none());
        assert!(document.dirty);
    }

    #[test]
    fn hapus_koleksi_melepas_asal_semua_dokumennya_saja() {
        let mut store = DocumentStore::default();
        store.open(origin(None, "A"), request("A"));
        store.open(DocumentOrigin::new("Lain", None, "B"), request("B"));
        store.on_collection_deleted("sawit api");
        assert!(store.documents()[0].origin.is_none());
        assert!(store.documents()[1].origin.is_some());
    }
}
