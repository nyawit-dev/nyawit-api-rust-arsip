//! Modul: `workspace` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    pub(crate) fn switch_workspace(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(storage) = self.container.storage.clone() else {
            self.status_left = "storage tidak tersedia".into();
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
                        self.sync_workspace_texts();
                        self.refresh_collections(cx);
                        self.refresh_environments(cx);
                        self.refresh_history(cx);
                        self.refresh_cookies(cx);
                        self.sync_editor_variables(cx);
                        let mocks = ws_storage.load_mocks().unwrap_or_default();
                        let view = self.panels.mock.clone();
                        view.update(cx, |view, cx| view.set_mocks(mocks, cx));
                        self.push_log(&format!("pindah workspace ke {active}"));
                        self.status_left = format!("workspace aktif: {active}").into();
                    }
                    Err(error) => {
                        self.status_left = format!("pindah workspace gagal: {error}").into();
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
                self.push_log(&format!("workspace {created} dibuat"));
                self.status_left = format!("workspace {created} dibuat").into();
            }
            Err(error) => self.status_left = error.into(),
        }
        cx.notify();
    }
    pub(crate) fn save_workspace_overview(&mut self, cx: &mut Context<Self>) {
        let docs = self.workspace.docs_text.clone();
        let variables: Vec<Variable> = self
            .workspace
            .vars_text
            .lines()
            .filter_map(|line| {
                let (key, value) = line.trim().split_once('=')?;
                let (secret, key) = match key.trim().strip_prefix('!') {
                    Some(stripped) => (true, stripped.trim()),
                    None => (false, key.trim()),
                };
                if key.is_empty() {
                    None
                } else {
                    Some(Variable {
                        name: key.to_string(),
                        value: value.trim().to_string(),
                        secret,
                        enabled: true,
                    })
                }
            })
            .collect();
        let active = self.workspace.registry.active.clone();
        if let Some(workspace) = self.workspace.registry.get_mut(&active) {
            workspace.docs = docs;
            workspace.variables = variables;
        }
        self.persist_registry();
        self.sync_editor_variables(cx);
        self.status_left = format!("overview workspace {active} tersimpan").into();
        cx.notify();
    }
    pub(crate) fn move_collection_workspace(
        &mut self,
        collection: &str,
        target: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(storage) = self.container.storage.clone() else {
            return;
        };
        let from = self.workspace.registry.active.clone();
        let result = (|| -> Result<String, String> {
            let (_, target_storage) = storage
                .workspace_storage(target)
                .map_err(|e| e.to_string())?;
            let moved = storage
                .move_collection_to(collection, &target_storage)
                .map_err(|e| e.to_string())?;
            self.workspace
                .registry
                .move_collection(&moved.name, &from, target)?;
            storage
                .save_registry(&self.workspace.registry)
                .map_err(|e| e.to_string())?;
            Ok(moved.name)
        })();
        match result {
            Ok(name) => {
                self.push_log(&format!("collection {name} pindah {from} -> {target}"));
                self.status_left = format!("collection {name} pindah ke {target}").into();
                self.refresh_collections(cx);
            }
            Err(error) => self.status_left = format!("pindah collection gagal: {error}").into(),
        }
        cx.notify();
    }
    /// Jalankan perintah Git Studio di thread latar.
    pub(crate) fn run_git(&mut self, dir: &str, command: GitCommand, cx: &mut Context<Self>) {
        let dir = if dir.trim().is_empty() {
            self.container
                .storage
                .as_ref()
                .map_or_else(|| ".".to_string(), |s| s.root().display().to_string())
        } else {
            dir.trim().to_string()
        };
        self.push_log(&format!("git {command:?} di {dir}"));
        self.status_left = "git berjalan...".into();
        cx.notify();
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let repo = nyawit_core::GitRepo::new(&dir);
                    let output = match &command {
                        GitCommand::Refresh => repo.status().map(|status| status.summary()),
                        GitCommand::Init => repo.init(),
                        GitCommand::StageAll => repo.stage(&[]).map(|_| "semua ter-stage".into()),
                        GitCommand::Stage(path) => repo
                            .stage(std::slice::from_ref(path))
                            .map(|_| format!("{path} ter-stage")),
                        GitCommand::UnstageAll => repo.unstage(&[]).map(|_| "semua unstage".into()),
                        GitCommand::Commit(message) => repo.commit(message),
                        GitCommand::SwitchBranch(name) => repo.switch_branch(name),
                        GitCommand::CreateBranch(name) => repo.create_branch(name),
                        GitCommand::Pull => repo.pull(),
                        GitCommand::Push => repo.push(),
                        GitCommand::Stash => repo.stash(""),
                        GitCommand::StashPop => repo.stash_pop(),
                        GitCommand::StashList => repo.stash_list(),
                        GitCommand::Log => repo.log(30).map(|commits| {
                            commits
                                .iter()
                                .map(domain::GitCommit::label)
                                .collect::<Vec<_>>()
                                .join("\n")
                        }),
                        GitCommand::Diff(path, staged) => {
                            repo.diff(path.as_deref(), *staged).map(|diff| {
                                if diff.trim().is_empty() {
                                    "(tidak ada diff)".to_string()
                                } else {
                                    diff
                                }
                            })
                        }
                        GitCommand::Clone(url) => {
                            nyawit_core::GitRepo::clone(url, std::path::Path::new(&dir))
                        }
                    };
                    let status = repo.status().ok();
                    let branches = repo.branches().unwrap_or_default();
                    (output, status, branches)
                })
                .await;
            let () = entity.update(cx, |this, cx| {
                let (output, status, branches) = result;
                let text = match &output {
                    Ok(text) if text.trim().is_empty() => "(selesai)".to_string(),
                    Ok(text) => text.clone(),
                    Err(error) => format!("git gagal: {error}"),
                };
                this.push_log(text.lines().next().unwrap_or_default());
                this.status_left = text.lines().next().unwrap_or_default().to_string().into();
                let view = this.panels.git.clone();
                view.update(cx, |view, cx| view.set_result(status, branches, &text, cx));
                this.refresh_collections(cx);
                cx.notify();
            });
        })
        .detach();
    }
    pub(crate) fn open_collection_app(&mut self, title: &str, html: &str, cx: &mut Context<Self>) {
        if html.trim().is_empty() {
            self.status_left = "Collection App kosong; isi HTML di settings Lanjutan".into();
        } else {
            match nyawit_core::open_html_in_browser(html, title) {
                Ok(path) => {
                    self.push_log(&format!(
                        "Collection App {title} dibuka di browser ({path})"
                    ));
                    self.status_left = format!("app {title} dibuka di browser sistem").into();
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
            self.status_left = format!("collection {name} tidak ditemukan").into();
            cx.notify();
            return;
        };
        let source = collection
            .openapi
            .as_ref()
            .map_or_else(String::new, |sync| sync.source.clone());
        if source.trim().is_empty() {
            self.status_left =
                "sumber OpenAPI kosong; isi openapi=<url|file> di settings Lanjutan".into();
            self.nav.go(SidebarSection::Specs);
            cx.notify();
            return;
        }
        self.status_left = format!("memeriksa spec {source}...").into();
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
                        this.specs.lines = lines;
                        this.nav.go(SidebarSection::Specs);
                        this.status_left =
                            this.specs.lines.first().cloned().unwrap_or_default().into();
                        this.push_log(&format!(
                            "OpenAPI {} {name}: {}",
                            if sync { "sync" } else { "check" },
                            this.specs.lines.first().cloned().unwrap_or_default()
                        ));
                        this.refresh_collections(cx);
                    }
                    Err(error) => {
                        this.specs.lines = vec![format!("gagal: {error}")];
                        this.status_left = format!("OpenAPI gagal: {error}").into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    /// Viewer spec mandiri dari field sumber (file/URL).
    pub(crate) fn view_spec_source(&mut self, cx: &mut Context<Self>) {
        let source = self.specs.source_text.trim().to_string();
        if source.is_empty() {
            self.status_left = "isi path/URL spec dulu".into();
            cx.notify();
            return;
        }
        self.status_left = format!("memuat spec {source}...").into();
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
                    let (title, version) = migration::spec_info(&text)?;
                    let endpoints = migration::spec_endpoints(&text)?;
                    let mut lines =
                        vec![format!("{title} {version} — {} endpoint", endpoints.len())];
                    lines.extend(endpoints.iter().map(domain::SpecEndpoint::label));
                    Ok::<Vec<String>, String>(lines)
                })
                .await;
            let () = entity.update(cx, |this, cx| {
                match result {
                    Ok(lines) => {
                        this.status_left = lines.first().cloned().unwrap_or_default().into();
                        this.specs.lines = lines;
                    }
                    Err(error) => {
                        this.specs.lines = vec![format!("gagal: {error}")];
                        this.status_left = format!("spec gagal: {error}").into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
