//! Modul: `workbench` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn add_tab(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme;
        let editor = cx.new(|cx| EditorView::new(theme, cx));
        let response = cx.new(|cx| ResponseView::new(theme, cx));
        let websocket = cx.new(|cx| WebSocketView::new(theme, cx));
        let grpc = cx.new(|cx| GrpcView::new(theme, cx));
        let sub_editor = cx.subscribe(&editor, |this, editor, event, cx| match event {
            EditorEvent::Send(request) => this.send_request(request, cx),
            EditorEvent::Save(request) => this.save_request(request, cx),
            EditorEvent::NewTab => {
                this.add_tab(cx);
                this.workbench.tabs.active = this.workbench.tabs.items.len() - 1;
                this.persist_session(cx);
                cx.notify();
            }
            EditorEvent::CloseTab => this.close_tab(this.workbench.tabs.active, cx),
            EditorEvent::Changed => cx.notify(),
            EditorEvent::KindChanged(kind) => {
                if let Some(index) = this.tab_index_of_editor(&editor) {
                    this.set_tab_kind(index, *kind, cx);
                }
            }
            EditorEvent::Introspect(request) => {
                this.graphql_introspect(editor.clone(), request, cx);
            }
            EditorEvent::PickBodyFile => {
                if let Some(index) = this.tab_index_of_editor(&editor) {
                    Shell::pick_body_file(index, cx);
                }
            }
        });
        let sub_response = cx.subscribe(&response, |this, response, event, cx| match event {
            ResponseEvent::StartSse => {
                if let Some(index) = this
                    .workbench
                    .tabs
                    .items
                    .iter()
                    .position(|tab| tab.response.entity_id() == response.entity_id())
                {
                    this.start_sse(index, cx);
                }
            }
            ResponseEvent::StopSse => {
                if let Some(index) = this
                    .workbench
                    .tabs
                    .items
                    .iter()
                    .position(|tab| tab.response.entity_id() == response.entity_id())
                {
                    this.stop_sse(index, cx);
                }
            }
            ResponseEvent::SaveExample(name) => {
                if let Some(index) = this
                    .workbench
                    .tabs
                    .items
                    .iter()
                    .position(|tab| tab.response.entity_id() == response.entity_id())
                {
                    this.save_example(index, name.clone(), cx);
                }
            }
            ResponseEvent::Bookmark => {
                if let Some(index) = this
                    .workbench
                    .tabs
                    .items
                    .iter()
                    .position(|tab| tab.response.entity_id() == response.entity_id())
                {
                    this.save_example(index, "bookmark".to_string(), cx);
                }
            }
            ResponseEvent::Retry => {
                if let Some(index) = this
                    .workbench
                    .tabs
                    .items
                    .iter()
                    .position(|tab| tab.response.entity_id() == response.entity_id())
                {
                    this.workbench.tabs.active = index;
                    let request = this.workbench.tabs.items[index]
                        .editor
                        .read(cx)
                        .build_request();
                    this.send_request(&request, cx);
                }
            }
            ResponseEvent::Download => {
                if let Some(index) = this
                    .workbench
                    .tabs
                    .items
                    .iter()
                    .position(|tab| tab.response.entity_id() == response.entity_id())
                {
                    this.download_response(index, cx);
                }
            }
        });
        let sub_websocket = cx.subscribe(&websocket, |this, websocket, event, cx| match event {
            WebSocketEvent::Connect(config) => {
                if let Some(index) = this
                    .workbench
                    .tabs
                    .items
                    .iter()
                    .position(|tab| tab.websocket.entity_id() == websocket.entity_id())
                {
                    let prepared = this.prepare_ws_config(config);
                    this.connect_websocket(index, prepared, cx);
                }
            }
            WebSocketEvent::Send(message) => {
                if let Some(tab) = this
                    .workbench
                    .tabs
                    .items
                    .iter()
                    .find(|tab| tab.websocket.entity_id() == websocket.entity_id())
                {
                    if let Some(handle) = &tab.ws_handle {
                        if let Err(error) = handle.send_text(message.clone()) {
                            this.status_left = error.into();
                        }
                    } else {
                        this.status_left = "WebSocket belum terhubung".into();
                    }
                }
                cx.notify();
            }
            WebSocketEvent::Ping => {
                if let Some(tab) = this
                    .workbench
                    .tabs
                    .items
                    .iter()
                    .find(|tab| tab.websocket.entity_id() == websocket.entity_id())
                {
                    if let Some(handle) = &tab.ws_handle {
                        let _ = handle.ping();
                    }
                }
            }
            WebSocketEvent::Close => {
                if let Some(tab) = this
                    .workbench
                    .tabs
                    .items
                    .iter_mut()
                    .find(|tab| tab.websocket.entity_id() == websocket.entity_id())
                {
                    if let Some(handle) = tab.ws_handle.take() {
                        handle.close();
                    }
                }
                cx.notify();
            }
        });
        let sub_grpc = cx.subscribe(&grpc, |this, grpc, event, cx| match event {
            GrpcEvent::Call(config) => {
                if let Some(index) = this
                    .workbench
                    .tabs
                    .items
                    .iter()
                    .position(|tab| tab.grpc.entity_id() == grpc.entity_id())
                {
                    this.grpc_call(index, config, false, cx);
                }
            }
            GrpcEvent::ListMethods(config) => {
                if let Some(index) = this
                    .workbench
                    .tabs
                    .items
                    .iter()
                    .position(|tab| tab.grpc.entity_id() == grpc.entity_id())
                {
                    this.grpc_call(index, config, true, cx);
                }
            }
            GrpcEvent::PickProtoFile => {
                if let Some(index) = this
                    .workbench
                    .tabs
                    .items
                    .iter()
                    .position(|tab| tab.grpc.entity_id() == grpc.entity_id())
                {
                    Shell::pick_proto_file(index, cx);
                }
            }
        });
        let id = self.workbench.fresh_id();
        let vars = self.collect_editor_variables();
        editor.update(cx, |view, cx| view.set_available_vars(vars, cx));
        self.workbench.tabs.items.push(Tab {
            id,
            origin: None,
            editor,
            response,
            websocket,
            grpc,
            kind: RequestKind::Http,
            last_response: None,
            ws_handle: None,
            sse_stop: None,
            _subscriptions: vec![sub_editor, sub_response, sub_websocket, sub_grpc],
        });
    }
    pub(crate) fn tab_index_of_editor(&self, editor: &Entity<EditorView>) -> Option<usize> {
        self.workbench
            .tabs
            .items
            .iter()
            .position(|tab| tab.editor.entity_id() == editor.entity_id())
    }
    /// Ganti jenis request tab: panel bawah mengikuti, panel
    /// WebSocket/gRPC dimuat dari request editor.
    pub(crate) fn set_tab_kind(&mut self, index: usize, kind: RequestKind, cx: &mut Context<Self>) {
        let Some(tab) = self.workbench.tabs.items.get_mut(index) else {
            return;
        };
        tab.kind = kind;
        let request = tab.editor.read(cx).build_request();
        let websocket = tab.websocket.clone();
        let grpc = tab.grpc.clone();
        websocket.update(cx, |view, cx| view.load_request(&request, cx));
        grpc.update(cx, |view, cx| view.load_request(&request, cx));
        self.status_left = format!("jenis request: {}", kind.label()).into();
        cx.notify();
    }
    /// Substitusi environment + auth inherit untuk konfigurasi WS.
    pub(crate) fn prepare_ws_config(&self, config: &WsConfig) -> WsConfig {
        let mut probe = ApiRequest::new("ws", domain::models::Method::Get, config.url.clone());
        probe.headers.clone_from(&config.headers);
        probe.auth = config.auth.clone();
        let prepared = usecases::prepare_collection_request(
            &probe,
            &self.active_environment(),
            Some(&self.workspace.collection_auth),
        );
        WsConfig {
            url: prepared.url,
            headers: prepared.headers,
            auth: prepared.auth,
        }
    }
    pub(crate) fn close_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.workbench.tabs.items.len() <= 1 || index >= self.workbench.tabs.items.len() {
            return;
        }
        let closed_request = self.workbench.tabs.items[index]
            .editor
            .read(cx)
            .build_request();
        self.session.record_closed(closed_request);
        let tab = self.workbench.tabs.items.remove(index);
        if let Some(handle) = &tab.ws_handle {
            handle.close();
        }
        if let Some(stop) = &tab.sse_stop {
            stop.store(true, Ordering::Relaxed);
        }
        if self.workbench.tabs.active >= self.workbench.tabs.items.len() {
            self.workbench.tabs.active = self.workbench.tabs.items.len() - 1;
        }
        self.persist_session(cx);
        cx.notify();
    }
    /// Buka request: tab baru + fokus, idempoten per asal
    /// (sudah terbuka -> fokus tab itu, D5). Tab tunggal yang
    /// masih kosong/default dipakai ulang agar tidak menumpuk.
    pub(crate) fn open_request(
        &mut self,
        request: &ApiRequest,
        origin: Option<DocumentOrigin>,
        cx: &mut Context<Self>,
    ) {
        if let Some(origin) = &origin {
            if let Some(index) = self.workbench.find_origin(origin) {
                self.workbench.tabs.select(index);
                self.navigate(SidebarSection::Collections, cx);
                self.status_left = format!("{} sudah terbuka", request.name).into();
                cx.notify();
                return;
            }
        }
        let reuse_single = self.workbench.tabs.items.len() == 1
            && self.workbench.tabs.items[0].origin.is_none()
            && !self.workbench.tabs.items[0].editor.read(cx).is_dirty();
        if !reuse_single {
            self.add_tab(cx);
            self.workbench.tabs.active = self.workbench.tabs.items.len() - 1;
        }
        self.load_into_active_tab(request, cx);
        let active = self.workbench.tabs.active;
        self.workbench.tabs.items[active].origin = origin;
        self.sync_editor_variables(cx);
        self.navigate(SidebarSection::Collections, cx);
        self.persist_session(cx);
    }

    pub(crate) fn collect_editor_variables(&self) -> Vec<(String, String)> {
        let mut map = BTreeMap::new();
        for var in self
            .settings
            .global_variables
            .iter()
            .chain(self.settings.prompt_variables.iter())
        {
            if var.enabled {
                map.insert(
                    var.name.clone(),
                    if var.secret {
                        "••••".to_string()
                    } else {
                        var.value.clone()
                    },
                );
            }
        }
        for var in self.workspace_variables() {
            if var.enabled {
                map.insert(
                    var.name,
                    if var.secret {
                        "••••".to_string()
                    } else {
                        var.value
                    },
                );
            }
        }
        if let Some(collection) = &self.workspace.collection_context {
            for var in &collection.variables {
                if var.enabled {
                    map.insert(
                        var.name.clone(),
                        if var.secret {
                            "••••".to_string()
                        } else {
                            var.value.clone()
                        },
                    );
                }
            }
        }
        let env = self.active_environment();
        for (name, value) in &env.variables {
            let is_secret = env.secrets.iter().any(|s| s == name);
            map.insert(
                name.clone(),
                if is_secret {
                    "••••".to_string()
                } else {
                    value.clone()
                },
            );
        }
        map.into_iter().collect()
    }

    pub(crate) fn sync_editor_variables(&self, cx: &mut Context<Self>) {
        let vars = self.collect_editor_variables();
        for tab in &self.workbench.tabs.items {
            let vars = vars.clone();
            tab.editor
                .update(cx, |view, cx| view.set_available_vars(vars, cx));
        }
    }

    pub(crate) fn load_into_active_tab(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        if let Some(tab) = self
            .workbench
            .tabs
            .items
            .get_mut(self.workbench.tabs.active)
        {
            tab.kind = request.kind;
            let editor = tab.editor.clone();
            let websocket = tab.websocket.clone();
            let grpc = tab.grpc.clone();
            let response = tab.response.clone();
            editor.update(cx, |editor, cx| editor.load_request(request, cx));
            websocket.update(cx, |view, cx| view.load_request(request, cx));
            grpc.update(cx, |view, cx| view.load_request(request, cx));
            let examples = request.examples.clone();
            response.update(cx, |view, cx| view.set_examples(examples, cx));
        }
        cx.notify();
    }
    pub(crate) fn active_environment(&self) -> Environment {
        let Some(name) = &self.settings.active_environment else {
            return Environment::new("default");
        };
        self.container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default()
            .into_iter()
            .find(|env| &env.name == name)
            .unwrap_or_else(|| Environment::new("default"))
    }
    pub(crate) fn save_example(&mut self, index: usize, name: String, cx: &mut Context<Self>) {
        let Some(tab) = self.workbench.tabs.items.get(index) else {
            return;
        };
        let Some(response) = tab.last_response.clone() else {
            self.status_left = "belum ada response untuk disimpan".into();
            cx.notify();
            return;
        };
        let example = ResponseExample::from_response(name, &response, nyawit_core::now_timestamp());
        let editor = tab.editor.clone();
        editor.update(cx, |editor, cx| editor.add_example(example, cx));
        let request = editor.read(cx).build_request();
        let examples = request.examples.clone();
        let view = tab.response.clone();
        view.update(cx, |view, cx| view.set_examples(examples, cx));
        // Persist ke collection konteks bila request ada di sana,
        // selain itu ke collection Tersimpan (jalur save biasa).
        let persisted = self.persist_request_examples(&request);
        self.status_left = if persisted {
            "example tersimpan ke collection".into()
        } else {
            "example tersimpan di tab (Ctrl+S untuk persist)".into()
        };
        self.persist_session(cx);
        cx.notify();
    }
    pub(crate) fn persist_request_examples(&mut self, request: &ApiRequest) -> bool {
        let Some(storage) = &self.container.storage else {
            return false;
        };
        let Ok(mut collections) = storage.load_collections() else {
            return false;
        };
        for collection in &mut collections {
            if let Some(existing) = collection
                .requests
                .iter_mut()
                .find(|candidate| candidate.name == request.name)
            {
                existing.examples.clone_from(&request.examples);
                Shell::report_save(
                    &mut self.status_left,
                    storage.save_collection(collection),
                    "simpan",
                );
                self.workspace.collection_context = Some(collection.clone());
                return true;
            }
        }
        false
    }
    pub(crate) fn download_response(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.workbench.tabs.items.get(index) else {
            return;
        };
        let Some(response) = tab.last_response.clone() else {
            self.status_left = "belum ada response untuk didownload".into();
            cx.notify();
            return;
        };
        let result = (|| -> Result<String, String> {
            let storage = self
                .container
                .storage
                .as_ref()
                .ok_or("storage tidak tersedia")?;
            let dir = storage.root().join("exports");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let extension = if response.is_json() { "json" } else { "txt" };
            let path = dir.join(format!("response-{}.{extension}", response.status));
            std::fs::write(&path, &response.body).map_err(|e| e.to_string())?;
            Ok(path.display().to_string())
        })();
        self.status_left = match result {
            Ok(path) => format!("response ditulis ke {path}").into(),
            Err(error) => format!("download gagal: {error}").into(),
        };
        cx.notify();
    }
    /// Simpan semua tab ke collection asal masing-masing (atau Tersimpan) + sesi.
    pub(crate) fn save_all_tabs(&mut self, cx: &mut Context<Self>) {
        let requests: Vec<ApiRequest> = self
            .workbench
            .tabs
            .items
            .iter()
            .map(|tab| tab.editor.read(cx).build_request())
            .collect();
        let count = requests.len();
        for (index, request) in requests.iter().enumerate() {
            self.save_tab_request(index, request, cx);
        }
        self.persist_session(cx);
        self.status_left = format!("{count} tab tersimpan (save all)").into();
        cx.notify();
    }
    pub(crate) fn reopen_closed_tab(&mut self, cx: &mut Context<Self>) {
        match self.session.reopen_closed() {
            Some(request) => {
                self.add_tab(cx);
                self.workbench.tabs.active = self.workbench.tabs.items.len() - 1;
                self.load_into_active_tab(&request, cx);
                self.persist_session(cx);
                self.status_left = format!("tab {} dibuka lagi", request.name).into();
            }
            None => {
                self.status_left = "tidak ada tab tertutup".into();
            }
        }
        cx.notify();
    }
}
