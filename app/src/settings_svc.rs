//! Modul: `settings_svc` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;
use ::ui::ThemedView as _;

impl Shell {
    pub(crate) fn setting_text(&self, field: SettingField) -> &str {
        match field {
            SettingField::ProxyUrl => &self.settings_ui.proxy_url_text,
            SettingField::ProxyBypass => &self.settings_ui.proxy_bypass_text,
            SettingField::ProxyPac => &self.settings_ui.proxy_pac_text,
            SettingField::DotEnv => &self.settings_ui.dotenv_text,
            SettingField::CustomCa => &self.settings_ui.custom_ca_text,
            SettingField::ClientCerts => &self.settings_ui.client_certs_text,
            SettingField::GlobalVars => &self.settings_ui.global_vars_text,
            SettingField::PromptVars => &self.settings_ui.prompt_vars_text,
            SettingField::Keybindings => &self.settings_ui.keybindings_text,
            SettingField::AiEndpoint => &self.ai.endpoint_text,
            SettingField::AiModel => &self.ai.model_text,
            SettingField::AiApiKey => &self.ai.api_key_text,
            SettingField::AiChat => &self.ai.input,
            SettingField::WorkspaceName => &self.workspace.name_text,
            SettingField::WorkspaceDocs => &self.workspace.docs_text,
            SettingField::WorkspaceVars => &self.workspace.vars_text,
            SettingField::SpecSource => &self.specs.source_text,
            SettingField::TerminalInput => &self.overlays.terminal_input,
        }
    }

    pub(crate) fn setting_is_multiline(field: SettingField) -> bool {
        matches!(
            field,
            SettingField::ClientCerts
                | SettingField::GlobalVars
                | SettingField::PromptVars
                | SettingField::Keybindings
                | SettingField::WorkspaceDocs
                | SettingField::WorkspaceVars
                | SettingField::DotEnv
        )
    }

    pub(crate) fn setting_text_mut(&mut self, field: SettingField) -> &mut String {
        match field {
            SettingField::ProxyUrl => &mut self.settings_ui.proxy_url_text,
            SettingField::ProxyBypass => &mut self.settings_ui.proxy_bypass_text,
            SettingField::ProxyPac => &mut self.settings_ui.proxy_pac_text,
            SettingField::DotEnv => &mut self.settings_ui.dotenv_text,
            SettingField::CustomCa => &mut self.settings_ui.custom_ca_text,
            SettingField::ClientCerts => &mut self.settings_ui.client_certs_text,
            SettingField::GlobalVars => &mut self.settings_ui.global_vars_text,
            SettingField::PromptVars => &mut self.settings_ui.prompt_vars_text,
            SettingField::Keybindings => &mut self.settings_ui.keybindings_text,
            SettingField::AiEndpoint => &mut self.ai.endpoint_text,
            SettingField::AiModel => &mut self.ai.model_text,
            SettingField::AiApiKey => &mut self.ai.api_key_text,
            SettingField::AiChat => &mut self.ai.input,
            SettingField::WorkspaceName => &mut self.workspace.name_text,
            SettingField::WorkspaceDocs => &mut self.workspace.docs_text,
            SettingField::WorkspaceVars => &mut self.workspace.vars_text,
            SettingField::SpecSource => &mut self.specs.source_text,
            SettingField::TerminalInput => &mut self.overlays.terminal_input,
        }
    }
    pub(crate) fn on_settings_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = self.settings_ui.active_setting else {
            return;
        };
        let multiline = Self::setting_is_multiline(field);
        let mut cursor = self.settings_ui.setting_cursor;
        let outcome = {
            let text = self.setting_text_mut(field);
            ::ui::apply_text_key(text, &mut cursor, event, multiline, cx)
        };
        self.settings_ui.setting_cursor = cursor;
        match outcome {
            ::ui::TextKeyOutcome::Escape => {
                self.settings_ui.active_setting = None;
            }
            ::ui::TextKeyOutcome::Submit if !multiline => match field {
                SettingField::TerminalInput => self.run_terminal(cx),
                SettingField::AiChat => self.ai_send("chat", cx),
                SettingField::WorkspaceName => self.create_workspace(cx),
                SettingField::SpecSource => self.view_spec_source(cx),
                _ => self.apply_settings_texts(),
            },
            _ => {}
        }
        if matches!(
            field,
            SettingField::GlobalVars | SettingField::PromptVars | SettingField::WorkspaceVars
        ) && outcome == ::ui::TextKeyOutcome::Changed
        {
            self.apply_settings_texts();
            self.sync_editor_variables(cx);
        }
        cx.notify();
    }
    /// Terapkan field teks settings (proxy/CA/client cert) + simpan.
    pub(crate) fn apply_settings_texts(&mut self) {
        self.settings.proxy_url = self.settings_ui.proxy_url_text.trim().to_string();
        self.settings.proxy_bypass = self.settings_ui.proxy_bypass_text.trim().to_string();
        self.settings.proxy_pac_url = self.settings_ui.proxy_pac_text.trim().to_string();
        self.settings.custom_ca_path = self.settings_ui.custom_ca_text.trim().to_string();
        self.settings.client_certs = self
            .settings_ui
            .client_certs_text
            .lines()
            .filter_map(|line| {
                let (host, rest) = line.trim().split_once('=')?;
                if host.trim().is_empty() || rest.trim().is_empty() {
                    return None;
                }
                let (path, passphrase) = match rest.split_once('|') {
                    Some((path, passphrase)) => (path.trim(), passphrase.trim()),
                    None => (rest.trim(), ""),
                };
                Some(ClientCert {
                    host: host.trim().to_string(),
                    cert_path: path.to_string(),
                    passphrase: passphrase.to_string(),
                })
            })
            .collect();
        let parse_variables = |text: &str| -> Vec<Variable> {
            text.lines()
                .filter_map(|line| {
                    let (key, value) = line.trim().split_once('=')?;
                    let (secret, key) = match key.trim().strip_prefix('!') {
                        Some(stripped) => (true, stripped.trim()),
                        None => (false, key.trim()),
                    };
                    if key.is_empty() {
                        return None;
                    }
                    Some(Variable {
                        name: key.to_string(),
                        value: value.trim().to_string(),
                        secret,
                        enabled: true,
                    })
                })
                .collect()
        };
        self.settings.global_variables = parse_variables(&self.settings_ui.global_vars_text);
        self.settings.prompt_variables = parse_variables(&self.settings_ui.prompt_vars_text);
        self.settings.ai_endpoint = self.ai.endpoint_text.trim().to_string();
        self.settings.ai_model = self.ai.model_text.trim().to_string();
        self.settings.ai_api_key = self.ai.api_key_text.trim().to_string();
        let mut has_warning = false;
        match parse_keybindings_text(&self.settings_ui.keybindings_text) {
            Ok(bindings) => {
                // Simpan hanya yang beda dari bawaan.
                let defaults = domain::default_keybindings();
                self.settings.keybindings = bindings
                    .into_iter()
                    .filter(|binding| {
                        !defaults.iter().any(|default| {
                            default.action == binding.action && default.chord == binding.chord
                        })
                    })
                    .collect();
                let conflicts =
                    keybinding_conflicts(&effective_keybindings(&self.settings.keybindings));
                if !conflicts.is_empty() {
                    has_warning = true;
                    self.status_left =
                        format!("peringatan konflik keybinding: {}", conflicts.join(", ")).into();
                }
            }
            Err(error) => {
                has_warning = true;
                self.status_left = format!("keybinding tidak valid: {error}").into();
            }
        }
        self.persist_settings();
        if !has_warning {
            self.status_left = "settings tersimpan".into();
        }
    }
    /// Ganti style tema live: shell + semua fitur (termasuk tab)
    /// menerima tema baru, pilihan tersimpan ke settings.yaml.
    pub(crate) fn apply_style(&mut self, id: StyleId, cx: &mut Context<Self>) {
        self.settings.theme_style = theme_style_of(id);
        self.theme = Theme::for_style(id)
            .with_accent(self.settings.accent_palette.as_deref())
            .with_scale(self.settings.font_size, self.settings.zoom_percent);
        self.propagate_theme(cx);
        self.persist_settings();
        self.status_left = format!("style tema: {}", id.label()).into();
        cx.notify();
    }
    /// Ganti aksen color palette aplikasi (None = bawaan style).
    pub(crate) fn apply_accent_palette(&mut self, accent: Option<String>, cx: &mut Context<Self>) {
        self.settings.accent_palette = accent;
        let id = style_id_of(self.settings.theme_style);
        self.theme = Theme::for_style(id)
            .with_accent(self.settings.accent_palette.as_deref())
            .with_scale(self.settings.font_size, self.settings.zoom_percent);
        self.propagate_theme(cx);
        self.persist_settings();
        let label = self
            .settings
            .accent_palette
            .as_deref()
            .unwrap_or("Bawaan style");
        self.status_left = format!("palet aksen: {label}").into();
        cx.notify();
    }
    /// Satu pintu propagasi tema ke semua panel + tab.
    pub(crate) fn propagate_theme(&self, cx: &mut Context<Self>) {
        let theme = self.theme;
        self.panels
            .collections
            .update(cx, |view, cx| view.apply_theme(theme, cx));
        self.panels
            .runner
            .update(cx, |view, cx| view.apply_theme(theme, cx));
        self.panels
            .mock
            .update(cx, |view, cx| view.apply_theme(theme, cx));
        self.panels
            .git
            .update(cx, |view, cx| view.apply_theme(theme, cx));
        self.panels
            .environments
            .update(cx, |view, cx| view.apply_theme(theme, cx));
        self.panels
            .history
            .update(cx, |view, cx| view.apply_theme(theme, cx));
        self.panels
            .cookies
            .update(cx, |view, cx| view.apply_theme(theme, cx));
        for tab in &self.workbench.tabs.items {
            tab.editor
                .update(cx, |view, cx| view.apply_theme(theme, cx));
            tab.response
                .update(cx, |view, cx| view.apply_theme(theme, cx));
            tab.websocket
                .update(cx, |view, cx| view.apply_theme(theme, cx));
            tab.grpc.update(cx, |view, cx| view.apply_theme(theme, cx));
        }
    }

    pub(crate) fn persist_settings(&mut self) {
        if let Some(uc) = &self.container.manage_settings {
            if let Err(error) = uc.execute_save(&self.settings) {
                self.status_left = format!("gagal simpan settings: {error}").into();
            }
        }
    }
    /// Hubungkan sesi WebSocket tab: thread latar menjalankan
    /// runtime tokio + sesi core, log dijembatani ke GPUI.
    #[allow(clippy::too_many_lines)]
    /// Settings efektif: proxy/certs/CA collection konteks
    /// menimpa global (dipakai HTTP/WS/gRPC/runner).
    pub(crate) fn effective_settings(&self) -> Settings {
        self.workspace.collection_context.as_ref().map_or_else(
            || self.settings.clone(),
            |collection| collection.effective_settings(&self.settings),
        )
    }
    /// Pemilih file native GPUI (`prompt_for_paths`, dialog OS —
    /// setara rfd tanpa dependensi tambahan). Hasil pertama
    /// diteruskan ke `apply`.
    pub(crate) fn pick_path(
        files: bool,
        directories: bool,
        prompt: &'static str,
        cx: &mut Context<Self>,
        apply: impl FnOnce(&mut Self, String, &mut Context<Self>) + 'static,
    ) {
        let receiver = cx.prompt_for_paths(gpui::PathPromptOptions {
            files,
            directories,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let picked = receiver.await;
            let () = entity.update(cx, |this, cx| match picked {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        apply(this, path.display().to_string(), cx);
                    }
                }
                Ok(Ok(None)) => {
                    this.status_left = "pemilihan file dibatalkan".into();
                    cx.notify();
                }
                Ok(Err(error)) => {
                    this.status_left = format!("pemilih file gagal: {error}").into();
                    cx.notify();
                }
                Err(_) => {}
            });
        })
        .detach();
    }
    pub(crate) fn pick_import_file(cx: &mut Context<Self>) {
        Self::pick_path(
            true,
            false,
            "Pilih file import collection",
            cx,
            |this, path, cx| {
                this.import_collection(&path, cx);
            },
        );
    }
    pub(crate) fn pick_import_folder(cx: &mut Context<Self>) {
        Self::pick_path(
            false,
            true,
            "Pilih folder collection (Bruno/OpenCollection)",
            cx,
            |this, path, cx| {
                this.import_collection(&path, cx);
            },
        );
    }
    pub(crate) fn pick_git_dir(cx: &mut Context<Self>) {
        Self::pick_path(
            false,
            true,
            "Pilih folder repo Git",
            cx,
            |this, path, cx| {
                let git = this.panels.git.clone();
                git.update(cx, |view, cx| view.set_dir(path.clone(), cx));
                this.status_left = format!("folder git: {path}").into();
                cx.notify();
            },
        );
    }
    pub(crate) fn pick_body_file(index: usize, cx: &mut Context<Self>) {
        Self::pick_path(
            true,
            false,
            "Pilih file upload",
            cx,
            move |this, path, cx| {
                if let Some(tab) = this.workbench.tabs.items.get(index) {
                    let editor = tab.editor.clone();
                    editor.update(cx, |view, cx| view.set_body_file_path(path, cx));
                }
                cx.notify();
            },
        );
    }
    pub(crate) fn pick_proto_file(index: usize, cx: &mut Context<Self>) {
        Self::pick_path(
            true,
            false,
            "Pilih file .proto",
            cx,
            move |this, path, cx| {
                if let Some(tab) = this.workbench.tabs.items.get(index) {
                    let grpc = tab.grpc.clone();
                    grpc.update(cx, |view, cx| view.set_proto_path(path, cx));
                }
                cx.notify();
            },
        );
    }
    /// Pilih file CA kustom / sertifikat klien dari Preferences.
    pub(crate) fn pick_cert_file(ca: bool, cx: &mut Context<Self>) {
        Self::pick_path(
            true,
            false,
            "Pilih file sertifikat",
            cx,
            move |this, path, cx| {
                if ca {
                    this.settings_ui.custom_ca_text = path;
                } else if this.settings_ui.client_certs_text.trim().is_empty() {
                    this.settings_ui.client_certs_text = format!("*={path}");
                } else {
                    this.settings_ui.client_certs_text.push_str("\n*=");
                    this.settings_ui.client_certs_text.push_str(&path);
                }
                this.apply_settings_texts();
                cx.notify();
            },
        );
    }
    /// Simpan editor .env ke folder data + muat ulang variabel.
    pub(crate) fn save_dotenv(&mut self, cx: &mut Context<Self>) {
        let document = domain::DotEnvDocument::parse(&self.settings_ui.dotenv_text);
        let problems = document.problems();
        let Some(storage) = &self.container.storage else {
            self.status_left = "storage tidak tersedia untuk .env".into();
            cx.notify();
            return;
        };
        match std::fs::write(storage.dotenv_path(), document.render()) {
            Ok(()) => {
                self.settings_ui.dotenv_text = document.render();
                self.apply_dotenv(cx);
                self.status_left = if problems.is_empty() {
                    format!(".env tersimpan ({} variabel)", document.entries().len()).into()
                } else {
                    format!(".env tersimpan; peringatan: {}", problems.join("; ")).into()
                };
            }
            Err(error) => {
                self.status_left = format!("gagal menulis .env: {error}").into();
            }
        }
        cx.notify();
    }
    /// Terapkan ulang skala teks tema (zoom/font) ke semua fitur.
    pub(crate) fn refresh_theme_scale(&mut self, cx: &mut Context<Self>) {
        let id = self.theme.style_id;
        self.theme = Theme::for_style(id)
            .with_accent(self.settings.accent_palette.as_deref())
            .with_scale(self.settings.font_size, self.settings.zoom_percent);
        self.propagate_theme(cx);
        cx.notify();
    }
}
