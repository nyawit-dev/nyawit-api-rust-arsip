//! Aksi wajib tiap entitas: prompt, konfirmasi, menu konteks,
//! command palette, file picker native, env/cookie/runner CRUD.
use super::*;
use std::path::{Path, PathBuf};

use domain::actions::{AppAction, PaletteAction, PaletteItem};
use gpui::PathPromptOptions;

impl Shell {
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
            PromptKind::SaveExample => {
                let response = self
                    .response
                    .clone()
                    .ok_or("belum ada response untuk disimpan")?;
                let name = if value.is_empty() {
                    format!("Contoh {}", response.status)
                } else {
                    value.clone()
                };
                let index = self
                    .store
                    .documents
                    .active_index()
                    .ok_or("tidak ada dokumen")?;
                let doc = self
                    .store
                    .documents
                    .get(index)
                    .cloned()
                    .ok_or("tidak ada dokumen")?;
                let mut request = doc.request;
                request
                    .examples
                    .push(domain::models::ResponseExample::from_response(
                        name.clone(),
                        &response,
                        nyawit_core::now_timestamp(),
                    ));
                let _ = self.store.documents.update_request(index, request);
                Ok(format!(
                    "Contoh response {name} disimpan (Ctrl+S untuk ke koleksi)"
                ))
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
                self.root_storage
                    .clear_history()
                    .map_err(|e| e.to_string())?;
                self.history.clear();
                Ok("Riwayat dibersihkan".to_string())
            }
            ConfirmKind::ClearCookies => {
                let removed = self.cookies.clear(None);
                self.persist_cookies();
                Ok(format!("{removed} cookie dibersihkan"))
            }
            ConfirmKind::CloseDirtyTab(index) => {
                let _ = self.store.documents.close(*index);
                self.sync_editor_from_document();
                Ok("Tab ditutup tanpa menyimpan".to_string())
            }
            ConfirmKind::CloseOtherDirtyTabs(keep) => {
                self.close_other_tabs(*keep);
                Ok("Tab lain ditutup".to_string())
            }
        })();
        self.status = match result {
            Ok(message) => message,
            Err(error) => format!("Gagal: {error}"),
        };
        self.overlay = Overlay::None;
        cx.notify();
    }

    /// Tutup tab; tab kotor meminta konfirmasi dulu.
    pub(crate) fn request_close_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        self.apply_editor_to_document();
        let dirty = self.store.documents.get(index).is_some_and(|doc| doc.dirty);
        if dirty {
            self.overlay = Overlay::Confirm(ConfirmKind::CloseDirtyTab(index));
        } else {
            let _ = self.store.documents.close(index);
            self.sync_editor_from_document();
        }
        cx.notify();
    }

    pub(crate) fn close_other_tabs(&mut self, keep: usize) {
        self.apply_editor_to_document();
        let mut index = self.store.documents.len();
        while index > 0 {
            index -= 1;
            if index != keep {
                let _ = self.store.documents.close(index);
            }
        }
        self.sync_editor_from_document();
    }

    pub(crate) fn request_close_other_tabs(&mut self, keep: usize, cx: &mut Context<Self>) {
        self.apply_editor_to_document();
        let any_dirty = self
            .store
            .documents
            .documents()
            .iter()
            .enumerate()
            .any(|(index, doc)| index != keep && doc.dirty);
        if any_dirty {
            self.overlay = Overlay::Confirm(ConfirmKind::CloseOtherDirtyTabs(keep));
            cx.notify();
        } else {
            self.close_other_tabs(keep);
            cx.notify();
        }
    }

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

    /// File/folder picker OS native (GPUI `prompt_for_paths`) untuk
    /// Import; hasil pilihan mengisi field path dialog.
    #[allow(clippy::unused_self)] // method shell agar pemanggil seragam
    pub(crate) fn browse_import_path(&mut self, target: FocusField, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: false,
            prompt: Some("Pilih folder Bruno atau file Postman/OpenAPI/YAML".into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = receiver.await;
            let _ = this.update(cx, |shell, cx| {
                match picked {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first() {
                            if let Some(model) = shell.model_for(target) {
                                model.set_value(path.display().to_string());
                            }
                            shell.focus = target;
                            shell.status = format!("Dipilih: {}", path.display());
                        }
                    }
                    Ok(Ok(None)) => shell.status = "Pemilihan file dibatalkan".to_string(),
                    Ok(Err(error)) => {
                        shell.status = format!("Gagal membuka file picker: {error}");
                    }
                    Err(_) => shell.status = "File picker tertutup".to_string(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Unduh body response lewat dialog simpan native.
    pub(crate) fn download_response(&mut self, cx: &mut Context<Self>) {
        let Some(response) = self.response.clone() else {
            self.status = "Belum ada response untuk diunduh".to_string();
            cx.notify();
            return;
        };
        let body = if self.response_pretty {
            response.pretty_body()
        } else {
            response.body.clone()
        };
        let extension = if response.is_json() { "json" } else { "txt" };
        let directory = self.storage.root().join("exports");
        let _ = std::fs::create_dir_all(&directory);
        let receiver = cx.prompt_for_new_path(
            &directory,
            Some(&format!("response-{}.{extension}", response.status)),
        );
        cx.spawn(async move |this, cx| {
            let picked = receiver.await;
            let _ = this.update(cx, |shell, cx| {
                match picked {
                    Ok(Ok(Some(path))) => match std::fs::write(&path, &body) {
                        Ok(()) => {
                            shell.status = format!("Response diunduh ke {}", path.display());
                        }
                        Err(error) => shell.status = format!("Gagal unduh: {error}"),
                    },
                    Ok(Ok(None)) => shell.status = "Unduhan dibatalkan".to_string(),
                    Ok(Err(error)) => {
                        shell.status = format!("Gagal membuka dialog simpan: {error}");
                    }
                    Err(_) => shell.status = "Dialog simpan tertutup".to_string(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn copy_text(&mut self, text: String, label: &str, cx: &mut Context<Self>) {
        if text.is_empty() {
            self.status = format!("{label} kosong, tidak ada yang disalin");
        } else {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
            self.status = format!("{label} disalin ke clipboard");
        }
        cx.notify();
    }

    pub(crate) fn prettify_body(&mut self, cx: &mut Context<Self>) {
        let text = self.body.value().to_string();
        match prettify_json(&text) {
            Some(pretty) => {
                self.push_undo(FocusField::Body, false);
                self.body.set_value(pretty);
                self.apply_editor_to_document();
                self.status = "Body di-prettify".to_string();
            }
            None => {
                self.status = "Body bukan JSON valid, tidak bisa di-prettify".to_string();
            }
        }
        cx.notify();
    }

    /// Auto-save: jadwalkan simpan tab aktif sesudah jeda settings;
    /// ketikan berikutnya membatalkan jadwal sebelumnya (generasi).
    pub(crate) fn schedule_autosave(&mut self, cx: &mut Context<Self>) {
        if !self.settings.auto_save {
            return;
        }
        let dirty_with_origin = self
            .store
            .documents
            .active()
            .is_some_and(|doc| doc.dirty && doc.origin.is_some());
        if !dirty_with_origin {
            return;
        }
        self.autosave_generation += 1;
        let generation = self.autosave_generation;
        let delay = std::time::Duration::from_secs(self.settings.auto_save_delay_secs.max(1));
        let timer = cx.background_executor().timer(delay);
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |shell, cx| {
                if shell.autosave_generation == generation && shell.settings.auto_save {
                    shell.save_active(cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn cycle_environment(&mut self, cx: &mut Context<Self>) {
        let names = self.store.collections.environment_names();
        if names.is_empty() {
            self.status = "Belum ada environment".to_string();
            cx.notify();
            return;
        }
        let current = self
            .store
            .collections
            .active_environment_name()
            .map(ToString::to_string);
        let next = match current {
            None => Some(names[0].clone()),
            Some(name) => {
                let position = names.iter().position(|candidate| candidate == &name);
                match position {
                    Some(index) if index + 1 < names.len() => Some(names[index + 1].clone()),
                    _ => None,
                }
            }
        };
        let _ = self.store.collections.select_environment(next.as_deref());
        self.persist_environments();
        self.status = match &next {
            Some(name) => format!("Environment {name} aktif"),
            None => "Tanpa environment aktif".to_string(),
        };
        cx.notify();
    }

    pub(crate) fn save_all(&mut self, cx: &mut Context<Self>) {
        self.apply_editor_to_document();
        let docs = self.store.documents.documents().to_vec();
        let mut saved = 0_usize;
        for doc in &docs {
            if let Some(origin) = &doc.origin {
                if let Some(existing) = self.store.collections.request_mut(
                    &origin.collection,
                    origin.folder.as_deref(),
                    &origin.request_name,
                ) {
                    *existing = doc.request.clone();
                    saved += 1;
                }
            }
        }
        let names = self.store.collections.collection_names();
        for name in &names {
            if let Some(collection) = self.store.collections.collection(name).cloned() {
                let _ = self.storage.save_collection(&collection);
            }
        }
        for (index, doc) in docs.iter().enumerate() {
            if doc.origin.is_some() {
                let _ = self.store.documents.mark_saved(index);
            }
        }
        self.status = format!("{saved} tab tersimpan ke koleksi");
        cx.notify();
    }
}

impl Shell {
    /// Item command palette: aksi aplikasi + request/koleksi/env/
    /// seksi pengaturan, dicari fuzzy oleh domain.
    pub(crate) fn palette_items(&self) -> Vec<PaletteItem> {
        let mut items: Vec<PaletteItem> = AppAction::all()
            .into_iter()
            .map(|action| {
                PaletteItem::new(
                    action.label(),
                    action.slug(),
                    "Aksi",
                    PaletteAction::App(action),
                )
            })
            .collect();
        for collection in self.store.collections.collections() {
            items.push(PaletteItem::new(
                format!("Koleksi {}", collection.name),
                format!("{} request", collection.requests.len()),
                "Koleksi",
                PaletteAction::OpenCollection(collection.name.clone()),
            ));
            for request in &collection.requests {
                items.push(PaletteItem::new(
                    request.name.clone(),
                    format!("{} {} · {}", request.method, request.url, collection.name),
                    "Request",
                    PaletteAction::OpenRequest {
                        collection: collection.name.clone(),
                        request: request.name.clone(),
                    },
                ));
            }
        }
        for env in self.store.collections.environments() {
            items.push(PaletteItem::new(
                format!("Environment {}", env.name),
                format!("{} variabel", env.variables.len()),
                "Environment",
                PaletteAction::ActivateEnvironment(env.name.clone()),
            ));
        }
        for (section, label) in [
            ("umum", "Umum"),
            ("jaringan", "Jaringan"),
            ("script", "Script & Keybindings"),
            ("cache", "Cache"),
            ("tentang", "Tentang"),
        ] {
            items.push(PaletteItem::new(
                format!("Pengaturan: {label}"),
                section,
                "Pengaturan",
                PaletteAction::OpenSettingsSection(section.to_string()),
            ));
        }
        items
    }

    pub(crate) fn palette_results(&self) -> Vec<PaletteItem> {
        domain::actions::search_palette(&self.palette_items(), self.palette_query.value(), 12)
    }

    pub(crate) fn open_palette(&mut self, cx: &mut Context<Self>) {
        self.palette_query.set_value(String::new());
        self.palette_index = 0;
        self.overlay = Overlay::CommandPalette;
        self.focus = FocusField::Palette;
        cx.notify();
    }

    pub(crate) fn execute_palette(&mut self, item: PaletteItem, cx: &mut Context<Self>) {
        self.overlay = Overlay::None;
        self.focus = FocusField::None;
        match item.action {
            PaletteAction::App(action) => self.execute_app_action(action, cx),
            PaletteAction::OpenRequest {
                collection,
                request,
            } => {
                let folder = self
                    .store
                    .collections
                    .collection(&collection)
                    .and_then(|col| {
                        col.requests
                            .iter()
                            .find(|candidate| candidate.name == request)
                            .and_then(|candidate| candidate.folder.clone())
                    });
                self.open_request(&collection, folder.as_deref(), &request, cx);
            }
            PaletteAction::OpenCollection(name) => {
                self.drawer = DrawerTab::Collections;
                self.sidebar_open = true;
                self.selected_collection = Some(name.clone());
                self.expanded.insert(name.clone());
                self.search.set_value(name);
                self.focus = FocusField::Search;
                cx.notify();
            }
            PaletteAction::OpenSettingsSection(section) => {
                self.open_settings(&section, cx);
            }
            PaletteAction::ActivateEnvironment(name) => {
                let _ = self.store.collections.select_environment(Some(&name));
                self.persist_environments();
                self.status = format!("Environment {name} aktif");
                cx.notify();
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn execute_app_action(&mut self, action: AppAction, cx: &mut Context<Self>) {
        match action {
            AppAction::SendRequest => self.send(cx),
            AppAction::SaveRequest => self.save_active(cx),
            AppAction::SaveAll => self.save_all(cx),
            AppAction::NewTab | AppAction::NewRequest => self.new_tab(cx),
            AppAction::CloseTab => {
                if let Some(index) = self.store.documents.active_index() {
                    self.request_close_tab(index, cx);
                }
            }
            AppAction::CloseOtherTabs => {
                if let Some(index) = self.store.documents.active_index() {
                    self.request_close_other_tabs(index, cx);
                }
            }
            AppAction::ReopenClosedTab => {
                if self.store.documents.reopen_closed().is_some() {
                    self.sync_editor_from_document();
                    self.status = "Tab tertutup dibuka lagi".to_string();
                } else {
                    self.status = "Tidak ada tab tertutup".to_string();
                }
                cx.notify();
            }
            AppAction::NextTab | AppAction::PreviousTab => {
                let len = self.store.documents.len();
                if len > 0 {
                    let current = self.store.documents.active_index().unwrap_or(0);
                    let next = if action == AppAction::NextTab {
                        (current + 1) % len
                    } else {
                        (current + len - 1) % len
                    };
                    self.apply_editor_to_document();
                    let _ = self.store.documents.activate(next);
                    self.sync_editor_from_document();
                }
                cx.notify();
            }
            AppAction::GoToTab(number) => {
                let index = usize::from(number.saturating_sub(1));
                if index < self.store.documents.len() {
                    self.apply_editor_to_document();
                    let _ = self.store.documents.activate(index);
                    self.sync_editor_from_document();
                }
                cx.notify();
            }
            AppAction::CommandPalette => self.open_palette(cx),
            AppAction::SidebarSearch => {
                self.sidebar_open = true;
                self.drawer = DrawerTab::Collections;
                self.focus = FocusField::Search;
                cx.notify();
            }
            AppAction::Import => self.prompt(PromptKind::ImportCollection, "", cx),
            AppAction::CycleEnvironment => self.cycle_environment(cx),
            AppAction::Environments => {
                self.sidebar_open = true;
                self.drawer = DrawerTab::Environments;
                cx.notify();
            }
            AppAction::Collections => {
                self.sidebar_open = true;
                self.drawer = DrawerTab::Collections;
                cx.notify();
            }
            AppAction::Runner => {
                self.sidebar_open = true;
                self.drawer = DrawerTab::Runner;
                cx.notify();
            }
            AppAction::Cookies => {
                self.sidebar_open = true;
                self.drawer = DrawerTab::Cookies;
                cx.notify();
            }
            AppAction::History => {
                self.sidebar_open = true;
                self.drawer = DrawerTab::History;
                cx.notify();
            }
            AppAction::Preferences => self.open_settings("umum", cx),
            AppAction::About => self.open_settings("tentang", cx),
            AppAction::ToggleSidebar => {
                self.sidebar_open = !self.sidebar_open;
                cx.notify();
            }
            AppAction::Prettify => {
                if self.editor_tab == EditorTab::Body {
                    self.prettify_body(cx);
                } else {
                    self.response_pretty = true;
                    self.sync_response_model();
                    self.status = "Response di-prettify".to_string();
                    cx.notify();
                }
            }
            AppAction::ZoomIn | AppAction::ZoomOut | AppAction::ZoomReset => {
                self.settings.zoom_percent = match action {
                    AppAction::ZoomIn => (self.settings.zoom_percent + 10).min(200),
                    AppAction::ZoomOut => self.settings.zoom_percent.saturating_sub(10).max(50),
                    _ => 100,
                };
                self.refresh_theme();
                self.set_zoom
                    .set_value(self.settings.zoom_percent.to_string());
                self.persist_settings();
                self.status = format!("Zoom {}%", self.settings.zoom_percent);
                cx.notify();
            }
            AppAction::OpenDataFolder => {
                let path = self.root_storage.root().clone();
                self.status = match nyawit_core::open_folder_in_explorer(&path) {
                    Ok(()) => format!("Folder data dibuka: {}", path.display()),
                    Err(error) => format!("Gagal membuka folder data: {error}"),
                };
                cx.notify();
            }
            AppAction::OpenExportsFolder => {
                let path = self.storage.root().join("exports");
                let _ = std::fs::create_dir_all(&path);
                self.status = match nyawit_core::open_folder_in_explorer(&path) {
                    Ok(()) => format!("Folder exports dibuka: {}", path.display()),
                    Err(error) => format!("Gagal membuka folder exports: {error}"),
                };
                cx.notify();
            }
            AppAction::Quit => cx.quit(),
            other => {
                self.status = format!(
                    "{} belum tersedia di UI v2 (mesinnya ada di core/domain)",
                    other.label()
                );
                cx.notify();
            }
        }
    }

    // ---- Environment CRUD ----

    pub(crate) fn upsert_env_var(&mut self, cx: &mut Context<Self>) {
        let key = self.env_key.value().trim().to_string();
        let value = self.env_value.value().to_string();
        if key.is_empty() {
            self.status = "Nama variabel tidak boleh kosong".to_string();
            cx.notify();
            return;
        }
        let Some(env_name) = self
            .store
            .collections
            .active_environment_name()
            .map(ToString::to_string)
        else {
            self.status = "Aktifkan environment dulu".to_string();
            cx.notify();
            return;
        };
        if let Some(env) = self.store.collections.environment_mut(&env_name) {
            if let Some(old) = self.env_edit_key.clone() {
                if old != key {
                    env.variables.remove(&old);
                    env.secrets.retain(|secret| secret != &old);
                }
            }
            env.variables.insert(key.clone(), value);
        }
        self.env_key.set_value(String::new());
        self.env_value.set_value(String::new());
        self.env_edit_key = None;
        self.persist_environments();
        self.status = format!("Variabel {key} disimpan ke {env_name}");
        cx.notify();
    }

    pub(crate) fn delete_env_var(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(env_name) = self
            .store
            .collections
            .active_environment_name()
            .map(ToString::to_string)
        {
            if let Some(env) = self.store.collections.environment_mut(&env_name) {
                env.variables.remove(key);
                env.secrets.retain(|secret| secret != key);
            }
            self.persist_environments();
            self.status = format!("Variabel {key} dihapus");
        }
        cx.notify();
    }

    pub(crate) fn toggle_env_secret(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(env_name) = self
            .store
            .collections
            .active_environment_name()
            .map(ToString::to_string)
        {
            let mut now_secret = false;
            if let Some(env) = self.store.collections.environment_mut(&env_name) {
                if env.secrets.iter().any(|secret| secret == key) {
                    env.secrets.retain(|secret| secret != key);
                } else {
                    env.secrets.push(key.to_string());
                    now_secret = true;
                }
            }
            self.persist_environments();
            self.status = if now_secret {
                format!("{key} ditandai secret (dimask)")
            } else {
                format!("{key} tidak lagi secret")
            };
        }
        cx.notify();
    }

    // ---- Editor file `.env` mentah ----

    /// Buka `.env` di folder workspace aktif untuk disunting mentah
    /// di tab Env. File yang belum ada dibuka kosong; baru dibuat
    /// di disk saat disimpan.
    pub(crate) fn open_env_file(&mut self, cx: &mut Context<Self>) {
        let path = self.storage.dotenv_path();
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                self.env_file.set_value(text.clone());
                self.env_file_saved = text;
                self.status = format!(".env dibuka: {}", path.display());
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.env_file.set_value(String::new());
                self.env_file_saved = String::new();
                self.status = format!(
                    ".env belum ada di {} — isi lalu Simpan untuk membuat",
                    path.display()
                );
            }
            Err(error) => {
                self.status = format!("Gagal baca .env {}: {error}", path.display());
                cx.notify();
                return;
            }
        }
        self.env_file_path = Some(path);
        self.env_file_open = true;
        self.focus = FocusField::EnvFile;
        cx.notify();
    }

    /// Muat ulang `.env` dari disk, membuang suntingan belum disimpan.
    pub(crate) fn reload_env_file(&mut self, cx: &mut Context<Self>) {
        self.open_env_file(cx);
    }

    /// Tulis isi editor `.env` apa adanya ke path yang dibuka.
    /// Masalah validasi (duplikat dll) dilaporkan di status tetapi
    /// tidak menghalangi penyimpanan file mentah.
    pub(crate) fn save_env_file(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.env_file_path.clone() else {
            self.status = "Buka .env dulu sebelum menyimpan".to_string();
            cx.notify();
            return;
        };
        let text = normalize_dotenv_text(self.env_file.value());
        if let Some(parent) = path.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                self.status = format!("Gagal buat folder {}: {error}", parent.display());
                cx.notify();
                return;
            }
        }
        match std::fs::write(&path, &text) {
            Ok(()) => {
                // Hanya sentuh model bila normalisasi mengubah teks,
                // agar caret/seleksi editor tidak melompat saat simpan.
                if self.env_file.value() != text {
                    self.env_file.set_value(text.clone());
                }
                self.env_file_saved.clone_from(&text);
                let problems = dotenv_problems(&text);
                let entries = domain::DotEnvDocument::parse(&text).entries().len();
                self.status = if problems.is_empty() {
                    format!(".env tersimpan ({entries} variabel): {}", path.display())
                } else {
                    format!(
                        ".env tersimpan ({entries} variabel) — peringatan: {}",
                        problems.join("; ")
                    )
                };
            }
            Err(error) => {
                self.status = format!("Gagal simpan .env {}: {error}", path.display());
            }
        }
        cx.notify();
    }

    pub(crate) fn close_env_file(&mut self, cx: &mut Context<Self>) {
        self.env_file_open = false;
        self.env_file_path = None;
        self.env_file.set_value(String::new());
        self.env_file_saved = String::new();
        if self.focus == FocusField::EnvFile {
            self.focus = FocusField::None;
        }
        cx.notify();
    }

    // ---- Cookie CRUD ----

    pub(crate) fn upsert_cookie(&mut self, cx: &mut Context<Self>) {
        let name = self.cookie_name.value().trim().to_string();
        let value = self.cookie_value.value().to_string();
        let domain = self.cookie_domain.value().trim().to_string();
        if name.is_empty() || domain.is_empty() {
            self.status = "Nama dan domain cookie wajib diisi".to_string();
            cx.notify();
            return;
        }
        self.cookies
            .upsert(domain::cookies::Cookie::new(name.clone(), value, domain));
        self.cookie_name.set_value(String::new());
        self.cookie_value.set_value(String::new());
        self.persist_cookies();
        self.status = format!("Cookie {name} disimpan");
        cx.notify();
    }

    // ---- Runner ----

    #[allow(clippy::too_many_lines)]
    pub(crate) fn run_collection(&mut self, cx: &mut Context<Self>) {
        if self.runner_running {
            self.status = "Runner sedang berjalan".to_string();
            cx.notify();
            return;
        }
        let Some(name) = self
            .runner_collection
            .clone()
            .or_else(|| self.selected_collection.clone())
            .or_else(|| self.store.collections.collection_names().first().cloned())
        else {
            self.status = "Belum ada koleksi untuk dijalankan".to_string();
            cx.notify();
            return;
        };
        let Some(collection) = self.store.collections.collection(&name).cloned() else {
            self.status = format!("Koleksi {name} tidak ditemukan");
            cx.notify();
            return;
        };
        let config = domain::RunnerConfig {
            name: format!("Runner {name}"),
            collection_name: name.clone(),
            selected: Vec::new(),
            folder: self.runner_folder.value().trim().to_string(),
            delay_ms: self.runner_delay.value().trim().parse().unwrap_or(0),
            include_tags: split_csv(self.runner_tags.value()),
            exclude_tags: Vec::new(),
            bail: self.runner_bail,
            tests_only: self.runner_tests_only,
            data_file: self.runner_data.value().trim().to_string(),
        };
        let data_rows = if config.data_file.is_empty() {
            Vec::new()
        } else {
            match std::fs::read_to_string(&config.data_file)
                .map_err(|e| e.to_string())
                .and_then(|text| {
                    domain::parse_data_file(
                        &text,
                        config.data_file.to_lowercase().ends_with(".json"),
                    )
                }) {
                Ok(rows) => rows,
                Err(error) => {
                    self.status = format!("Gagal membaca data file: {error}");
                    cx.notify();
                    return;
                }
            }
        };
        let plan = domain::plan_runs(&collection, &config, &data_rows);
        if plan.is_empty() {
            self.status = "Tidak ada request yang cocok dengan filter runner".to_string();
            cx.notify();
            return;
        }
        let env = self
            .store
            .collections
            .active_environment()
            .cloned()
            .unwrap_or_else(|| Environment::new(""));
        let settings = self.settings.clone();
        let storage = self.root_storage.clone();
        let total = plan.len();
        // Token Stop bersama: disimpan di shell agar tombol Stop
        // bisa membatalkan run di thread latar ini.
        let cancel = domain::CancellationToken::new();
        self.runner_running = true;
        self.runner_cancel = Some(cancel.clone());
        self.runner_results = vec![format!("Menjalankan {total} request dari {name}…")];
        self.status = format!("Runner {name} berjalan ({total} request)");
        cx.notify();
        // Hasil dialirkan per request (bukan sekali di akhir) agar
        // hasil parsial terlihat dan tetap ada saat run dihentikan.
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        std::thread::spawn(move || {
            let runner =
                nyawit_core::ScriptedRunner::new(Some(storage)).with_cancellation_token(cancel);
            let mut state = runner.initial_state(&settings, &env, Some(&collection), "");
            let prompt: domain::scripting::PromptFn = Rc::new(|_| None);
            let report = runner.run_plan(
                &collection,
                &config,
                &plan,
                &settings,
                &mut state,
                &prompt,
                |result, planned| {
                    let status = result
                        .response
                        .as_ref()
                        .map_or_else(|| "—".to_string(), |r| r.status.to_string());
                    let mark = if result.skipped {
                        "↷"
                    } else if result.all_passed() {
                        "✓"
                    } else {
                        "✗"
                    };
                    let _ = tx.send(format!(
                        "{mark} [{}] {} {} → {}{}",
                        planned.iteration + 1,
                        result.request.method,
                        result.request.name,
                        status,
                        result
                            .error
                            .as_ref()
                            .map_or_default(|error| format!(" · {error}"))
                    ));
                },
            );
            let summary = if report.cancelled {
                format!(
                    "Dihentikan: {} dari {} langkah jalan, {} lulus, {} gagal, {} dilewati (hasil parsial di atas)",
                    report.records.len(),
                    report.planned_total,
                    report.passed(),
                    report.failed(),
                    report.skipped()
                )
            } else {
                format!(
                    "Selesai: {} dari {} langkah, {} lulus, {} gagal, {} dilewati",
                    report.records.len(),
                    report.planned_total,
                    report.passed(),
                    report.failed(),
                    report.skipped()
                )
            };
            let _ = tx.send(summary);
        });
        cx.spawn(async move |this, cx| {
            let mut last_line: Option<String> = None;
            while let Some(line) = rx.recv().await {
                last_line = Some(line.clone());
                let _ = this.update(cx, |shell, cx| {
                    shell.runner_results.push(line);
                    cx.notify();
                });
            }
            let _ = this.update(cx, |shell, cx| {
                shell.runner_running = false;
                shell.runner_cancel = None;
                shell.status = last_line.unwrap_or_else(|| {
                    "Runner berhenti tak terduga (hasil parsial di atas)".to_string()
                });
                shell.cookies = shell.root_storage.load_cookies().unwrap_or_default();
                cx.notify();
            });
        })
        .detach();
    }

    /// Tombol Stop runner: batalkan run yang sedang jalan secara
    /// graceful — request yang sudah terkirim diselesaikan, delay
    /// antar request diinterupsi, request berikutnya tidak dikirim,
    /// dan hasil parsial yang sudah jalan tetap ditampilkan.
    pub(crate) fn stop_collection_run(&mut self, cx: &mut Context<Self>) {
        let Some(cancel) = &self.runner_cancel else {
            return;
        };
        if cancel.is_cancelled() {
            return;
        }
        cancel.cancel();
        self.status =
            "Menghentikan runner… (request berjalan diselesaikan, sisanya dibatalkan)".to_string();
        cx.notify();
    }
}

pub(crate) fn split_csv(text: &str) -> Vec<String> {
    text.split(',')
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

/// Ukuran folder rekursif (untuk seksi Cache), dibatasi kedalaman.
pub(crate) fn dir_size(path: &Path) -> u64 {
    let mut total = 0_u64;
    let mut stack: Vec<PathBuf> = vec![path.to_path_buf()];
    let mut visited = 0_usize;
    while let Some(dir) = stack.pop() {
        visited += 1;
        if visited > 2000 {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                total += meta.len();
            }
        }
    }
    total
}
