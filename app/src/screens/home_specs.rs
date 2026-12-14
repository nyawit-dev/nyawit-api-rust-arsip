//! Modul: `screens` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;
use ::ui::Component as _;

impl Shell {
    /// Pindah mode rail lewat registry (satu pintu navigasi).
    pub(crate) fn navigate(&mut self, mode: SidebarSection, cx: &mut Context<Self>) {
        // Penyederhanaan ala Bruno (v1.3.0): halaman penuh
        // Home/Git/Specs/AI/Devtools/Mock dan panel Runner tidak
        // lagi ditampilkan; navigasi ke sana (shortcut lama,
        // palette, deep link) jatuh ke workbench Koleksi.
        let mode = match mode.surface() {
            Surface::Page(_) => SidebarSection::Collections,
            Surface::Workbench if mode == SidebarSection::Runner => SidebarSection::Collections,
            Surface::Workbench => mode,
        };
        // Lifecycle Screen ala Voyager: on_exit layar lama,
        // on_enter layar baru (bila keduanya halaman).
        if let Surface::Page(old) = self.nav.current().surface() {
            page_screen(old).on_exit(self, cx);
        }
        self.nav.go(mode);
        if let Surface::Page(new) = mode.surface() {
            page_screen(new).on_enter(self, cx);
        }
        self.status_left = match mode.surface() {
            Surface::Page(route) => {
                let identity = page_screen(route).identity();
                format!(
                    "{} ({}) · Ctrl+Shift+{} · gate {:?}",
                    identity.title,
                    identity.id,
                    identity.shortcut.unwrap_or('-'),
                    identity.gate.map_or("tidak ada", |_| "beta")
                )
                .into()
            }
            Surface::Workbench => {
                format!("{} · Ctrl+Shift+1..9 pindah halaman", mode.info().label).into()
            }
        };
        cx.notify();
    }
    /// Kembali ke layar sebelumnya (Navigator pop, Alt+Kiri).
    pub(crate) fn go_back(&mut self, cx: &mut Context<Self>) {
        if !self.nav.navigator.can_pop() {
            return;
        }
        if let Surface::Page(old) = self.nav.current().surface() {
            page_screen(old).on_exit(self, cx);
        }
        self.nav.navigator.pop();
        let mode = self.nav.current();
        if let Surface::Page(new) = mode.surface() {
            page_screen(new).on_enter(self, cx);
        }
        self.status_left = format!("{} · kembali", mode.info().label).into();
        self.persist_session(cx);
        cx.notify();
    }

    /// Terapkan deep link nyawit:// (arg CLI / palette).
    pub(crate) fn apply_deep_link(&mut self, link: domain::DeepLink, cx: &mut Context<Self>) {
        match link {
            domain::DeepLink::Settings { section } => {
                if let Some(section) = PrefSection::from_id(&section) {
                    self.settings_ui.go_section(section);
                }
                self.overlays.open(Overlay::Settings);
            }
            domain::DeepLink::Page { workspace, route } => {
                if workspace != self.workspace.registry.active
                    && self
                        .workspace
                        .registry
                        .workspaces
                        .iter()
                        .any(|candidate| candidate.name == workspace)
                {
                    self.switch_workspace(&workspace, cx);
                }
                if let Some(mode) = SidebarSection::from_id(&route) {
                    self.navigate(mode, cx);
                } else {
                    self.status_left = format!("deep link: route {route} tidak dikenal").into();
                }
            }
            domain::DeepLink::Request {
                workspace,
                collection,
                request,
            } => {
                if workspace != self.workspace.registry.active
                    && self
                        .workspace
                        .registry
                        .workspaces
                        .iter()
                        .any(|candidate| candidate.name == workspace)
                {
                    self.switch_workspace(&workspace, cx);
                }
                let collections = self
                    .container
                    .manage_collections
                    .as_ref()
                    .and_then(|uc| uc.execute_list().ok())
                    .unwrap_or_default();
                let found = collections
                    .iter()
                    .find(|candidate| candidate.name == collection)
                    .and_then(|candidate| {
                        candidate
                            .requests
                            .iter()
                            .find(|candidate| candidate.name == request)
                            .map(|found| (candidate.clone(), found.clone()))
                    });
                match found {
                    Some((found_collection, found_request)) => {
                        self.workspace.collection_auth = found_collection.auth.clone();
                        self.workspace.collection_context = Some(found_collection);
                        let origin = DocumentOrigin {
                            workspace: self.workspace.registry.active.clone(),
                            collection,
                            request: found_request.name.clone(),
                        };
                        self.open_request(&found_request, Some(origin), cx);
                    }
                    None => {
                        self.status_left =
                            format!("deep link: {collection}/{request} tidak ditemukan").into();
                    }
                }
            }
        }
        self.persist_session(cx);
        cx.notify();
    }

    pub(crate) fn gate_enabled(&self, gate: BetaGate) -> bool {
        match gate {
            BetaGate::AiAssistant => self.settings.beta_ai_assistant,
            BetaGate::MockServer => self.settings.beta_mock_server,
        }
    }
    /// Halaman eksplisit saat gate beta mati (D3): tidak lagi
    /// diam-diam jatuh ke editor.
    pub(crate) fn render_beta_disabled(&self, route: Route, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let gate = route.gate().expect("halaman beta punya gate");
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .p_6()
            .child(icon(Icon::Plug, icon_size::LARGE, theme.text_muted))
            .child(
                div()
                    .text_lg()
                    .text_color(theme.on_surface)
                    .child(format!("{} — fitur nonaktif", route.label())),
            )
            .child(div().text_sm().text_color(theme.text_muted).child(format!(
                "Fitur beta ini sedang dimatikan. Aktifkan di {}.",
                gate.setting_label()
            )))
            .child(
                ::ui::Button::new("beta-open-settings", "Buka Preferences > Beta")
                    .variant(ButtonVariant::Tonal)
                    .icon(Icon::Settings)
                    .render(&theme)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.settings_ui.go_section(PrefSection::Beta);
                            this.overlays.open(Overlay::Settings);
                            cx.notify();
                        }),
                    ),
            )
            .child(
                ::ui::Button::new("beta-back-workbench", "Kembali ke workbench")
                    .variant(ButtonVariant::Text)
                    .icon(Icon::Folder)
                    .render(&theme)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.navigate(SidebarSection::All, cx)),
                    ),
            )
    }
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_home(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let workspace = self.workspace.registry.active_workspace().clone();
        let collections = self
            .container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let envs = self
            .container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let mut panel = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key))
            .child(components::section_title(
                &theme,
                Icon::Layers,
                &format!("Workspace: {}", workspace.name),
            ))
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(SharedString::from(format!(
                        "{} collection · {} environment (workspace+global) · folder {}",
                        collections.len(),
                        envs.len(),
                        if workspace.dir.is_empty() {
                            "data akar".to_string()
                        } else {
                            workspace.dir.clone()
                        }
                    ))),
            );
        for block in domain::response_tools::markdown_blocks(&workspace.docs) {
            panel = panel.child(feature_collections::render_md_block(&theme, &block));
        }
        panel = panel
            .child(self.setting_field(
                cx,
                "workspace-docs",
                "Overview workspace (Markdown)",
                &self.workspace.docs_text.clone(),
                SettingField::WorkspaceDocs,
            ))
            .child(self.setting_field(
                cx,
                "workspace-vars",
                "Variabel workspace (kunci=nilai, !kunci = secret)",
                &self.workspace.vars_text.clone(),
                SettingField::WorkspaceVars,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        components::button(
                            &theme,
                            "workspace-save-overview",
                            ButtonVariant::Filled,
                            Some(Icon::Save),
                            "Simpan overview + variabel",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.save_workspace_overview(cx)),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "workspace-open-data",
                            ButtonVariant::Outlined,
                            Some(Icon::FolderOpen),
                            "Buka folder data",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.execute_action(AppAction::OpenDataFolder, window, cx);
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "workspace-open-exports",
                            ButtonVariant::Outlined,
                            Some(Icon::FolderOpen),
                            "Buka folder exports",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.execute_action(AppAction::OpenExportsFolder, window, cx);
                            }),
                        ),
                    ),
            )
            .child(components::section_title(
                &theme,
                Icon::Folder,
                "Collection di workspace ini (pindah ke workspace lain)",
            ));
        for (index, collection) in collections.iter().enumerate() {
            let mut row = div().flex().flex_wrap().items_center().gap_1().child(
                div()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(format!(
                        "{} ({} request)",
                        collection.name,
                        collection.requests.len()
                    ))),
            );
            for (target_index, target) in self.workspace.registry.workspaces.iter().enumerate() {
                if target.name == workspace.name {
                    continue;
                }
                let collection_name = collection.name.clone();
                let target_name = target.name.clone();
                row = row.child(
                    components::button(
                        &theme,
                        format!("move-{index}-{target_index}"),
                        ButtonVariant::Text,
                        Some(Icon::Export),
                        format!("→ {}", target.name),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.move_collection_workspace(&collection_name, &target_name, cx);
                        }),
                    ),
                );
            }
            panel = panel.child(row);
        }
        panel
    }
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_specs(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let collections = self
            .container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let mut panel = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key))
            .child(components::section_title(
                &theme,
                Icon::Globe,
                "API specs (OpenAPI)",
            ))
            .child(self.setting_field(
                cx,
                "spec-source",
                "Lihat spec dari file/URL (Enter)",
                &self.specs.source_text.clone(),
                SettingField::SpecSource,
            ))
            .child(
                components::button(
                    &theme,
                    "spec-view",
                    ButtonVariant::Outlined,
                    Some(Icon::Search),
                    "Lihat endpoint spec",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.view_spec_source(cx)),
                ),
            );
        for (index, collection) in collections.iter().enumerate() {
            let sync = collection.openapi.clone().unwrap_or_default();
            let name = collection.name.clone();
            let check_name = name.clone();
            let sync_name = name.clone();
            panel = panel.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.text)
                            .child(SharedString::from(format!(
                                "{} — sumber: {} · {} endpoint tersimpan{}",
                                collection.name,
                                if sync.source.is_empty() {
                                    "(belum ada; isi openapi= di settings Lanjutan)"
                                } else {
                                    &sync.source
                                },
                                sync.endpoints.len(),
                                if sync.last_synced.is_empty() {
                                    String::new()
                                } else {
                                    format!(" · sync {}", sync.last_synced)
                                }
                            ))),
                    )
                    .child(
                        components::button(
                            &theme,
                            format!("spec-check-{index}"),
                            ButtonVariant::Text,
                            Some(Icon::Search),
                            "Cek update",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.openapi_check(&check_name, false, cx);
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            format!("spec-sync-{index}"),
                            ButtonVariant::Text,
                            Some(Icon::Refresh),
                            "Sinkron",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.openapi_check(&sync_name, true, cx);
                            }),
                        ),
                    ),
            );
            for endpoint in sync.endpoints.iter().take(20) {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(theme.text_muted)
                        .child(SharedString::from(format!("  {}", endpoint.label()))),
                );
            }
        }
        if !self.specs.lines.is_empty() {
            panel = panel.child(components::section_title(
                &theme,
                Icon::Code,
                "Hasil cek / viewer spec",
            ));
            for line in self.specs.lines.iter().take(60) {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(theme.text)
                        .child(SharedString::from(line.clone())),
                );
            }
        }
        panel
    }
}
