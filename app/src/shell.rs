//! Modul: `shell` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        // Composition root: satu AppContainer me-wiring semua
        // contract -> implementasi -> use case (lihat di.rs).
        let container = AppContainer::new();
        let stored_collections = container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let stored_envs = container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let stored_history = container
            .manage_history
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let settings = container
            .manage_settings
            .as_ref()
            .and_then(|uc| uc.execute_load().ok())
            .unwrap_or_default();
        // Style tema dari settings.yaml (default Material 3);
        // tema ini disalurkan ke semua fitur sebagai state shell.
        let theme = Theme::for_style(style_id_of(settings.theme_style))
            .with_accent(settings.accent_palette.as_deref())
            .with_scale(settings.font_size, settings.zoom_percent);

        let session = container
            .storage
            .as_ref()
            .and_then(|storage| storage.load_session().ok())
            .unwrap_or_default();
        let watcher = container.storage.as_ref().and_then(|storage| {
            nyawit_core::DataWatcher::new(&storage.collections_dir(), &storage.dotenv_path()).ok()
        });
        let collections = cx.new(|cx| CollectionsView::new(theme, stored_collections.clone(), cx));
        let runner = cx.new(|cx| {
            RunnerView::new(
                theme,
                stored_collections.clone(),
                session.runner_configs.clone(),
                cx,
            )
        });
        let stored_mocks = container
            .storage
            .as_ref()
            .and_then(|storage| storage.load_mocks().ok())
            .unwrap_or_default();
        let mock = cx.new(|cx| MockView::new(theme, stored_mocks, stored_collections.clone(), cx));
        let registry = container
            .storage
            .as_ref()
            .and_then(|storage| storage.load_registry().ok())
            .unwrap_or_default();
        let git_dir = container.storage.as_ref().map_or_else(
            || ".".to_string(),
            |storage| storage.root().display().to_string(),
        );
        let git = cx.new(|cx| GitView::new(theme, git_dir, cx));
        let environments = cx.new(|cx| {
            EnvironmentsView::new(theme, stored_envs, settings.active_environment.clone(), cx)
        });
        let history = cx.new(|cx| HistoryView::new(theme, stored_history, cx));
        let stored_cookies = container
            .manage_cookies
            .as_ref()
            .and_then(|uc| uc.load().ok())
            .unwrap_or_default();
        let cookies = cx.new(|cx| CookiesView::new(theme, stored_cookies, cx));

        let sub_collections = cx.subscribe(&collections, |this, _, event, cx| match event {
            CollectionsEvent::Selected(request, collection) => {
                this.workspace.collection_auth = collection.auth.clone();
                this.session.push_recent(&collection.name);
                this.workspace.collection_context = Some((**collection).clone());
                let origin = DocumentOrigin {
                    workspace: this.workspace.registry.active.clone(),
                    collection: collection.name.clone(),
                    request: request.name.clone(),
                };
                this.open_request(request, Some(origin), cx);
                this.persist_session(cx);
            }
            CollectionsEvent::ImportCollection(path) => this.import_collection(path, cx),
            CollectionsEvent::PickImportFile => Shell::pick_import_file(cx),
            CollectionsEvent::PickImportFolder => Shell::pick_import_folder(cx),
            CollectionsEvent::ExportCollection(name) => this.export_collection(name, cx),
            CollectionsEvent::Changed {
                collection,
                previous_name,
            } => {
                if let Some(storage) = &this.container.storage {
                    if let Some(previous) = previous_name {
                        if previous != &collection.name {
                            Shell::report_save(
                                &mut this.status_left,
                                storage.delete_collection(previous),
                                "simpan",
                            );
                        }
                    }
                    Shell::report_save(
                        &mut this.status_left,
                        storage.save_collection(collection),
                        "simpan",
                    );
                }
                this.workspace.collection_auth = collection.auth.clone();
                this.workspace.collection_context = Some((**collection).clone());
                this.session.push_recent(&collection.name);
                this.refresh_collections(cx);
                this.persist_session(cx);
                this.status_left = format!("collection {} tersimpan", collection.name).into();
                cx.notify();
            }
            CollectionsEvent::DeletedCollection(name) => {
                if let Some(storage) = &this.container.storage {
                    Shell::report_save(
                        &mut this.status_left,
                        storage.delete_collection(name),
                        "simpan",
                    );
                }
                this.refresh_collections(cx);
                this.status_left = format!("collection {name} dihapus").into();
                cx.notify();
            }
            CollectionsEvent::OpenCollectionApp(title, html) => {
                this.open_collection_app(title, html, cx);
            }
            CollectionsEvent::OpenApiCheck(name) => this.openapi_check(name, false, cx),
            CollectionsEvent::OpenApiSync(name) => this.openapi_check(name, true, cx),
        });
        let sub_git = cx.subscribe(&git, |this, _, event, cx| match event {
            GitEvent::Run { dir, command } => this.run_git(dir, command.clone(), cx),
            GitEvent::PickDir => Shell::pick_git_dir(cx),
            GitEvent::OpenDir(dir) => {
                let target = if dir.trim().is_empty() {
                    this.container
                        .storage
                        .as_ref()
                        .map_or_else(|| std::path::PathBuf::from("."), |s| s.root().to_path_buf())
                } else {
                    std::path::PathBuf::from(dir.trim())
                };
                match nyawit_core::open_folder_in_explorer(&target) {
                    Ok(()) => {
                        this.status_left = format!("folder dibuka: {}", target.display()).into();
                    }
                    Err(error) => this.status_left = error.into(),
                }
                cx.notify();
            }
        });
        let sub_runner = cx.subscribe(&runner, |this, _, event, cx| match event {
            RunnerEvent::Start(config) => this.start_runner(config, cx),
            RunnerEvent::Stop => {
                this.services.runner_stop.store(true, Ordering::Relaxed);
                this.status_left = "runner dihentikan".into();
                cx.notify();
            }
            RunnerEvent::SaveConfig(config) => {
                this.session.upsert_runner_config((**config).clone());
                let configs = this.session.runner_configs.clone();
                let view = this.panels.runner.clone();
                view.update(cx, |view, cx| view.set_saved_configs(configs, cx));
                this.persist_session(cx);
                this.status_left = format!("konfigurasi runner {} tersimpan", config.name).into();
                cx.notify();
            }
        });
        let sub_mock = cx.subscribe(&mock, |this, _, event, cx| match event {
            MockEvent::Changed(mocks) => {
                if let Some(storage) = &this.container.storage {
                    Shell::report_save(&mut this.status_left, storage.save_mocks(mocks), "simpan");
                }
            }
            MockEvent::Start(config) => this.start_mock(config, cx),
            MockEvent::Stop(name) => this.stop_mock(name, cx),
            MockEvent::CreateFromCollection(name) => {
                this.create_mock_from_collection(name, cx);
            }
            MockEvent::CreateFromOpenApi(path) => this.create_mock_from_openapi(path, cx),
        });
        let sub_cookies = cx.subscribe(&cookies, |this, _, event, cx| match event {
            CookiesEvent::Changed(jar) => {
                if let Some(uc) = &this.container.manage_cookies {
                    Shell::report_save(&mut this.status_left, uc.save(jar), "simpan");
                }
                this.status_left = format!("{} cookie tersimpan", jar.cookies.len()).into();
                cx.notify();
            }
        });
        let sub_envs = cx.subscribe(&environments, |this, _, event, cx| match event {
            EnvironmentsEvent::Activate(name) => {
                this.settings.active_environment.clone_from(name);
                this.persist_settings();
                this.status_left = match name {
                    Some(name) => format!("environment aktif: {name}").into(),
                    None => "tanpa environment".into(),
                };
                cx.notify();
            }
            EnvironmentsEvent::Save(env) => {
                if let Some(uc) = &this.container.manage_environments {
                    Shell::report_save(&mut this.status_left, uc.execute_save(env), "simpan");
                }
                this.refresh_environments(cx);
                this.status_left = format!("environment {} tersimpan", env.name).into();
                cx.notify();
            }
            EnvironmentsEvent::Delete(name) => {
                if let Some(uc) = &this.container.manage_environments {
                    Shell::report_save(&mut this.status_left, uc.execute_delete(name), "simpan");
                }
                if this.settings.active_environment.as_deref() == Some(name.as_str()) {
                    this.settings.active_environment = None;
                    this.persist_settings();
                }
                this.refresh_environments(cx);
                cx.notify();
            }
        });
        let sub_history = cx.subscribe(&history, |this, _, event, cx| match event {
            HistoryEvent::Selected(request) => {
                let origin = DocumentOrigin {
                    workspace: this.workspace.registry.active.clone(),
                    collection: "(riwayat)".to_string(),
                    request: format!("{} {}", request.name, request.url),
                };
                this.open_request(request, Some(origin), cx);
            }
            HistoryEvent::Clear => {
                if let Some(uc) = &this.container.manage_history {
                    Shell::report_save(&mut this.status_left, uc.execute_clear(), "simpan");
                }
                this.refresh_history(cx);
                this.status_left = "riwayat dibersihkan".into();
                cx.notify();
            }
        });

        let client_certs_text = settings
            .client_certs
            .iter()
            .map(|entry| {
                if entry.passphrase.is_empty() {
                    format!("{}={}", entry.host, entry.cert_path)
                } else {
                    format!("{}={}|{}", entry.host, entry.cert_path, entry.passphrase)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let variables_to_text = |vars: &[Variable]| {
            vars.iter()
                .map(|var| {
                    format!(
                        "{}{}={}",
                        if var.secret { "!" } else { "" },
                        var.name,
                        var.value
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let dotenv_text = container
            .storage
            .as_ref()
            .and_then(|storage| std::fs::read_to_string(storage.dotenv_path()).ok())
            .unwrap_or_default();
        let global_vars_text = variables_to_text(&settings.global_variables);
        let prompt_vars_text = variables_to_text(&settings.prompt_variables);
        let mut shell = Self {
            theme,
            container,
            nav: NavState {
                navigator: Navigator::new(SidebarSection::All),
                sidebar_pref: None,
                viewport: (1280., 820.),
                focus_cycle: 0,
                split_drag: None,
                all_tab: PanelRoute::Collections,
            },
            workbench: WorkbenchState {
                tabs: TabNavigator::new(),
                next_id: 0,
            },
            panels: PanelViews {
                collections,
                runner,
                mock,
                git,
                environments,
                history,
                cookies,
            },
            ai: AiState {
                api_key_text: settings.ai_api_key.clone(),
                chat: Vec::new(),
                input: String::new(),
                status: String::new(),
                endpoint_text: settings.ai_endpoint.clone(),
                model_text: settings.ai_model.clone(),
            },
            specs: SpecState {
                source_text: String::new(),
                lines: Vec::new(),
            },
            workspace: WorkspaceState {
                registry,
                name_text: String::new(),
                docs_text: String::new(),
                vars_text: String::new(),
                collection_auth: Auth::None,
                collection_context: None,
            },
            settings_ui: SettingsUiState {
                navigator: Navigator::new(PrefSection::General),
                keybindings_text: keybindings_to_text(&effective_keybindings(
                    &settings.keybindings,
                )),
                global_vars_text,
                prompt_vars_text,
                proxy_url_text: settings.proxy_url.clone(),
                proxy_bypass_text: settings.proxy_bypass.clone(),
                proxy_pac_text: settings.proxy_pac_url.clone(),
                dotenv_text,
                custom_ca_text: settings.custom_ca_path.clone(),
                client_certs_text,
                active_setting: None,
                setting_cursor: ::ui::TextCursor::default(),
            },
            overlays: OverlayUiState {
                host: OverlayHost::new(),
                palette_query: String::new(),
                palette_selected: 0,
                notifications: Vec::new(),
                terminal_input: String::new(),
                terminal_output: Vec::new(),
                terminal_rx: None,
            },
            devtools: DevtoolsState {
                app_logs: vec![format!(
                    "{} aplikasi dibuka (workspace {})",
                    nyawit_core::now_timestamp(),
                    "aktif"
                )],
                send_timings: Vec::new(),
                frame_ms: Vec::new(),
                last_frame: std::time::Instant::now(),
                monitor_text: String::new(),
                last_cpu: (0.0, std::time::Instant::now()),
                started_at: std::time::Instant::now(),
                update_rx: None,
            },
            services: ServiceState {
                mock_servers: BTreeMap::new(),
                runner_stop: Arc::new(AtomicBool::new(false)),
                runner_running: false,
                watcher,
                last_autosave: std::time::Instant::now(),
                import_loading: false,
                import_error: None,
                last_import_path: String::new(),
            },
            session,
            settings,
            focus: cx.focus_handle(),
            status_left: "siap".into(),
            status_right: "local-first".into(),
            _subscriptions: vec![
                sub_collections,
                sub_git,
                sub_runner,
                sub_mock,
                sub_envs,
                sub_history,
                sub_cookies,
            ],
        };
        // Session restore: tab dari sesi sebelumnya, atau satu tab
        // baru bila belum ada.
        let restored = shell.session.tabs.clone();
        let restored_ids = shell.session.tab_ids.clone();
        let restored_origins = shell.session.tab_origins.clone();
        let restored_active = shell.session.active_tab;
        if restored.is_empty() {
            shell.add_tab(cx);
        } else {
            for (position, request) in restored.iter().enumerate() {
                shell.add_tab(cx);
                let index = shell.workbench.tabs.items.len() - 1;
                shell.workbench.tabs.active = index;
                if let Some(id) = restored_ids.get(position).filter(|id| !id.is_empty()) {
                    if let Some(number) =
                        id.strip_prefix("doc-").and_then(|n| n.parse::<u64>().ok())
                    {
                        shell.workbench.next_id = shell.workbench.next_id.max(number);
                    }
                    shell.workbench.tabs.items[index].id.clone_from(id);
                }
                shell.workbench.tabs.items[index].origin = restored_origins
                    .get(position)
                    .and_then(|text| DocumentOrigin::decode(text));
                shell.load_into_active_tab(request, cx);
            }
            shell.workbench.tabs.active = restored_active.min(shell.workbench.tabs.items.len() - 1);
        }
        // Restore surface/panel/seksi settings terakhir.
        if let Some(mode) = SidebarSection::from_id(&shell.session.surface_mode.clone()) {
            shell.nav.go(mode);
        }
        if let Some(panel) = PanelRoute::from_id(&shell.session.panel_all_tab.clone()) {
            if panel != PanelRoute::All && panel != PanelRoute::Context {
                shell.nav.all_tab = panel;
            }
        }
        if let Some(section) = PrefSection::from_id(&shell.session.settings_section.clone()) {
            shell.settings_ui.navigator.replace(section);
        }
        shell.sync_workspace_texts();
        shell.apply_dotenv(cx);
        shell.sync_editor_variables(cx);
        Shell::start_watcher_loop(cx);
        if !shell.settings.onboarding_done {
            shell.notify_user("Selamat datang di Nyawit API — Ctrl+K untuk command palette");
        }
        if shell.settings.check_updates_on_start {
            shell.check_updates(cx);
        }
        shell.refresh_monitor();
        if let Some(link) = crate::take_deep_link_arg() {
            shell.apply_deep_link(link, cx);
        }
        shell
    }
}
