//! Modul: `transport` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn connect_websocket(
        &mut self,
        index: usize,
        config: WsConfig,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.workbench.tabs.items.get_mut(index) else {
            return;
        };
        if let Some(handle) = tab.ws_handle.take() {
            handle.close();
        }
        let websocket = tab.websocket.clone();
        websocket.update(cx, |view, cx| view.set_state(WsState::Connecting, cx));
        self.status_left = format!("menghubungkan WebSocket {}...", config.url).into();
        cx.notify();

        let (bridge_tx, bridge_rx) = std::sync::mpsc::channel::<WsBridge>();
        let websocket_transport = self.container.websocket_transport;
        let settings = self.effective_settings();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().expect("runtime tokio");
            runtime.block_on(async move {
                match websocket_transport.connect(&config, &settings).await {
                    Ok((handle, mut log_rx)) => {
                        if bridge_tx.send(WsBridge::Connected(handle)).is_err() {
                            return;
                        }
                        while let Some(entry) = log_rx.recv().await {
                            if bridge_tx.send(WsBridge::Log(entry)).is_err() {
                                return;
                            }
                        }
                        let _ = bridge_tx.send(WsBridge::Ended);
                    }
                    Err(error) => {
                        let _ = bridge_tx.send(WsBridge::Error(error.to_string()));
                    }
                }
            });
        });

        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| loop {
            let mut ended = false;
            loop {
                match bridge_rx.try_recv() {
                    Ok(WsBridge::Connected(handle)) => {
                        let websocket = websocket.clone();
                        entity.update(cx, |this, cx| {
                            if let Some(tab) = this
                                .workbench
                                .tabs
                                .items
                                .iter_mut()
                                .find(|tab| tab.websocket.entity_id() == websocket.entity_id())
                            {
                                tab.ws_handle = Some(handle);
                            }
                            websocket.update(cx, |view, cx| {
                                view.set_state(WsState::Connected, cx);
                            });
                            this.status_left = "WebSocket terhubung".into();
                            cx.notify();
                        });
                    }
                    Ok(WsBridge::Log(entry)) => {
                        let websocket = websocket.clone();
                        entity.update(cx, |_, cx| {
                            websocket.update(cx, |view, cx| view.push_log(entry, cx));
                        });
                    }
                    Ok(WsBridge::Error(error)) => {
                        let websocket = websocket.clone();
                        entity.update(cx, |this, cx| {
                            websocket.update(cx, |view, cx| {
                                view.push_log(WsLogEntry::system(error.clone()), cx);
                                view.set_state(
                                    WsState::Error {
                                        message: error.clone(),
                                    },
                                    cx,
                                );
                            });
                            this.status_left = format!("WebSocket gagal: {error}").into();
                            cx.notify();
                        });
                        ended = true;
                    }
                    Ok(WsBridge::Ended) => {
                        let websocket = websocket.clone();
                        entity.update(cx, |this, cx| {
                            if let Some(tab) = this
                                .workbench
                                .tabs
                                .items
                                .iter_mut()
                                .find(|tab| tab.websocket.entity_id() == websocket.entity_id())
                            {
                                tab.ws_handle = None;
                            }
                            websocket.update(cx, |view, cx| {
                                view.set_state(WsState::Closed, cx);
                            });
                            cx.notify();
                        });
                        ended = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        ended = true;
                        break;
                    }
                }
            }
            if ended {
                break;
            }
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
        })
        .detach();
    }
    /// Mulai stream SSE memakai request editor tab aktif.
    pub(crate) fn start_sse(&mut self, index: usize, cx: &mut Context<Self>) {
        let environment = self.active_environment();
        let collection_auth = self.workspace.collection_auth.clone();
        let Some(tab) = self.workbench.tabs.items.get_mut(index) else {
            return;
        };
        if tab.sse_stop.is_some() {
            return;
        }
        let request = tab.editor.read(cx).build_request();
        let prepared =
            usecases::prepare_collection_request(&request, &environment, Some(&collection_auth));
        let settings = self.settings.clone();
        let stop = Arc::new(AtomicBool::new(false));
        tab.sse_stop = Some(stop.clone());
        let response = tab.response.clone();
        response.update(cx, |view, cx| {
            view.clear_stream(cx);
            view.set_streaming(true, cx);
            view.append_stream_line(format!("stream SSE {}", prepared.url), cx);
        });
        self.status_left = "stream SSE berjalan".into();
        cx.notify();

        let (bridge_tx, bridge_rx) = std::sync::mpsc::channel::<SseBridge>();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().expect("runtime tokio");
            let result = runtime.block_on(nyawit_core::stream_sse_cancellable(
                &prepared,
                &settings,
                None,
                Some(stop),
                |event| {
                    let _ = bridge_tx.send(SseBridge::Line(event.render()));
                },
            ));
            let _ = bridge_tx.send(SseBridge::Done(result));
        });

        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| loop {
            let mut ended = false;
            loop {
                match bridge_rx.try_recv() {
                    Ok(SseBridge::Line(line)) => {
                        let response = response.clone();
                        entity.update(cx, |_, cx| {
                            response.update(cx, |view, cx| {
                                view.append_stream_line(line, cx);
                            });
                        });
                    }
                    Ok(SseBridge::Done(result)) => {
                        let response = response.clone();
                        entity.update(cx, |this, cx| {
                            if let Some(tab) = this
                                .workbench
                                .tabs
                                .items
                                .iter_mut()
                                .find(|tab| tab.response.entity_id() == response.entity_id())
                            {
                                tab.sse_stop = None;
                            }
                            response.update(cx, |view, cx| {
                                view.set_streaming(false, cx);
                                match &result {
                                    Ok(count) => view.append_stream_line(
                                        format!("stream selesai ({count} event)"),
                                        cx,
                                    ),
                                    Err(error) => {
                                        view.append_stream_line(format!("error: {error}"), cx);
                                    }
                                }
                            });
                            this.status_left = "stream SSE selesai".into();
                            cx.notify();
                        });
                        ended = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        ended = true;
                        break;
                    }
                }
            }
            if ended {
                break;
            }
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
        })
        .detach();
    }
    pub(crate) fn stop_sse(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(tab) = self.workbench.tabs.items.get_mut(index) {
            if let Some(stop) = tab.sse_stop.take() {
                stop.store(true, Ordering::Relaxed);
            }
            let response = tab.response.clone();
            response.update(cx, |view, cx| view.set_streaming(false, cx));
        }
        self.status_left = "stream SSE dihentikan".into();
        cx.notify();
    }
    /// Ambil introspection GraphQL untuk editor tab.
    pub(crate) fn graphql_introspect(
        &mut self,
        editor: Entity<EditorView>,
        request: &ApiRequest,
        cx: &mut Context<Self>,
    ) {
        let prepared = usecases::prepare_collection_request(
            request,
            &self.active_environment(),
            Some(&self.workspace.collection_auth),
        );
        let settings = self.settings.clone();
        self.status_left = "mengambil introspection GraphQL...".into();
        cx.notify();
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Runtime::new().expect("runtime tokio");
                    runtime.block_on(nyawit_core::graphql_introspect(&prepared, &settings))
                })
                .await;
            entity.update(cx, |this, cx| {
                match result {
                    Ok(schema) => {
                        this.status_left = "skema GraphQL dimuat".into();
                        editor.update(cx, |editor, cx| {
                            editor.set_graphql_schema(schema, cx);
                        });
                    }
                    Err(error) => {
                        this.status_left = format!("introspection gagal: {error}").into();
                        editor.update(cx, |editor, cx| {
                            editor.set_graphql_status(format!("gagal: {error}"), cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    /// Panggil gRPC atau daftar method dari panel tab.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn grpc_call(
        &mut self,
        index: usize,
        config: &GrpcCallConfig,
        list_only: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.workbench.tabs.items.get(index) else {
            return;
        };
        let grpc_view = tab.grpc.clone();
        let mut config = config.clone();
        // Environment + inherit auth untuk metadata/auth panel.
        let mut probe = ApiRequest::new("grpc", domain::models::Method::Post, config.url.clone());
        probe.headers.clone_from(&config.metadata);
        probe.auth = config.auth.clone();
        let prepared = usecases::prepare_collection_request(
            &probe,
            &self.active_environment(),
            Some(&self.workspace.collection_auth),
        );
        config.url = prepared.url;
        config.metadata = prepared.headers;
        config.auth = prepared.auth;
        grpc_view.update(cx, |view, cx| {
            view.set_status(
                if list_only {
                    "memuat skema gRPC...".to_string()
                } else {
                    "memanggil gRPC...".to_string()
                },
                cx,
            );
        });
        self.status_left = "gRPC berjalan...".into();
        cx.notify();
        let grpc_transport = self.container.grpc_transport;
        let settings = self.effective_settings();

        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Runtime::new().expect("runtime tokio");
                    runtime.block_on(async move {
                        let timeout = Duration::from_secs(30);
                        let schema = if config.use_reflection {
                            let symbol = if config.method.is_empty() {
                                None
                            } else {
                                config
                                    .method
                                    .rsplit_once('/')
                                    .map(|(service, _)| service.to_string())
                            };
                            nyawit_core::grpc::grpc_reflection_schema(
                                &config.url,
                                symbol.as_deref(),
                                &config.metadata,
                                &config.auth,
                                timeout,
                                &settings,
                            )
                            .await?
                        } else {
                            if config.proto_path.is_empty() {
                                return Err("isi file .proto atau aktifkan reflection".to_string());
                            }
                            nyawit_core::grpc::GrpcSchema::from_proto_file(std::path::Path::new(
                                &config.proto_path,
                            ))?
                        };
                        let methods = schema
                            .methods()
                            .iter()
                            .map(nyawit_core::grpc::GrpcMethodInfo::spec)
                            .collect::<Vec<_>>();
                        if list_only {
                            return Ok((methods, schema.summary_lines().join("\n")));
                        }
                        if config.method.is_empty() {
                            return Err(
                                "method kosong — tekan Daftar method lalu klik method".to_string()
                            );
                        }
                        let inputs: Vec<serde_json::Value> = if config.data_text.trim().is_empty() {
                            vec![serde_json::json!({})]
                        } else {
                            let parsed: serde_json::Value = serde_json::from_str(&config.data_text)
                                .map_err(|error| format!("data bukan JSON valid: {error}"))?;
                            match parsed {
                                serde_json::Value::Array(items) => items,
                                other => vec![other],
                            }
                        };
                        match grpc_transport
                            .call(
                                &config.url,
                                &schema,
                                &config.method,
                                &inputs,
                                &config.metadata,
                                &config.auth,
                                timeout,
                                &settings,
                            )
                            .await
                        {
                            Ok(result) => {
                                use std::fmt::Write as _;
                                let mut text = String::new();
                                for header in &result.metadata {
                                    let _ = writeln!(
                                        text,
                                        "metadata {}: {}",
                                        header.name, header.value
                                    );
                                }
                                for message in &result.messages {
                                    text.push_str(
                                        &serde_json::to_string_pretty(message)
                                            .unwrap_or_else(|_| message.to_string()),
                                    );
                                    text.push('\n');
                                }
                                for header in &result.trailers {
                                    let _ =
                                        writeln!(text, "trailer {}: {}", header.name, header.value);
                                }
                                Ok((methods, text))
                            }
                            Err(error) => Err(error.to_string()),
                        }
                    })
                })
                .await;
            entity.update(cx, |this, cx| {
                match result {
                    Ok((methods, text)) => {
                        this.status_left = "gRPC selesai".into();
                        grpc_view.update(cx, |view, cx| {
                            view.set_methods(methods, cx);
                            view.set_result(text, cx);
                            view.set_status("selesai".to_string(), cx);
                        });
                    }
                    Err(error) => {
                        this.status_left = format!("gRPC gagal: {error}").into();
                        grpc_view.update(cx, |view, cx| {
                            view.set_result(error.clone(), cx);
                            view.set_status("gagal".to_string(), cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
