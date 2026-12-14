//! Aksi wajib tiap entitas: prompt, konfirmasi, menu konteks.
use super::*;
use std::path::Path;

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn prompt(&mut self, kind: PromptKind, initial: &str, cx: &mut Context<Self>) {
        self.dialog_input.set_value(initial.to_string());
        self.dialog_input2.set_value(String::new());
        self.overlay = Overlay::Prompt(kind);
        self.focus = FocusField::DialogInput;
        cx.notify();
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn submit_prompt(&mut self, cx: &mut Context<Self>) {
        let Overlay::Prompt(kind) = self.overlay.clone() else {
            return;
        };
        let value = self.dialog_input.value().trim().to_string();
        let value2 = self.dialog_input2.value().trim().to_string();
        let result: Result<String, String> = (|| match &kind {
            PromptKind::NewWorkspace => {
                let name = self
                    .store
                    .workspace
                    .create(&value)
                    .map_err(|e| e.to_string())?;
                self.persist_registry();
                Ok(format!("Workspace {name} dibuat"))
            }
            PromptKind::ImportWorkspace => {
                let dir = if value2.is_empty() {
                    format!("workspaces/{}", domain::workspace_slug(&value))
                } else {
                    value2.clone()
                };
                let name = self
                    .store
                    .workspace
                    .import(&value, &dir)
                    .map_err(|e| e.to_string())?;
                self.persist_registry();
                Ok(format!("Workspace {name} diimpor dari {dir}"))
            }
            PromptKind::RenameWorkspace(old) => {
                let name = self
                    .store
                    .workspace
                    .rename(old, &value)
                    .map_err(|e| e.to_string())?;
                self.persist_registry();
                Ok(format!("Workspace menjadi {name}"))
            }
            PromptKind::NewCollection => {
                let name = self
                    .store
                    .collections
                    .create_collection(&value)
                    .map_err(|e| e.to_string())?;
                self.expanded.insert(name.clone());
                self.persist_collection(&name);
                self.persist_registry();
                Ok(format!("Koleksi {name} dibuat"))
            }
            PromptKind::ImportCollection => {
                let imported = migration::import_path(Path::new(&value))?;
                let warnings = imported.warnings.len();
                let name = self
                    .store
                    .collections
                    .import_collection(imported.collection)
                    .map_err(|e| e.to_string())?;
                for env in imported.environments {
                    let _ = self.store.collections.add_environment(env);
                }
                self.expanded.insert(name.clone());
                self.persist_collection(&name);
                self.persist_environments();
                self.persist_registry();
                Ok(format!(
                    "Koleksi {name} diimpor ({}){}",
                    imported.format.label(),
                    if warnings > 0 {
                        format!(", {warnings} peringatan")
                    } else {
                        String::new()
                    }
                ))
            }
            PromptKind::RenameCollection(old) => {
                let name = self
                    .store
                    .rename_collection(old, &value)
                    .map_err(|e| e.to_string())?;
                let _ = self.storage.delete_collection(old);
                self.persist_collection(&name);
                self.persist_registry();
                Ok(format!("Koleksi menjadi {name}"))
            }
            PromptKind::NewFolder(collection, parent) => {
                let path = match parent {
                    Some(parent) => format!("{parent}/{value}"),
                    None => value.clone(),
                };
                let created = self
                    .store
                    .collections
                    .create_folder(collection, &path)
                    .map_err(|e| e.to_string())?;
                self.expanded.insert(format!("{collection}\u{1f}{created}"));
                self.persist_collection(collection);
                Ok(format!("Folder {created} dibuat"))
            }
            PromptKind::RenameFolder(collection, path) => {
                let name = self
                    .store
                    .rename_folder(collection, path, &value)
                    .map_err(|e| e.to_string())?;
                self.persist_collection(collection);
                Ok(format!("Folder menjadi {name}"))
            }
            PromptKind::MoveFolder(collection, path) => {
                let parent = if value.is_empty() {
                    None
                } else {
                    Some(value.as_str())
                };
                let name = self
                    .store
                    .move_folder(collection, path, parent)
                    .map_err(|e| e.to_string())?;
                self.persist_collection(collection);
                Ok(format!("Folder pindah ke {name}"))
            }
            PromptKind::NewRequest(collection, folder) => {
                let name = self
                    .store
                    .collections
                    .create_blank_request(collection, folder.as_deref(), &value)
                    .map_err(|e| e.to_string())?;
                self.persist_collection(collection);
                let _ = self
                    .store
                    .open_request_document(collection, folder.as_deref(), &name);
                self.sync_editor_from_document();
                Ok(format!("Request {name} dibuat"))
            }
            PromptKind::RenameRequest(collection, folder, old) => {
                let name = self
                    .store
                    .rename_request(collection, folder.as_deref(), old, &value)
                    .map_err(|e| e.to_string())?;
                self.persist_collection(collection);
                Ok(format!("Request menjadi {name}"))
            }
            PromptKind::MoveRequest(collection, folder, name) => {
                let target = if value.is_empty() {
                    None
                } else {
                    Some(value.as_str())
                };
                let moved = self
                    .store
                    .move_request(collection, folder.as_deref(), name, target)
                    .map_err(|e| e.to_string())?;
                self.persist_collection(collection);
                Ok(format!("Request {moved} dipindah"))
            }
            PromptKind::NewEnvironment => {
                let name = self
                    .store
                    .collections
                    .create_environment(&value)
                    .map_err(|e| e.to_string())?;
                let _ = self.store.collections.select_environment(Some(&name));
                self.persist_environments();
                Ok(format!("Environment {name} dibuat"))
            }
            PromptKind::RenameEnvironment(old) => {
                let name = self
                    .store
                    .collections
                    .rename_environment(old, &value)
                    .map_err(|e| e.to_string())?;
                let _ = self.storage.delete_environment(old);
                self.persist_environments();
                Ok(format!("Environment menjadi {name}"))
            }
            PromptKind::SaveAs => {
                self.apply_editor_to_document();
                let doc = self
                    .store
                    .documents
                    .active()
                    .cloned()
                    .ok_or("tidak ada dokumen")?;
                let collection = if value2.is_empty() {
                    self.selected_collection
                        .clone()
                        .unwrap_or_else(|| "Koleksi saya".to_string())
                } else {
                    value2.clone()
                };
                if self.store.collections.collection(&collection).is_none() {
                    self.store
                        .collections
                        .create_collection(&collection)
                        .map_err(|e| e.to_string())?;
                }
                let mut request = doc.request;
                request.name.clone_from(&value);
                let name = self
                    .store
                    .collections
                    .create_request(&collection, None, request)
                    .map_err(|e| e.to_string())?;
                self.persist_collection(&collection);
                let _ = self.store.open_request_document(&collection, None, &name);
                self.sync_editor_from_document();
                Ok(format!("Tersimpan ke {collection} / {name}"))
            }
        })();
        match result {
            Ok(message) => {
                self.status = message;
                self.overlay = Overlay::None;
                self.focus = FocusField::None;
            }
            Err(error) => self.status = format!("Gagal: {error}"),
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn submit_confirm(&mut self, cx: &mut Context<Self>) {
        let Overlay::Confirm(kind) = self.overlay.clone() else {
            return;
        };
        let result: Result<String, String> = (|| match &kind {
            ConfirmKind::DeleteWorkspace(name) => {
                self.store
                    .workspace
                    .delete(name)
                    .map_err(|e| e.to_string())?;
                self.persist_registry();
                Ok(format!("Workspace {name} dihapus"))
            }
            ConfirmKind::DeleteCollection(name) => {
                self.store
                    .delete_collection(name)
                    .map_err(|e| e.to_string())?;
                let _ = self.storage.delete_collection(name);
                self.persist_registry();
                Ok(format!("Koleksi {name} dihapus"))
            }
            ConfirmKind::DeleteFolder(collection, path) => {
                self.store
                    .delete_folder(collection, path)
                    .map_err(|e| e.to_string())?;
                self.persist_collection(collection);
                Ok(format!("Folder {path} dihapus, request naik ke akar"))
            }
            ConfirmKind::DeleteRequest(collection, folder, name) => {
                self.store
                    .delete_request(collection, folder.as_deref(), name)
                    .map_err(|e| e.to_string())?;
                self.persist_collection(collection);
                Ok(format!("Request {name} dihapus"))
            }
            ConfirmKind::DeleteEnvironment(name) => {
                self.store
                    .collections
                    .delete_environment(name)
                    .map_err(|e| e.to_string())?;
                let _ = self.storage.delete_environment(name);
                self.persist_environments();
                Ok(format!("Environment {name} dihapus"))
            }
            ConfirmKind::ClearHistory => {
                self.storage.clear_history().map_err(|e| e.to_string())?;
                self.history.clear();
                Ok("Riwayat dibersihkan".to_string())
            }
        })();
        self.status = match result {
            Ok(message) => message,
            Err(error) => format!("Gagal: {error}"),
        };
        self.overlay = Overlay::None;
        cx.notify();
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn export_collection(&mut self, name: &str, cx: &mut Context<Self>) {
        match self.store.collections.export_collection(name) {
            Ok(collection) => {
                match migration::export_collection(&collection, migration::ExportFormat::Yaml) {
                    Ok(text) => {
                        let dir = self.storage.root().join("exports");
                        let _ = std::fs::create_dir_all(&dir);
                        let file =
                            dir.join(format!("{}.nyawit.yaml", domain::workspace_slug(name)));
                        match std::fs::write(&file, text) {
                            Ok(()) => self.status = format!("Diekspor ke {}", file.display()),
                            Err(error) => self.status = format!("Gagal ekspor: {error}"),
                        }
                    }
                    Err(error) => self.status = format!("Gagal ekspor: {error}"),
                }
            }
            Err(error) => self.status = error.to_string(),
        }
        self.overlay = Overlay::None;
        cx.notify();
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn switch_workspace(&mut self, name: &str, cx: &mut Context<Self>) {
        match self.store.workspace.open(name) {
            Ok(opened) => {
                self.persist_registry();
                self.reload_workspace();
                self.status = format!("Workspace {opened} dibuka");
            }
            Err(error) => self.status = error.to_string(),
        }
        self.overlay = Overlay::None;
        cx.notify();
    }
}
