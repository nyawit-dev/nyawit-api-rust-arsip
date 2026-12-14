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
        self.overlays.open(Overlay::Palette);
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
        self.overlays.close(Overlay::Palette);
        match item.action {
            PaletteAction::App(action) => self.execute_action(action, window, cx),
            PaletteAction::OpenSettingsSection(label) => {
                self.settings_ui.go_section(PrefSection::from_label(&label));
                self.overlays.open(Overlay::Settings);
                cx.notify();
            }
            PaletteAction::OpenCollection(name) => {
                self.nav.go(SidebarSection::Collections);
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
                        let origin = DocumentOrigin {
                            workspace: self.workspace.registry.active.clone(),
                            collection: collection.clone(),
                            request: request.name.clone(),
                        };
                        self.open_request(&request, Some(origin), cx);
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
            self.nav.go(SidebarSection::Environments);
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
                if let Some(tab) = self.workbench.tabs.items.get(self.workbench.tabs.active) {
                    let request = tab.editor.read(cx).build_request();
                    self.send_request(&request, cx);
                }
            }
            AppAction::SaveRequest => {
                if let Some(tab) = self.workbench.tabs.items.get(self.workbench.tabs.active) {
                    let request = tab.editor.read(cx).build_request();
                    self.save_request(&request, cx);
                }
            }
            AppAction::SaveAll => self.save_all_tabs(cx),
            AppAction::NewTab | AppAction::NewRequest => {
                self.add_tab(cx);
                self.workbench.tabs.active = self.workbench.tabs.items.len() - 1;
                self.persist_session(cx);
                cx.notify();
            }
            AppAction::CloseTab => self.close_tab(self.workbench.tabs.active, cx),
            AppAction::CloseOtherTabs => {
                while self.workbench.tabs.items.len() > 1 {
                    let index = usize::from(self.workbench.tabs.active == 0);
                    let before = self.workbench.tabs.items.len();
                    self.close_tab(index, cx);
                    if self.workbench.tabs.items.len() == before {
                        break;
                    }
                }
                self.workbench.tabs.active = 0;
                cx.notify();
            }
            AppAction::ReopenClosedTab => self.reopen_closed_tab(cx),
            AppAction::NextTab => {
                self.workbench.tabs.next();
                cx.notify();
            }
            AppAction::PreviousTab => {
                self.workbench.tabs.previous();
                cx.notify();
            }
            AppAction::GoToTab(index) => {
                let index = usize::from(index).saturating_sub(1);
                self.workbench.tabs.select(index);
                cx.notify();
            }
            AppAction::CommandPalette => self.open_palette(window, cx),
            AppAction::SidebarSearch => {
                self.nav.go(SidebarSection::Collections);
                if self.sidebar_collapsed() {
                    self.overlays.open(Overlay::Panel);
                }
                let view = self.panels.collections.clone();
                view.update(cx, |view, cx| view.focus_search(window, cx));
                cx.notify();
            }
            AppAction::Import => {
                self.nav.go(SidebarSection::Collections);
                if self.sidebar_collapsed() {
                    self.overlays.open(Overlay::Panel);
                }
                let view = self.panels.collections.clone();
                view.update(cx, |view, cx| view.focus_import(window, cx));
                self.status_left = "tulis path file/folder import lalu Enter".into();
                cx.notify();
            }
            AppAction::CycleEnvironment => self.cycle_environment(cx),
            AppAction::Environments => {
                self.nav.go(SidebarSection::Environments);
                if self.sidebar_collapsed() {
                    self.overlays.open(Overlay::Panel);
                }
                cx.notify();
            }
            AppAction::Collections => {
                self.nav.go(SidebarSection::Collections);
                if self.sidebar_collapsed() {
                    self.overlays.open(Overlay::Panel);
                }
                cx.notify();
            }
            AppAction::Runner => {
                self.nav.go(SidebarSection::Runner);
                if self.sidebar_collapsed() {
                    self.overlays.open(Overlay::Panel);
                }
                cx.notify();
            }
            AppAction::MockServer => {
                self.nav.go(SidebarSection::Mock);
                cx.notify();
            }
            AppAction::Cookies => {
                self.nav.go(SidebarSection::Cookies);
                if self.sidebar_collapsed() {
                    self.overlays.open(Overlay::Panel);
                }
                cx.notify();
            }
            AppAction::History => {
                self.nav.go(SidebarSection::History);
                if self.sidebar_collapsed() {
                    self.overlays.open(Overlay::Panel);
                }
                cx.notify();
            }
            AppAction::ToggleSidebar => {
                if self.nav.viewport.0 < 1100. {
                    self.overlays.toggle(Overlay::Panel);
                } else {
                    self.nav.sidebar_pref = Some(!self.sidebar_collapsed());
                }
                cx.notify();
            }
            AppAction::OpenDataFolder => {
                let target = self
                    .container
                    .storage
                    .as_ref()
                    .map_or_else(|| std::path::PathBuf::from("."), |s| s.root().to_path_buf());
                match nyawit_core::open_folder_in_explorer(&target) {
                    Ok(()) => {
                        self.status_left =
                            format!("folder data dibuka: {}", target.display()).into();
                    }
                    Err(error) => self.status_left = error.into(),
                }
                cx.notify();
            }
            AppAction::OpenExportsFolder => {
                let target = self.container.storage.as_ref().map_or_else(
                    || std::path::PathBuf::from("exports"),
                    |s| s.root().join("exports"),
                );
                match nyawit_core::open_folder_in_explorer(&target) {
                    Ok(()) => {
                        self.status_left =
                            format!("folder exports dibuka: {}", target.display()).into();
                    }
                    Err(error) => self.status_left = error.into(),
                }
                cx.notify();
            }
            AppAction::Preferences => {
                self.overlays.toggle(Overlay::Settings);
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
                if let Some(tab) = self.workbench.tabs.items.get(self.workbench.tabs.active) {
                    let editor = tab.editor.clone();
                    editor.update(cx, feature_editor::EditorView::prettify_body);
                }
                self.status_left = "body di-prettify".into();
                cx.notify();
            }
            AppAction::Terminal => {
                self.overlays.toggle(Overlay::Terminal);
                if self.overlays.is_open(Overlay::Terminal) {
                    self.settings_ui.active_setting = Some(SettingField::TerminalInput);
                    window.focus(&self.focus, cx);
                }
                cx.notify();
            }
            AppAction::Changelog => {
                self.overlays.toggle(Overlay::Changelog);
                cx.notify();
            }
            AppAction::Notifications => {
                self.overlays.toggle(Overlay::Notifications);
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
                self.nav.go(SidebarSection::Home);
                cx.notify();
            }
            AppAction::GitStudio => {
                self.nav.go(SidebarSection::Git);
                cx.notify();
            }
            AppAction::ApiSpecs => {
                self.nav.go(SidebarSection::Specs);
                cx.notify();
            }
            AppAction::AiAssistant => {
                self.nav.go(SidebarSection::Ai);
                cx.notify();
            }
            AppAction::Devtools => {
                self.nav.go(SidebarSection::Devtools);
                cx.notify();
            }
            AppAction::About => {
                self.overlays.toggle(Overlay::About);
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
        if self.overlays.is_open(Overlay::Palette) {
            match event.keystroke.key.as_str() {
                "escape" => {
                    self.overlays.close(Overlay::Palette);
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
                    if let Some(link) = domain::parse_deep_link(&self.overlays.palette_query) {
                        self.overlays.close(Overlay::Palette);
                        self.overlays.palette_query.clear();
                        self.apply_deep_link(link, cx);
                        cx.stop_propagation();
                        return;
                    }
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
                    if !((modifiers.control || modifiers.platform) && !modifiers.alt) {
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
        if modifiers.alt && event.keystroke.key == "left" {
            self.go_back(cx);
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
                    .items
                    .get(self.workbench.tabs.active)
                    .map(|tab| tab.editor.read(cx).focus_handle()),
                1 => Some(self.panels.collections.read(cx).focus_handle()),
                2 => self
                    .workbench
                    .tabs
                    .items
                    .get(self.workbench.tabs.active)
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
            // Satu urutan Esc: tutup overlay teratas stack.
            if self.overlays.host.pop().is_some() {
                cx.stop_propagation();
                cx.notify();
                return;
            }
            if self.settings_ui.active_setting.take().is_some() {
                cx.stop_propagation();
                cx.notify();
                return;
            }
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
