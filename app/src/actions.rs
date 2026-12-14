//! Modul: `actions` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    pub(crate) fn palette_items(&self, cx: &Context<Self>) -> Vec<PaletteItem> {
        let bindings = effective_keybindings(&self.settings.keybindings);
        let chord_of = |action: AppAction| {
            bindings
                .iter()
                .find(|binding| binding.action == action)
                .map_or_default(|binding| binding.chord.clone())
        };
        let mut items: Vec<PaletteItem> = AppAction::all()
            .into_iter()
            .filter(|action| !matches!(action, AppAction::GoToTab(_)))
            .map(|action| {
                PaletteItem::new(
                    action.label(),
                    chord_of(action),
                    "Aksi",
                    PaletteAction::App(action),
                )
            })
            .collect();
        for section in PrefSection::all() {
            items.push(PaletteItem::new(
                format!("Preferences: {}", section.label()),
                "settings",
                "Settings",
                PaletteAction::OpenSettingsSection(section.label().to_string()),
            ));
        }
        let collections = self
            .container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        for collection in &collections {
            items.push(PaletteItem::new(
                collection.name.clone(),
                format!("{} request", collection.requests.len()),
                "Collection",
                PaletteAction::OpenCollection(collection.name.clone()),
            ));
            for request in &collection.requests {
                items.push(PaletteItem::new(
                    request.name.clone(),
                    format!("{} {}", request.method, request.url),
                    collection.name.clone(),
                    PaletteAction::OpenRequest {
                        collection: collection.name.clone(),
                        request: request.name.clone(),
                    },
                ));
            }
        }
        let envs = self
            .container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        for env in envs {
            items.push(PaletteItem::new(
                format!("Environment: {}", env.name),
                format!("{} variabel", env.variables.len()),
                "Environment",
                PaletteAction::ActivateEnvironment(env.name),
            ));
        }
        let _ = cx;
        items
    }
    pub(crate) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.overlays.palette_open = true;
        self.overlays.palette_query.clear();
        self.overlays.palette_selected = 0;
        window.focus(&self.focus, cx);
        cx.notify();
    }
    pub(crate) fn execute_palette_item(
        &mut self,
        item: PaletteItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.overlays.palette_open = false;
        match item.action {
            PaletteAction::App(action) => self.execute_action(action, window, cx),
            PaletteAction::OpenSettingsSection(label) => {
                self.settings_ui.pref_section = PrefSection::from_label(&label);
                self.overlays.settings_open = true;
                cx.notify();
            }
            PaletteAction::OpenCollection(name) => {
                self.nav.section = SidebarSection::Collections;
                self.session.push_recent(&name);
                self.status_left = format!("collection {name}").into();
                cx.notify();
            }
            PaletteAction::OpenRequest {
                collection,
                request,
            } => {
                let collections = self
                    .container
                    .manage_collections
                    .as_ref()
                    .and_then(|uc| uc.execute_list().ok())
                    .unwrap_or_default();
                if let Some(found) = collections.iter().find(|c| c.name == collection) {
                    if let Some(found_request) = found.requests.iter().find(|r| r.name == request) {
                        self.workspace.collection_auth = found.auth.clone();
                        self.workspace.collection_context = Some(found.clone());
                        let request = found_request.clone();
                        self.load_into_active_tab(&request, cx);
                        self.status_left = format!("membuka {}", request.name).into();
                    }
                }
                cx.notify();
            }
            PaletteAction::ActivateEnvironment(name) => {
                self.settings.active_environment = Some(name.clone());
                self.persist_settings();
                self.refresh_environments(cx);
                self.status_left = format!("environment aktif: {name}").into();
                cx.notify();
            }
        }
    }
    pub(crate) fn cycle_environment(&mut self, cx: &mut Context<Self>) {
        let envs = self
            .container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        if envs.is_empty() {
            self.nav.section = SidebarSection::Environments;
            self.status_left = "belum ada environment".into();
            cx.notify();
            return;
        }
        let current = self
            .settings
            .active_environment
            .as_ref()
            .and_then(|name| envs.iter().position(|env| &env.name == name));
        let next = match current {
            Some(index) if index + 1 < envs.len() => Some(envs[index + 1].name.clone()),
            Some(_) => None,
            None => Some(envs[0].name.clone()),
        };
        self.settings.active_environment.clone_from(&next);
        self.persist_settings();
        self.refresh_environments(cx);
        self.status_left = match next {
            Some(name) => format!("environment aktif: {name}").into(),
            None => "tanpa environment".into(),
        };
        cx.notify();
    }
    /// Export collection konteks/pertama ke format batch 6
    /// (HTML docs / ZIP / `OpenCollection`) di folder exports.
    pub(crate) fn export_current_collection(
        &mut self,
        format: migration::ExportFormat,
        cx: &mut Context<Self>,
    ) {
        let result = (|| -> Result<String, String> {
            let collection = match &self.workspace.collection_context {
                Some(collection) => collection.clone(),
                None => self
                    .container
                    .manage_collections
                    .as_ref()
                    .ok_or("storage tidak tersedia")?
                    .execute_list()
                    .map_err(|e| e.to_string())?
                    .into_iter()
                    .next()
                    .ok_or("belum ada collection")?,
            };
            let storage = self
                .container
                .storage
                .as_ref()
                .ok_or("storage tidak tersedia")?;
            let dir = storage.root().join("exports");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let slug: String = collection
                .name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() {
                        c.to_ascii_lowercase()
                    } else {
                        '-'
                    }
                })
                .collect();
            let path = dir.join(format!("{slug}.{}", format.extension()));
            if format == migration::ExportFormat::Zip {
                let bytes = migration::export_collection_zip(&collection)?;
                std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
            } else {
                let text = self
                    .container
                    .export_collection
                    .execute(&collection, format)?;
                std::fs::write(&path, text).map_err(|e| e.to_string())?;
            }
            Ok(path.display().to_string())
        })();
        self.status_left = match result {
            Ok(path) => format!("export {} ditulis ke {path}", format.label()).into(),
            Err(error) => format!("export gagal: {error}").into(),
        };
        cx.notify();
    }
    #[allow(clippy::too_many_lines)]
    pub(crate) fn execute_action(
        &mut self,
        action: AppAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            AppAction::SendRequest => {
                if let Some(tab) = self.workbench.tabs.get(self.workbench.active_tab) {
                    let request = tab.editor.read(cx).build_request();
                    self.send_request(&request, cx);
                }
            }
            AppAction::SaveRequest => {
                if let Some(tab) = self.workbench.tabs.get(self.workbench.active_tab) {
                    let request = tab.editor.read(cx).build_request();
                    self.save_request(&request, cx);
                }
            }
            AppAction::SaveAll => self.save_all_tabs(cx),
            AppAction::NewTab | AppAction::NewRequest => {
                self.add_tab(cx);
                self.workbench.active_tab = self.workbench.tabs.len() - 1;
                self.persist_session(cx);
                cx.notify();
            }
            AppAction::CloseTab => self.close_tab(self.workbench.active_tab, cx),
            AppAction::CloseOtherTabs => {
                while self.workbench.tabs.len() > 1 {
                    let index = usize::from(self.workbench.active_tab == 0);
                    let before = self.workbench.tabs.len();
                    self.close_tab(index, cx);
                    if self.workbench.tabs.len() == before {
                        break;
                    }
                }
                self.workbench.active_tab = 0;
                cx.notify();
            }
            AppAction::ReopenClosedTab => self.reopen_closed_tab(cx),
            AppAction::NextTab => {
                if !self.workbench.tabs.is_empty() {
                    self.workbench.active_tab =
                        (self.workbench.active_tab + 1) % self.workbench.tabs.len();
                }
                cx.notify();
            }
            AppAction::PreviousTab => {
                if !self.workbench.tabs.is_empty() {
                    self.workbench.active_tab =
                        (self.workbench.active_tab + self.workbench.tabs.len() - 1)
                            % self.workbench.tabs.len();
                }
                cx.notify();
            }
            AppAction::GoToTab(index) => {
                let index = usize::from(index).saturating_sub(1);
                if index < self.workbench.tabs.len() {
                    self.workbench.active_tab = index;
                }
                cx.notify();
            }
            AppAction::CommandPalette => self.open_palette(window, cx),
            AppAction::SidebarSearch => {
                self.nav.section = SidebarSection::Collections;
                let view = self.panels.collections.clone();
                view.update(cx, |view, cx| view.focus_search(window, cx));
                cx.notify();
            }
            AppAction::Import => {
                self.nav.section = SidebarSection::Collections;
                let view = self.panels.collections.clone();
                view.update(cx, |view, cx| view.focus_import(window, cx));
                self.status_left = "tulis path file/folder import lalu Enter".into();
                cx.notify();
            }
            AppAction::CycleEnvironment => self.cycle_environment(cx),
            AppAction::Environments => {
                self.nav.section = SidebarSection::Environments;
                cx.notify();
            }
            AppAction::Collections => {
                self.nav.section = SidebarSection::Collections;
                cx.notify();
            }
            AppAction::Runner => {
                self.nav.section = SidebarSection::Runner;
                cx.notify();
            }
            AppAction::MockServer => {
                self.nav.section = SidebarSection::Mock;
                cx.notify();
            }
            AppAction::Cookies => {
                self.nav.section = SidebarSection::Cookies;
                cx.notify();
            }
            AppAction::History => {
                self.nav.section = SidebarSection::History;
                cx.notify();
            }
            AppAction::Preferences => {
                self.overlays.settings_open = !self.overlays.settings_open;
                cx.notify();
            }
            AppAction::ZoomIn => {
                self.settings.zoom_percent = (self.settings.zoom_percent + 10).min(200);
                self.persist_settings();
                self.refresh_theme_scale(cx);
                self.status_left = format!("zoom {}%", self.settings.zoom_percent).into();
                cx.notify();
            }
            AppAction::ZoomOut => {
                self.settings.zoom_percent = self.settings.zoom_percent.saturating_sub(10).max(50);
                self.persist_settings();
                self.refresh_theme_scale(cx);
                self.status_left = format!("zoom {}%", self.settings.zoom_percent).into();
                cx.notify();
            }
            AppAction::ZoomReset => {
                self.settings.zoom_percent = 100;
                self.persist_settings();
                self.refresh_theme_scale(cx);
                self.status_left = "zoom 100%".into();
                cx.notify();
            }
            AppAction::Prettify => {
                if let Some(tab) = self.workbench.tabs.get(self.workbench.active_tab) {
                    let editor = tab.editor.clone();
                    editor.update(cx, feature_editor::EditorView::prettify_body);
                }
                self.status_left = "body di-prettify".into();
                cx.notify();
            }
            AppAction::Terminal => {
                self.overlays.terminal_open = !self.overlays.terminal_open;
                if self.overlays.terminal_open {
                    self.settings_ui.active_setting = Some(SettingField::TerminalInput);
                    window.focus(&self.focus, cx);
                }
                cx.notify();
            }
            AppAction::Changelog => {
                self.overlays.changelog_open = !self.overlays.changelog_open;
                cx.notify();
            }
            AppAction::Notifications => {
                self.overlays.notifications_open = !self.overlays.notifications_open;
                cx.notify();
            }
            AppAction::CheckUpdates => self.check_updates(cx),
            AppAction::ExportDocs => {
                self.export_current_collection(migration::ExportFormat::HtmlDocs, cx);
            }
            AppAction::ExportZip => {
                self.export_current_collection(migration::ExportFormat::Zip, cx);
            }
            AppAction::ExportOpenCollection => {
                self.export_current_collection(migration::ExportFormat::OpenCollection, cx);
            }
            AppAction::WorkspaceHome => {
                self.nav.section = SidebarSection::Home;
                cx.notify();
            }
            AppAction::GitStudio => {
                self.nav.section = SidebarSection::Git;
                cx.notify();
            }
            AppAction::ApiSpecs => {
                self.nav.section = SidebarSection::Specs;
                cx.notify();
            }
            AppAction::AiAssistant => {
                self.nav.section = SidebarSection::Ai;
                cx.notify();
            }
            AppAction::Devtools => {
                self.nav.section = SidebarSection::Devtools;
                cx.notify();
            }
            AppAction::About => {
                self.overlays.about_open = !self.overlays.about_open;
                cx.notify();
            }
            AppAction::Quit => cx.quit(),
        }
    }
    /// Handler keyboard akar jendela: palette terbuka =
    /// navigasi palette; selain itu chord -> aksi keybinding.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn on_root_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = event.keystroke.modifiers;
        if self.overlays.palette_open {
            match event.keystroke.key.as_str() {
                "escape" => {
                    self.overlays.palette_open = false;
                    cx.notify();
                }
                "down" => {
                    self.overlays.palette_selected =
                        self.overlays.palette_selected.saturating_add(1);
                    cx.notify();
                }
                "up" => {
                    self.overlays.palette_selected =
                        self.overlays.palette_selected.saturating_sub(1);
                    cx.notify();
                }
                "backspace" => {
                    self.overlays.palette_query.pop();
                    self.overlays.palette_selected = 0;
                    cx.notify();
                }
                "enter" => {
                    let items =
                        search_palette(&self.palette_items(cx), &self.overlays.palette_query, 12);
                    if let Some(item) = items
                        .get(
                            self.overlays
                                .palette_selected
                                .min(items.len().saturating_sub(1)),
                        )
                        .cloned()
                    {
                        self.execute_palette_item(item, window, cx);
                    }
                }
                _ => {
                    if !modifiers.control && !modifiers.platform {
                        if let Some(text) = &event.keystroke.key_char {
                            self.overlays.palette_query.push_str(text);
                            self.overlays.palette_selected = 0;
                            cx.notify();
                        }
                    }
                }
            }
            cx.stop_propagation();
            return;
        }
        // D7: Ctrl+Shift+1..9 navigasi halaman/panel (registry).
        if modifiers.control && modifiers.shift && !modifiers.alt {
            if let Some(digit) = event
                .keystroke
                .key
                .chars()
                .next()
                .filter(char::is_ascii_digit)
            {
                if let Some(mode) = SidebarSection::from_shortcut(digit) {
                    self.navigate(mode, cx);
                    cx.stop_propagation();
                    return;
                }
            }
        }
        // F6: siklus fokus editor -> collections -> response
        // -> history (urutan Tab antar panel, putaran poles A).
        if event.keystroke.key == "f6" {
            self.nav.focus_cycle = (self.nav.focus_cycle + 1) % 4;
            let handle = match self.nav.focus_cycle {
                0 => self
                    .workbench
                    .tabs
                    .get(self.workbench.active_tab)
                    .map(|tab| tab.editor.read(cx).focus_handle()),
                1 => Some(self.panels.collections.read(cx).focus_handle()),
                2 => self
                    .workbench
                    .tabs
                    .get(self.workbench.active_tab)
                    .map(|tab| tab.response.read(cx).focus_handle()),
                _ => Some(self.panels.history.read(cx).focus_handle()),
            };
            if let Some(handle) = handle {
                window.focus(&handle, cx);
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // Esc menutup dialog/panel teratas (putaran poles A).
        if event.keystroke.key == "escape" && !modifiers.control && !modifiers.platform {
            if self.overlays.env_menu_open {
                self.overlays.env_menu_open = false;
            } else if self.overlays.style_menu_open {
                self.overlays.style_menu_open = false;
            } else if self.overlays.about_open {
                self.overlays.about_open = false;
            } else if self.overlays.changelog_open {
                self.overlays.changelog_open = false;
            } else if self.overlays.notifications_open {
                self.overlays.notifications_open = false;
            } else if self.overlays.terminal_open {
                self.overlays.terminal_open = false;
            } else if self.overlays.settings_open {
                self.overlays.settings_open = false;
            } else if self.settings_ui.active_setting.is_some() {
                self.settings_ui.active_setting = None;
            } else {
                return;
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // Field settings/terminal yang aktif ditangani
        // on_settings_key; chord modifier tetap global.
        let Some(chord) = chord_from_parts(
            modifiers.control,
            modifiers.platform,
            modifiers.alt,
            modifiers.shift,
            &event.keystroke.key,
        ) else {
            return;
        };
        if !chord.contains('+') {
            return;
        }
        let bindings = effective_keybindings(&self.settings.keybindings);
        if let Some(action) = action_for_chord(&bindings, &chord) {
            self.execute_action(action, window, cx);
            cx.stop_propagation();
        }
    }
}
