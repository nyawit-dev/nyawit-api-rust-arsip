//! Modul: `services` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn send_request(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        match request.kind {
            RequestKind::WebSocket => {
                let index = self.workbench.tabs.active;
                if let Some(tab) = self.workbench.tabs.items.get(index) {
                    let websocket = tab.websocket.clone();
                    websocket.update(cx, |view, cx| view.load_request(request, cx));
                }
                let config = self.prepare_ws_config(&WsConfig::from_request(request));
                self.connect_websocket(index, config, cx);
                return;
            }
            RequestKind::Grpc => {
                let index = self.workbench.tabs.active;
                if let Some(tab) = self.workbench.tabs.items.get(index) {
                    let grpc = tab.grpc.clone();
                    grpc.update(cx, |view, cx| view.load_request(request, cx));
                    let mut config = grpc.read(cx).config();
                    let prepared = usecases::prepare_collection_request(
                        request,
                        &self.active_environment(),
                        Some(&self.workspace.collection_auth),
                    );
                    config.auth = prepared.auth;
                    if prepared.url.contains("://") {
                        config.url = prepared.url;
                    }
                    if config.proto_path.trim().is_empty() {
                        if let Some(proto) = self
                            .workspace
                            .collection_context
                            .as_ref()
                            .and_then(|collection| collection.protobuf.first_proto())
                        {
                            config.proto_path = proto.to_string();
                        }
                    }
                    self.grpc_call(index, &config, false, cx);
                }
                return;
            }
            RequestKind::Http | RequestKind::GraphQl => {}
        }
        // Jalur scripting: pre/post/tests script + assertion +
        // scope variabel lewat ScriptedRunner (core). Prompt
        // variable diambil dari field GUI Settings.
        let collection = self.workspace.collection_context.clone();
        let settings = collection.as_ref().map_or_else(
            || self.settings.clone(),
            |c| c.effective_settings(&self.settings),
        );
        let workspace_vars = self.workspace_variables();
        let runner = self.container.scripted_runner.clone();
        let env = self.active_environment();
        let request = request.clone();
        let prompt_values: BTreeMap<String, String> = settings
            .prompt_variables
            .iter()
            .map(|var| (var.name.clone(), var.value.clone()))
            .collect();
        self.status_left = "mengirim...".into();
        if let Some(tab) = self.workbench.tabs.items.get(self.workbench.tabs.active) {
            let view = tab.response.clone();
            view.update(cx, |view, cx| view.set_loading(true, cx));
            let entry = TimelineEntry {
                label: format!("kirim {} {}", request.method, request.name),
                detail: request.url.clone(),
                at_ms: self.devtools.started_at.elapsed().as_millis(),
            };
            view.update(cx, |view, cx| view.append_timeline(entry, cx));
        }
        cx.notify();

        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let mut state = runner.initial_state_with_workspace(
                        &settings,
                        &env,
                        collection.as_ref(),
                        "",
                        &workspace_vars,
                    );
                    let prompt: PromptFn = Rc::new(move |name| prompt_values.get(name).cloned());
                    runner.run_single(
                        &request,
                        collection.as_ref(),
                        &settings,
                        &mut state,
                        &prompt,
                    )
                })
                .await;
            let () = entity.update(cx, |this, cx| {
                let passed = result.tests.iter().filter(|test| test.passed).count();
                if let Some(response) = &result.response {
                    this.devtools.send_timings.push(format!(
                        "{} {} {} -> {} ({} ms, {} byte)",
                        nyawit_core::now_timestamp(),
                        result.request.method,
                        result.request.name,
                        response.status,
                        response.duration_ms,
                        response.size_bytes
                    ));
                    if this.devtools.send_timings.len() > 100 {
                        this.devtools
                            .send_timings
                            .drain(..this.devtools.send_timings.len() - 100);
                    }
                    this.push_log(&format!(
                        "kirim {} {} -> {} ({} ms)",
                        result.request.method,
                        result.request.name,
                        response.status,
                        response.duration_ms
                    ));
                    this.status_left = format!(
                        "status {} · test {passed}/{}",
                        response.status,
                        result.tests.len()
                    )
                    .into();
                    this.status_right =
                        format!("{} ms · {} byte", response.duration_ms, response.size_bytes)
                            .into();
                    if let Some(uc) = &this.container.manage_history {
                        let _ = uc.execute_record(
                            nyawit_core::now_timestamp(),
                            result.request.clone(),
                            response,
                        );
                    }
                    if let Some(tab) = this
                        .workbench
                        .tabs
                        .items
                        .get_mut(this.workbench.tabs.active)
                    {
                        tab.last_response = Some(response.clone());
                        let view = tab.response.clone();
                        let entry = TimelineEntry {
                            label: format!("response {}", response.status),
                            detail: format!(
                                "{} ms · {} byte",
                                response.duration_ms, response.size_bytes
                            ),
                            at_ms: this.devtools.started_at.elapsed().as_millis(),
                        };
                        view.update(cx, |view, cx| {
                            view.set_response(response, cx);
                            view.append_timeline(entry, cx);
                            view.set_script_results(
                                result.tests.clone(),
                                result.logs.clone(),
                                result.visualize_html.clone(),
                                cx,
                            );
                        });
                    }
                    this.refresh_history(cx);
                    this.refresh_cookies(cx);
                } else {
                    this.status_left = if result.skipped {
                        "dilewati oleh bru.skipRequest()".into()
                    } else {
                        format!("gagal: {}", result.error.clone().unwrap_or_default()).into()
                    };
                    if let Some(tab) = this.workbench.tabs.items.get(this.workbench.tabs.active) {
                        let view = tab.response.clone();
                        let error = result.error.clone().unwrap_or_default();
                        let entry = TimelineEntry {
                            label: "gagal".to_string(),
                            detail: error.clone(),
                            at_ms: this.devtools.started_at.elapsed().as_millis(),
                        };
                        view.update(cx, |view, cx| {
                            view.clear(cx);
                            if !error.is_empty() {
                                view.set_error(error, cx);
                            }
                            view.append_timeline(entry, cx);
                            view.set_script_results(
                                result.tests.clone(),
                                result.logs.clone(),
                                result.visualize_html.clone(),
                                cx,
                            );
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(crate) fn save_request(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        self.save_tab_request(self.workbench.tabs.active, request, cx);
    }

    pub(crate) fn save_tab_request(
        &mut self,
        tab_index: usize,
        request: &ApiRequest,
        cx: &mut Context<Self>,
    ) {
        // Gabungkan konfigurasi panel WebSocket/gRPC ke request.
        let mut merged = request.clone();
        if let Some(tab) = self.workbench.tabs.items.get(tab_index) {
            match tab.kind {
                RequestKind::WebSocket => {
                    let config = tab.websocket.read(cx).config();
                    merged.url = config.url;
                    merged.headers = config.headers;
                }
                RequestKind::Grpc => {
                    let config = tab.grpc.read(cx).config();
                    merged.url = config.url;
                    merged.headers = config.metadata;
                    merged.grpc = Some(tab.grpc.read(cx).grpc_config());
                    merged.body = RequestBody::Json(config.data_text);
                }
                RequestKind::Http | RequestKind::GraphQl => {}
            }
        }
        let request = &merged;
        let Some(uc) = &self.container.manage_collections else {
            self.status_left = "storage tidak tersedia".into();
            cx.notify();
            return;
        };
        let origin = self
            .workbench
            .tabs
            .items
            .get(tab_index)
            .and_then(|tab| tab.origin.clone());
        let target_collection = origin
            .as_ref()
            .map(|o| o.collection.as_str())
            .filter(|name| !name.is_empty() && *name != "(riwayat)")
            .unwrap_or("Tersimpan")
            .to_string();
        let mut collections = uc.execute_list().unwrap_or_default();
        let target = collections
            .iter_mut()
            .find(|c| c.name == target_collection)
            .map_or_else(
                || Collection {
                    name: target_collection.clone(),
                    auth: self.workspace.collection_auth.clone(),
                    requests: vec![request.clone()],
                    ..Collection::default()
                },
                |c| {
                    let matched_idx = origin
                        .as_ref()
                        .filter(|o| o.collection == target_collection)
                        .and_then(|o| c.requests.iter().position(|r| r.name == o.request))
                        .or_else(|| {
                            c.requests
                                .iter()
                                .position(|r| r.name == request.name && r.url == request.url)
                        })
                        .or_else(|| {
                            (target_collection != "Tersimpan")
                                .then(|| c.requests.iter().position(|r| r.name == request.name))
                                .flatten()
                        });
                    if let Some(idx) = matched_idx {
                        c.requests[idx] = request.clone();
                    } else {
                        c.requests.push(request.clone());
                    }
                    c.clone()
                },
            );
        Shell::report_save(&mut self.status_left, uc.execute_save(&target), "simpan");
        if self
            .workspace
            .collection_context
            .as_ref()
            .is_some_and(|c| c.name == target.name)
        {
            self.workspace.collection_context = Some(target.clone());
        }
        if let Some(tab) = self.workbench.tabs.items.get_mut(tab_index) {
            tab.origin = Some(DocumentOrigin {
                workspace: self.workspace.registry.active.clone(),
                collection: target.name.clone(),
                request: request.name.clone(),
            });
            let editor = tab.editor.clone();
            editor.update(cx, feature_editor::EditorView::mark_saved);
        }
        self.refresh_collections(cx);
        self.persist_session(cx);
        self.status_left = format!("request tersimpan ke collection {}", target.name).into();
        cx.notify();
    }
    /// Import auto-detect (Postman/Bruno folder/OpenAPI/Insomnia/
    /// WSDL/YAML/cURL) lewat `pkg/migration`; hasil disimpan
    /// sebagai YAML `*.nyawit.yaml` + environment ikut terbawa.
    pub(crate) fn import_collection(&mut self, path: &str, cx: &mut Context<Self>) {
        // Path hasil salin dari Windows Explorer sering terbungkus
        // tanda kutip: "D:\Proyek\collection" harus tetap terbaca.
        let path = path.trim().trim_matches('"').trim_matches('\'');
        self.services.import_loading = true;
        self.services.import_error = None;
        self.services.last_import_path = path.to_string();
        self.status_left = format!("mengimport {path}...").into();
        cx.notify();
        let path_ref = std::path::Path::new(path);
        let result = match &self.container.import_collection {
            Some(uc) => uc.execute_path_and_save(path_ref),
            None => migration::import_path(path_ref),
        };
        match result {
            Ok(mut imported) => {
                if imported.format == migration::ImportFormat::OpenApi {
                    if let Some(sync) = &mut imported.collection.openapi {
                        sync.source = path.to_string();
                        sync.last_synced = nyawit_core::now_timestamp();
                    }
                    if let Some(storage) = &self.container.storage {
                        Shell::report_save(
                            &mut self.status_left,
                            storage.save_collection(&imported.collection),
                            "simpan",
                        );
                    }
                }
                let count = imported.collection.requests.len();
                let env_count = imported.environments.len();
                self.refresh_collections(cx);
                self.refresh_environments(cx);
                let panel = self.panels.collections.clone();
                panel.update(cx, feature_collections::CollectionsView::clear_import_path);
                self.status_left = format!(
                    "import {} {}: {count} request, {env_count} environment",
                    imported.format.label(),
                    imported.collection.name
                )
                .into();
                if !imported.warnings.is_empty() {
                    let first = imported.warnings[0].clone();
                    self.services.import_error = Some(format!(
                        "Import selesai dengan {} peringatan: {}",
                        imported.warnings.len(),
                        imported.warnings.join("; ")
                    ));
                    self.status_left = format!(
                        "import {} {} selesai, {} file dilewati: {first}",
                        imported.format.label(),
                        imported.collection.name,
                        imported.warnings.len()
                    )
                    .into();
                }
            }
            Err(error) => {
                self.services.import_error = Some(format!("Import gagal: {error}"));
                self.status_left = format!("import gagal: {error}").into();
            }
        }
        self.services.import_loading = false;
        cx.notify();
    }
    /// Export collection ke YAML di folder data
    /// `exports/<slug>.nyawit.yaml` (format simpan kita).
    pub(crate) fn export_collection(&mut self, name: &str, cx: &mut Context<Self>) {
        let result = (|| -> Result<String, String> {
            let collections = self
                .container
                .manage_collections
                .as_ref()
                .ok_or("storage tidak tersedia")?
                .execute_list()
                .map_err(|e| e.to_string())?;
            let collection = collections
                .iter()
                .find(|collection| collection.name == name)
                .ok_or_else(|| format!("collection {name} tidak ditemukan"))?;
            let text = self
                .container
                .export_collection
                .execute(collection, migration::ExportFormat::Yaml)?;
            let storage = self
                .container
                .storage
                .as_ref()
                .ok_or("storage tidak tersedia")?;
            let dir = storage.root().join("exports");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let slug: String = name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() {
                        c.to_ascii_lowercase()
                    } else {
                        '-'
                    }
                })
                .collect();
            let path = dir.join(format!("{slug}.nyawit.yaml"));
            std::fs::write(&path, text).map_err(|e| e.to_string())?;
            Ok(path.display().to_string())
        })();
        self.status_left = match result {
            Ok(path) => format!("export YAML ditulis ke {path}").into(),
            Err(error) => format!("export gagal: {error}").into(),
        };
        cx.notify();
    }
    /// Snapshot sesi (tab aktif/tertutup/recent/runner config) ke
    /// `session.yaml` untuk restore saat aplikasi dibuka lagi.
    /// Laporkan error simpan ke status bar (tidak ditelan).
    pub(crate) fn report_save<E: std::fmt::Display>(
        status: &mut SharedString,
        result: Result<(), E>,
        what: &str,
    ) {
        if let Err(error) = result {
            *status = format!("gagal {what}: {error}").into();
        }
    }

    pub(crate) fn persist_session(&mut self, cx: &mut Context<Self>) {
        self.session.tabs = self
            .workbench
            .tabs
            .items
            .iter()
            .map(|tab| tab.editor.read(cx).build_request())
            .collect();
        self.session.active_tab = self.workbench.tabs.active;
        self.session.tab_ids = self
            .workbench
            .tabs
            .items
            .iter()
            .map(|tab| tab.id.clone())
            .collect();
        self.session.tab_origins = self
            .workbench
            .tabs
            .items
            .iter()
            .map(|tab| {
                tab.origin
                    .as_ref()
                    .map_or_else(String::new, DocumentOrigin::encode)
            })
            .collect();
        self.session.surface_mode = self.nav.current().info().id.to_string();
        self.session.panel_all_tab = self.nav.all_tab.id().to_string();
        self.session.settings_section = self.settings_ui.section().id().to_string();
        if let Some(storage) = &self.container.storage {
            if let Err(error) = storage.save_session(&self.session) {
                self.status_left = format!("gagal simpan sesi: {error}").into();
            }
        }
    }
    /// Muat `.env` folder data sebagai variabel global (tidak
    /// menimpa settings tersimpan; secret dimask di log).
    pub(crate) fn apply_dotenv(&mut self, cx: &mut Context<Self>) {
        let Some(storage) = &self.container.storage else {
            return;
        };
        let vars = nyawit_core::load_dotenv(&storage.dotenv_path());
        if vars.is_empty() {
            return;
        }
        for (name, value) in &vars {
            if let Some(existing) = self
                .settings
                .global_variables
                .iter_mut()
                .find(|var| &var.name == name)
            {
                existing.value.clone_from(value);
            } else {
                self.settings.global_variables.push(Variable {
                    name: name.clone(),
                    value: value.clone(),
                    secret: true,
                    enabled: true,
                });
            }
        }
        self.sync_editor_variables(cx);
        self.status_left = format!(".env dimuat: {} variabel", vars.len()).into();
    }
    /// Poll watcher notify tiap detik: collection berubah di disk
    /// -> auto-refresh sidebar+runner; `.env` berubah -> muat ulang.
    /// Loop detik shell: watcher file, log mock, auto-save,
    /// hasil terminal, hasil cek pembaruan.
    pub(crate) fn start_watcher_loop(cx: &mut Context<Self>) {
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            entity.update(cx, |this, cx| {
                let mut changed = false;
                let event = this
                    .services
                    .watcher
                    .as_ref()
                    .map_or_default(nyawit_core::DataWatcher::poll);
                if event.collections_changed {
                    this.refresh_collections(cx);
                    this.status_left = "collection berubah di disk — dimuat ulang".into();
                    changed = true;
                }
                if event.dotenv_changed {
                    this.apply_dotenv(cx);
                    changed = true;
                }
                // Log mock server yang jalan -> dashboard.
                let logs: Vec<(String, Vec<domain::mock::MockLogEntry>)> = this
                    .services
                    .mock_servers
                    .iter()
                    .map(|(name, server)| (name.clone(), server.log()))
                    .collect();
                if !logs.is_empty() {
                    let view = this.panels.mock.clone();
                    view.update(cx, |view, cx| {
                        for (name, log) in logs {
                            view.set_log(name, log, cx);
                        }
                    });
                }
                // Auto-save tab kotor sesuai delay preferences.
                if this.settings.auto_save
                    && this.services.last_autosave.elapsed()
                        >= Duration::from_secs(this.settings.auto_save_delay_secs.max(5))
                {
                    this.services.last_autosave = std::time::Instant::now();
                    let dirty = this
                        .workbench
                        .tabs
                        .items
                        .iter()
                        .any(|tab| tab.editor.read(cx).is_dirty());
                    if dirty {
                        this.save_all_tabs(cx);
                        this.status_left = "auto-save: tab tersimpan".into();
                        changed = true;
                    }
                }
                if let Some(rx) = &this.overlays.terminal_rx {
                    if let Ok(result) = rx.try_recv() {
                        this.overlays
                            .terminal_output
                            .push(format!("$ {}", result.command));
                        if !result.output.trim().is_empty() {
                            this.overlays.terminal_output.push(result.output);
                        }
                        if let Some(code) = result.exit_code {
                            if code != 0 {
                                this.overlays.terminal_output.push(format!("[exit {code}]"));
                            }
                        }
                        this.overlays.terminal_rx = None;
                        changed = true;
                    }
                }
                if let Some(rx) = &this.devtools.update_rx {
                    if let Ok(result) = rx.try_recv() {
                        this.devtools.update_rx = None;
                        match result {
                            Ok(info) if info.newer => {
                                this.notify_user(&format!(
                                    "Pembaruan tersedia: {} ({}) — pasang manual dari {}",
                                    info.tag, info.name, info.url
                                ));
                                this.status_left =
                                    format!("pembaruan tersedia: {}", info.tag).into();
                            }
                            Ok(info) => {
                                this.status_left =
                                    format!("sudah versi terbaru ({})", info.tag).into();
                            }
                            Err(error) => {
                                this.status_left = error.into();
                            }
                        }
                        changed = true;
                    }
                }
                if changed || event.any() {
                    cx.notify();
                }
            });
        })
        .detach();
    }
    pub(crate) fn notify_user(&mut self, message: &str) {
        self.push_log(message);
        if self.settings.notifications_enabled {
            self.overlays.notifications.push(message.to_string());
            if self.overlays.notifications.len() > 50 {
                self.overlays
                    .notifications
                    .drain(..self.overlays.notifications.len() - 50);
            }
        }
    }
    /// Catat log aplikasi (devtools console); API key AI selalu
    /// diredaksi sebelum masuk.
    pub(crate) fn push_log(&mut self, message: &str) {
        let safe = domain::redact_secret(message, &self.settings.ai_api_key);
        self.devtools
            .app_logs
            .push(format!("{} {safe}", nyawit_core::now_timestamp()));
        if self.devtools.app_logs.len() > 200 {
            self.devtools
                .app_logs
                .drain(..self.devtools.app_logs.len() - 200);
        }
    }
    pub(crate) fn sync_workspace_texts(&mut self) {
        let workspace = self.workspace.registry.active_workspace().clone();
        self.workspace.docs_text.clone_from(&workspace.docs);
        self.workspace.vars_text = workspace
            .variables
            .iter()
            .map(|var| {
                format!(
                    "{}{}={}",
                    if var.secret { "!" } else { "" },
                    var.name,
                    var.value
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    pub(crate) fn workspace_variables(&self) -> Vec<Variable> {
        self.workspace.registry.active_workspace().variables.clone()
    }
    pub(crate) fn persist_registry(&mut self) {
        if let Some(storage) = &self.container.storage {
            if let Ok(registry) = storage.load_registry() {
                // Pertahankan docs/variabel yang sedang diedit.
                let mut merged = registry;
                for workspace in &mut merged.workspaces {
                    if let Some(local) = self.workspace.registry.get(&workspace.name) {
                        workspace.docs.clone_from(&local.docs);
                        workspace.variables.clone_from(&local.variables);
                    }
                }
                merged.active.clone_from(&self.workspace.registry.active);
                self.workspace.registry = merged;
            }
            Shell::report_save(
                &mut self.status_left,
                storage.save_registry(&self.workspace.registry),
                "simpan",
            );
        }
    }
}
