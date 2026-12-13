//! Operasi pohon collection: folder bersarang (path `a/b/c`),
//! CRUD/clone/copy-paste/move request & folder, pencarian sidebar,
//! dan tag. Murni (tanpa I/O) agar bisa dites dan dipakai GUI/CLI.
//!
//! Keputusan: menghapus folder TIDAK menghapus request-nya —
//! request dipindah ke folder induk (atau akar) agar data tidak
//! hilang karena salah klik; folder turunan ikut terhapus dengan
//! request-nya dipindah ke induk folder yang dihapus.

use serde::{Deserialize, Serialize};

use crate::models::{folder_leaf, folder_parent, ApiRequest, Collection, Folder};

/// Isi clipboard pohon untuk copy/paste antar folder/collection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TreeClipboard {
    Request {
        request: Box<ApiRequest>,
    },
    Folder {
        folder: Box<Folder>,
        subfolders: Vec<Folder>,
        requests: Vec<ApiRequest>,
    },
}

/// Nama unik di antara `existing`: `nama`, `nama copy`,
/// `nama copy 2`, ...
pub fn unique_name(base: &str, existing: &[String]) -> String {
    if !existing.iter().any(|name| name == base) {
        return base.to_string();
    }
    let copy = format!("{base} copy");
    if !existing.iter().any(|name| name == &copy) {
        return copy;
    }
    let mut n = 2;
    loop {
        let candidate = format!("{base} copy {n}");
        if !existing.iter().any(|name| name == &candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// Parse teks tag `smoke, reg` menjadi daftar bersih unik.
pub fn normalize_tags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for raw in text.split([',', ';', '\n']) {
        let tag = raw.trim().trim_start_matches('#').trim().to_string();
        if !tag.is_empty() && !tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
            tags.push(tag);
        }
    }
    tags
}

pub fn request_has_tag(request: &ApiRequest, tag: &str) -> bool {
    request
        .tags
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(tag.trim()))
}

/// Cocok untuk filter sidebar: query bebas (nama/url/method/tag/
/// folder) + filter tag tunggal opsional.
pub fn request_matches(request: &ApiRequest, query: &str, tag: Option<&str>) -> bool {
    if let Some(tag) = tag {
        if !tag.trim().is_empty() && !request_has_tag(request, tag) {
            return false;
        }
    }
    let query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return true;
    }
    request.name.to_ascii_lowercase().contains(&query)
        || request.url.to_ascii_lowercase().contains(&query)
        || request.method.to_string().to_ascii_lowercase() == query
        || request
            .folder
            .as_deref()
            .is_some_and(|folder| folder.to_ascii_lowercase().contains(&query))
        || request
            .tags
            .iter()
            .any(|tag| tag.to_ascii_lowercase().contains(&query))
}

impl Collection {
    fn folder_paths(&self) -> Vec<String> {
        self.folders
            .iter()
            .map(|folder| folder.name.clone())
            .collect()
    }

    /// Pastikan folder `path` + semua leluhurnya ada.
    pub fn ensure_folder(&mut self, path: &str) {
        let mut prefix = String::new();
        for segment in path.split('/').filter(|segment| !segment.trim().is_empty()) {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(segment.trim());
            if !self.folders.iter().any(|folder| folder.name == prefix) {
                self.folders.push(Folder {
                    name: prefix.clone(),
                    ..Folder::default()
                });
            }
        }
    }

    /// Buat folder baru di bawah `parent` (None = akar).
    pub fn create_folder(&mut self, parent: Option<&str>, name: &str) -> Result<String, String> {
        let leaf = name.trim().trim_matches('/');
        if leaf.is_empty() {
            return Err("nama folder kosong".to_string());
        }
        if leaf.contains('/') {
            return Err("nama folder tidak boleh mengandung '/'".to_string());
        }
        if let Some(parent) = parent {
            self.ensure_folder(parent);
        }
        let siblings: Vec<String> = self
            .folders
            .iter()
            .filter(|folder| folder_parent(&folder.name) == parent)
            .map(|folder| folder_leaf(&folder.name).to_string())
            .collect();
        let leaf = unique_name(leaf, &siblings);
        let path = match parent {
            Some(parent) => format!("{parent}/{leaf}"),
            None => leaf,
        };
        self.ensure_folder(&path);
        Ok(path)
    }

    /// Ganti nama daun folder; path turunan + request ikut pindah.
    pub fn rename_folder(&mut self, path: &str, new_leaf: &str) -> Result<String, String> {
        let new_leaf = new_leaf.trim().trim_matches('/');
        if new_leaf.is_empty() || new_leaf.contains('/') {
            return Err("nama folder tidak valid".to_string());
        }
        if !self.folders.iter().any(|folder| folder.name == path) {
            return Err(format!("folder {path} tidak ditemukan"));
        }
        let parent = folder_parent(path);
        let siblings: Vec<String> = self
            .folders
            .iter()
            .filter(|folder| folder.name != path && folder_parent(&folder.name) == parent)
            .map(|folder| folder_leaf(&folder.name).to_string())
            .collect();
        let new_leaf = unique_name(new_leaf, &siblings);
        let new_path = match parent {
            Some(parent) => format!("{parent}/{new_leaf}"),
            None => new_leaf,
        };
        let remap = |candidate: &str| -> Option<String> {
            if candidate == path {
                Some(new_path.clone())
            } else {
                candidate
                    .strip_prefix(path)
                    .and_then(|rest| rest.strip_prefix('/'))
                    .map(|rest| format!("{new_path}/{rest}"))
            }
        };
        for folder in &mut self.folders {
            if let Some(mapped) = remap(&folder.name.clone()) {
                folder.name = mapped;
            }
        }
        for request in &mut self.requests {
            if let Some(folder) = request.folder.clone() {
                if let Some(mapped) = remap(&folder) {
                    request.folder = Some(mapped);
                }
            }
        }
        Ok(new_path)
    }

    /// Hapus folder + turunannya; request di dalamnya dipindah ke
    /// induk folder (atau akar). Mengembalikan (folder terhapus,
    /// request dipindah).
    pub fn delete_folder(&mut self, path: &str) -> (usize, usize) {
        let parent = folder_parent(path).map(str::to_string);
        let before = self.folders.len();
        self.folders.retain(|folder| {
            folder.name != path
                && !folder
                    .name
                    .strip_prefix(path)
                    .is_some_and(|rest| rest.starts_with('/'))
        });
        let mut moved = 0;
        for request in &mut self.requests {
            let inside = request.folder.as_deref().is_some_and(|folder| {
                folder == path
                    || folder
                        .strip_prefix(path)
                        .is_some_and(|rest| rest.starts_with('/'))
            });
            if inside {
                request.folder.clone_from(&parent);
                moved += 1;
            }
        }
        (before - self.folders.len(), moved)
    }

    /// Clone folder beserta turunan + request-nya sebagai saudara.
    pub fn clone_folder(&mut self, path: &str) -> Result<String, String> {
        let clipboard = self.copy_folder(path)?;
        let parent = folder_parent(path).map(str::to_string);
        self.paste(&clipboard, parent.as_deref())
    }

    pub fn copy_folder(&self, path: &str) -> Result<TreeClipboard, String> {
        let folder = self
            .folders
            .iter()
            .find(|folder| folder.name == path)
            .cloned()
            .ok_or_else(|| format!("folder {path} tidak ditemukan"))?;
        let inside = |candidate: &str| {
            candidate
                .strip_prefix(path)
                .is_some_and(|rest| rest.starts_with('/'))
        };
        Ok(TreeClipboard::Folder {
            subfolders: self
                .folders
                .iter()
                .filter(|folder| inside(&folder.name))
                .cloned()
                .collect(),
            requests: self
                .requests
                .iter()
                .filter(|request| {
                    request
                        .folder
                        .as_deref()
                        .is_some_and(|folder| folder == path || inside(folder))
                })
                .cloned()
                .collect(),
            folder: Box::new(folder),
        })
    }

    pub fn copy_request(&self, index: usize) -> Result<TreeClipboard, String> {
        self.requests
            .get(index)
            .cloned()
            .map(|request| TreeClipboard::Request {
                request: Box::new(request),
            })
            .ok_or_else(|| "request tidak ditemukan".to_string())
    }

    /// Tempel clipboard ke folder tujuan (None = akar). Nama
    /// bentrok dibuat unik (`copy`). Mengembalikan label hasil.
    pub fn paste(
        &mut self,
        clipboard: &TreeClipboard,
        target_folder: Option<&str>,
    ) -> Result<String, String> {
        if let Some(target) = target_folder {
            self.ensure_folder(target);
        }
        match clipboard {
            TreeClipboard::Request { request } => {
                let mut request = (**request).clone();
                let names: Vec<String> = self.requests.iter().map(|r| r.name.clone()).collect();
                request.name = unique_name(&request.name, &names);
                request.folder = target_folder.map(str::to_string);
                let label = request.name.clone();
                self.requests.push(request);
                Ok(label)
            }
            TreeClipboard::Folder {
                folder,
                subfolders,
                requests,
            } => {
                let old_root = folder.name.clone();
                let siblings: Vec<String> = self
                    .folders
                    .iter()
                    .filter(|candidate| folder_parent(&candidate.name) == target_folder)
                    .map(|candidate| folder_leaf(&candidate.name).to_string())
                    .collect();
                let leaf = unique_name(folder_leaf(&old_root), &siblings);
                let new_root = match target_folder {
                    Some(target) => format!("{target}/{leaf}"),
                    None => leaf,
                };
                let remap = |candidate: &str| -> String {
                    if candidate == old_root {
                        new_root.clone()
                    } else if let Some(rest) = candidate
                        .strip_prefix(&old_root)
                        .and_then(|rest| rest.strip_prefix('/'))
                    {
                        format!("{new_root}/{rest}")
                    } else {
                        candidate.to_string()
                    }
                };
                let mut root = (**folder).clone();
                root.name.clone_from(&new_root);
                self.folders.push(root);
                for sub in subfolders {
                    let mut sub = sub.clone();
                    sub.name = remap(&sub.name);
                    self.folders.push(sub);
                }
                let mut names: Vec<String> = self.requests.iter().map(|r| r.name.clone()).collect();
                for request in requests {
                    let mut request = request.clone();
                    request.name = unique_name(&request.name, &names);
                    names.push(request.name.clone());
                    request.folder = request.folder.as_deref().map(remap);
                    self.requests.push(request);
                }
                Ok(new_root)
            }
        }
    }

    /// Buat request baru di folder tujuan; mengembalikan indeksnya.
    pub fn create_request(&mut self, folder: Option<&str>, name: &str) -> usize {
        if let Some(folder) = folder {
            self.ensure_folder(folder);
        }
        let names: Vec<String> = self.requests.iter().map(|r| r.name.clone()).collect();
        let mut request = ApiRequest::new(
            unique_name(
                if name.trim().is_empty() {
                    "Request baru"
                } else {
                    name.trim()
                },
                &names,
            ),
            crate::models::Method::Get,
            "https://",
        );
        request.folder = folder.map(str::to_string);
        self.requests.push(request);
        self.requests.len() - 1
    }

    pub fn rename_request(&mut self, index: usize, name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("nama request kosong".to_string());
        }
        let names: Vec<String> = self
            .requests
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index)
            .map(|(_, request)| request.name.clone())
            .collect();
        let unique = unique_name(name, &names);
        let request = self
            .requests
            .get_mut(index)
            .ok_or("request tidak ditemukan")?;
        request.name.clone_from(&unique);
        Ok(unique)
    }

    pub fn delete_request(&mut self, index: usize) -> Result<ApiRequest, String> {
        if index >= self.requests.len() {
            return Err("request tidak ditemukan".to_string());
        }
        Ok(self.requests.remove(index))
    }

    pub fn clone_request(&mut self, index: usize) -> Result<usize, String> {
        let clipboard = self.copy_request(index)?;
        let folder = self.requests[index].folder.clone();
        self.paste(&clipboard, folder.as_deref())?;
        Ok(self.requests.len() - 1)
    }

    /// Geser request naik/turun di antara saudara sefolder
    /// (pengganti drag-drop). `true` bila benar-benar bergerak.
    pub fn move_request(&mut self, index: usize, delta: isize) -> bool {
        let Some(request) = self.requests.get(index) else {
            return false;
        };
        let folder = request.folder.clone();
        let siblings: Vec<usize> = self
            .requests
            .iter()
            .enumerate()
            .filter(|(_, candidate)| candidate.folder == folder)
            .map(|(i, _)| i)
            .collect();
        let Some(position) = siblings.iter().position(|i| *i == index) else {
            return false;
        };
        let Some(target) = position.checked_add_signed(delta) else {
            return false;
        };
        if target >= siblings.len() {
            return false;
        }
        self.requests.swap(index, siblings[target]);
        true
    }

    /// Pindah request ke folder lain (None = akar), ke akhir grup.
    pub fn move_request_to_folder(
        &mut self,
        index: usize,
        target: Option<&str>,
    ) -> Result<(), String> {
        if index >= self.requests.len() {
            return Err("request tidak ditemukan".to_string());
        }
        if let Some(target) = target {
            self.ensure_folder(target);
        }
        let mut request = self.requests.remove(index);
        request.folder = target.map(str::to_string);
        self.requests.push(request);
        Ok(())
    }

    /// Geser folder naik/turun di antara saudara seinduk.
    pub fn move_folder(&mut self, path: &str, delta: isize) -> bool {
        let parent = folder_parent(path).map(str::to_string);
        let siblings: Vec<usize> = self
            .folders
            .iter()
            .enumerate()
            .filter(|(_, folder)| folder_parent(&folder.name).map(str::to_string) == parent)
            .map(|(i, _)| i)
            .collect();
        let Some(index) = self.folders.iter().position(|folder| folder.name == path) else {
            return false;
        };
        let Some(position) = siblings.iter().position(|i| *i == index) else {
            return false;
        };
        let Some(target) = position.checked_add_signed(delta) else {
            return false;
        };
        if target >= siblings.len() {
            return false;
        }
        self.folders.swap(index, siblings[target]);
        true
    }

    /// Folder anak langsung dari `parent` (None = akar), urut
    /// sesuai urutan simpan (hasil `move_folder`).
    pub fn child_folders(&self, parent: Option<&str>) -> Vec<&Folder> {
        self.folders
            .iter()
            .filter(|folder| folder_parent(&folder.name) == parent)
            .collect()
    }

    /// Request langsung di folder `parent` (None = akar).
    pub fn requests_in(&self, parent: Option<&str>) -> Vec<(usize, &ApiRequest)> {
        self.requests
            .iter()
            .enumerate()
            .filter(|(_, request)| request.folder.as_deref() == parent)
            .collect()
    }

    pub fn folder_paths_sorted(&self) -> Vec<String> {
        let mut paths = self.folder_paths();
        paths.sort();
        paths
    }
}

/// CRUD tingkat daftar collection (sidebar).
pub fn create_collection(collections: &mut Vec<Collection>, name: &str) -> String {
    let names: Vec<String> = collections.iter().map(|c| c.name.clone()).collect();
    let name = unique_name(
        if name.trim().is_empty() {
            "Collection baru"
        } else {
            name.trim()
        },
        &names,
    );
    collections.push(Collection {
        name: name.clone(),
        ..Collection::default()
    });
    name
}

pub fn rename_collection(
    collections: &mut [Collection],
    index: usize,
    name: &str,
) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("nama collection kosong".to_string());
    }
    let names: Vec<String> = collections
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != index)
        .map(|(_, collection)| collection.name.clone())
        .collect();
    let unique = unique_name(name, &names);
    let collection = collections
        .get_mut(index)
        .ok_or("collection tidak ditemukan")?;
    collection.name.clone_from(&unique);
    Ok(unique)
}

pub fn clone_collection(collections: &mut Vec<Collection>, index: usize) -> Result<String, String> {
    let source = collections
        .get(index)
        .cloned()
        .ok_or("collection tidak ditemukan")?;
    let names: Vec<String> = collections.iter().map(|c| c.name.clone()).collect();
    let mut cloned = source;
    cloned.name = unique_name(&cloned.name, &names);
    let name = cloned.name.clone();
    collections.push(cloned);
    Ok(name)
}

pub fn delete_collection(
    collections: &mut Vec<Collection>,
    index: usize,
) -> Result<Collection, String> {
    if index >= collections.len() {
        return Err("collection tidak ditemukan".to_string());
    }
    Ok(collections.remove(index))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Method;

    fn sample() -> Collection {
        let mut collection = Collection {
            name: "Toko".to_string(),
            ..Collection::default()
        };
        collection.ensure_folder("Produk/Detail");
        collection.ensure_folder("Auth");
        let mut a = ApiRequest::new("daftar", Method::Get, "https://a.b/produk");
        a.folder = Some("Produk".to_string());
        a.tags = vec!["smoke".to_string()];
        let mut b = ApiRequest::new("detail", Method::Get, "https://a.b/produk/1");
        b.folder = Some("Produk/Detail".to_string());
        b.tags = vec!["reg".to_string(), "smoke".to_string()];
        let c = ApiRequest::new("sehat", Method::Get, "https://a.b/health");
        collection.requests = vec![a, b, c];
        collection
    }

    #[test]
    fn pohon_bersarang_dan_rename_folder() {
        let mut collection = sample();
        assert_eq!(collection.child_folders(None).len(), 2);
        assert_eq!(collection.child_folders(Some("Produk")).len(), 1);
        let renamed = collection
            .rename_folder("Produk", "Katalog")
            .expect("rename");
        assert_eq!(renamed, "Katalog");
        assert!(collection
            .folders
            .iter()
            .any(|folder| folder.name == "Katalog/Detail"));
        assert_eq!(
            collection.requests[1].folder.as_deref(),
            Some("Katalog/Detail")
        );
        let created = collection
            .create_folder(Some("Katalog"), "Detail")
            .expect("create");
        assert_eq!(created, "Katalog/Detail copy");
    }

    #[test]
    fn hapus_folder_request_pindah_ke_induk() {
        let mut collection = sample();
        let (folders, moved) = collection.delete_folder("Produk");
        assert_eq!(folders, 2);
        assert_eq!(moved, 2);
        assert!(collection.requests[0].folder.is_none());
        assert!(collection.requests[1].folder.is_none());
        assert_eq!(collection.requests.len(), 3);
    }

    #[test]
    fn clone_copy_paste_dan_move() {
        let mut collection = sample();
        let cloned = collection.clone_folder("Produk").expect("clone folder");
        assert_eq!(cloned, "Produk copy");
        assert!(collection
            .requests
            .iter()
            .any(|r| r.folder.as_deref() == Some("Produk copy/Detail")));
        let clipboard = collection.copy_request(2).expect("copy");
        let pasted = collection.paste(&clipboard, Some("Auth")).expect("paste");
        assert_eq!(pasted, "sehat copy");
        assert_eq!(
            collection.requests.last().expect("ada").folder.as_deref(),
            Some("Auth")
        );
        // Move naik di grup akar: sehat <-> sehat copy? sehat di akar,
        // saudara akar berikutnya adalah hasil paste? paste ke Auth,
        // jadi grup akar hanya sehat + clone? clone ada di folder.
        assert!(!collection.move_request(2, 1));
        collection
            .move_request_to_folder(2, Some("Auth"))
            .expect("move to folder");
        let sehat = collection.requests.len() - 1;
        assert!(collection.move_request(sehat, -1));
        assert_eq!(collection.requests[sehat - 1].name, "sehat");
        assert!(collection.move_folder("Auth", -1) || collection.move_folder("Auth", 1));
    }

    #[test]
    fn tag_dan_pencarian() {
        let collection = sample();
        assert_eq!(collection.all_tags(), vec!["reg", "smoke"]);
        assert_eq!(normalize_tags(" smoke, #reg, smoke "), vec!["smoke", "reg"]);
        assert!(request_matches(
            &collection.requests[1],
            "detail",
            Some("SMOKE")
        ));
        assert!(!request_matches(
            &collection.requests[1],
            "detail",
            Some("lain")
        ));
        assert!(request_matches(&collection.requests[0], "GET", None));
        assert!(!request_matches(&collection.requests[0], "tidakada", None));
    }

    #[test]
    fn crud_collection() {
        let mut collections = vec![sample()];
        assert_eq!(create_collection(&mut collections, "Toko"), "Toko copy");
        assert_eq!(
            clone_collection(&mut collections, 0).expect("clone"),
            "Toko copy 2"
        );
        assert_eq!(
            rename_collection(&mut collections, 1, "Baru").expect("rename"),
            "Baru"
        );
        assert_eq!(
            delete_collection(&mut collections, 1).expect("delete").name,
            "Baru"
        );
    }
}
