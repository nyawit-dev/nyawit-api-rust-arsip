//! Modul: `workspace` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    pub(crate) fn switch_workspace(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(storage) = self.container.storage.clone() else {
            self.status_left = "Penyimpanan tidak tersedia".into();
            cx.notify();
            return;
        };
        match self.workspace.registry.switch(name) {
            Ok(active) => {
                Shell::report_save(
                    &mut self.status_left,
                    storage.save_registry(&self.workspace.registry),
                    "simpan",
                );
                match storage.workspace_storage(&active) {
                    Ok((registry, ws_storage)) => {
                        self.workspace.registry = registry;
                        self.container = AppContainer::with_storage(Some(ws_storage.clone()));
                        self.session = ws_storage.load_session().unwrap_or_default();
                        self.services.watcher = nyawit_core::DataWatcher::new(
                            &ws_storage.collections_dir(),
                            &ws_storage.dotenv_path(),
                        )
                        .ok();
                        self.workspace.collection_context = None;
                        self.workspace.collection_auth = Auth::None;
                        self.workspace.menu_open = false;
                        self.refresh_collections(cx);
                        self.refresh_environments(cx);
                        self.refresh_history(cx);
                        self.refresh_cookies(cx);
                        self.sync_editor_variables(cx);
                        self.push_log(&format!("pindah workspace ke {active}"));
                        self.status_left = format!("Workspace aktif: {active}").into();
                    }
                    Err(error) => {
                        self.status_left = format!("Pindah workspace gagal: {error}").into();
                    }
                }
            }
            Err(error) => self.status_left = error.into(),
        }
        cx.notify();
    }
    pub(crate) fn create_workspace(&mut self, cx: &mut Context<Self>) {
        let name = self.workspace.name_text.trim().to_string();
        match self.workspace.registry.create(&name) {
            Ok(created) => {
                self.persist_registry();
                if let Some(storage) = &self.container.storage {
                    let _ = storage.workspace_storage(&created);
                }
                self.workspace.name_text.clear();
                self.push_log(&format!("Workspace {created} dibuat"));
                self.status_left = format!("Workspace {created} dibuat").into();
            }
            Err(error) => self.status_left = error.into(),
        }
        cx.notify();
    }
    pub(crate) fn open_collection_app(&mut self, title: &str, html: &str, cx: &mut Context<Self>) {
        if html.trim().is_empty() {
            self.status_left =
                "Collection App kosong; isi HTML di pengaturan lanjutan koleksi".into();
        } else {
            match nyawit_core::open_html_in_browser(html, title) {
                Ok(path) => {
                    self.push_log(&format!(
                        "Collection App {title} dibuka di browser ({path})"
                    ));
                    self.status_left = format!("App {title} dibuka di browser sistem").into();
                }
                Err(error) => self.status_left = error.into(),
            }
        }
        cx.notify();
    }
    /// Cek/sinkron `OpenAPI` collection (fetch URL/file di latar).
    pub(crate) fn openapi_check(&mut self, name: &str, sync: bool, cx: &mut Context<Self>) {
        let name = name.to_string();
        let Some(storage) = self.container.storage.clone() else {
            return;
        };
        let collection = storage
            .load_collections()
            .unwrap_or_default()
            .into_iter()
            .find(|collection| collection.name == name);
        let Some(mut collection) = collection else {
            self.status_left = format!("Koleksi {name} tidak ditemukan").into();
            cx.notify();
            return;
        };
        let source = collection
            .openapi
            .as_ref()
            .map_or_else(String::new, |sync| sync.source.clone());
        if source.trim().is_empty() {
            self.status_left =
                "Sumber OpenAPI kosong; isi openapi=<url|file> di pengaturan lanjutan koleksi"
                    .into();
            cx.notify();
            return;
        }
        self.status_left = format!("Memeriksa spec {source}…").into();
        cx.notify();
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let text = if source.starts_with("http://") || source.starts_with("https://") {
                        nyawit_core::fetch_text_blocking(&source)?
                    } else {
                        std::fs::read_to_string(&source)
                            .map_err(|e| format!("baca spec {source}: {e}"))?
                    };
                    if sync {
                        let diff = migration::sync_collection_from_openapi(
                            &mut collection,
                            &text,
                            &source,
                            &nyawit_core::now_timestamp(),
                        )?;
                        storage
                            .save_collection(&collection)
                            .map_err(|e| e.to_string())?;
                        Ok::<Vec<String>, String>(diff.lines())
                    } else {
                        let endpoints = migration::spec_endpoints(&text)?;
                        let old = collection
                            .openapi
                            .as_ref()
                            .map_or_else(Vec::new, |sync| sync.endpoints.clone());
                        let mut lines = domain::diff_endpoints(&old, &endpoints).lines();
                        lines.push("Endpoint spec saat ini:".to_string());
                        lines.extend(endpoints.iter().map(domain::SpecEndpoint::label));
                        Ok(lines)
                    }
                })
                .await;
            let () = entity.update(cx, |this, cx| {
                match result {
                    Ok(lines) => {
                        this.status_left = lines.first().cloned().unwrap_or_default().into();
                        this.push_log(&format!(
                            "OpenAPI {} {name}: {}",
                            if sync { "sync" } else { "check" },
                            lines.join(" · ")
                        ));
                        this.refresh_collections(cx);
                    }
                    Err(error) => {
                        this.status_left = format!("OpenAPI gagal: {error}").into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
