//! Modul: `settings_arms` (isi seksi Settings, pecahan tahap 6).

#[allow(clippy::wildcard_imports)]
use crate::*;

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn settings_arm_proxy(
        &self,
        mut panel: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        panel = panel
            .child(
                components::button(
                    &theme,
                    "proxy-mode",
                    ButtonVariant::Outlined,
                    Some(Icon::Globe),
                    format!(
                        "Proxy: {} (klik ganti off/manual/system/pac)",
                        self.settings.proxy_mode.label()
                    ),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.proxy_mode = this.settings.proxy_mode.next();
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(self.setting_field(
                cx,
                "proxy-url",
                "Proxy URL manual (http://host:port atau socks5://host:port)",
                &self.settings_ui.proxy_url_text.clone(),
                SettingField::ProxyUrl,
            ))
            .child(self.setting_field(
                cx,
                "proxy-bypass",
                "Proxy bypass (koma: localhost,*.internal)",
                &self.settings_ui.proxy_bypass_text.clone(),
                SettingField::ProxyBypass,
            ))
            .child(self.setting_field(
                cx,
                "proxy-pac",
                "Sumber PAC (path file .pac / URL http://...)",
                &self.settings_ui.proxy_pac_text.clone(),
                SettingField::ProxyPac,
            ))
            .child(
                components::button(
                    &theme,
                    "proxy-pac-pick",
                    ButtonVariant::Text,
                    Some(Icon::FolderOpen),
                    "Pilih file .pac (native)...",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_this, _, _, cx| {
                        Shell::pick_path(true, false, "Pilih file PAC", cx, |this, path, cx| {
                            this.settings_ui.proxy_pac_text = path;
                            this.settings.proxy_mode = domain::models::ProxyMode::Pac;
                            this.apply_settings_texts();
                            cx.notify();
                        });
                    }),
                ),
            );
        panel
    }
    #[allow(clippy::too_many_lines)]
    pub(crate) fn settings_arm_certs(
        &self,
        mut panel: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        panel = panel
            .child(self.setting_field(
                cx,
                "custom-ca",
                "CA kustom: path file PEM",
                &self.settings_ui.custom_ca_text.clone(),
                SettingField::CustomCa,
            ))
            .child(
                components::button(
                    &theme,
                    "ca-pick",
                    ButtonVariant::Text,
                    Some(Icon::FolderOpen),
                    "Pilih file CA (native)...",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_this, _, _, cx| Shell::pick_cert_file(true, cx)),
                ),
            )
            .child(self.setting_field(
                cx,
                "client-certs",
                "Sertifikat klien mTLS per baris: host=path.pem|.p12|passphrase",
                &self.settings_ui.client_certs_text.clone(),
                SettingField::ClientCerts,
            ))
            .child(
                components::button(
                    &theme,
                    "cert-pick",
                    ButtonVariant::Text,
                    Some(Icon::FolderOpen),
                    "Pilih sertifikat klien (native)...",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_this, _, _, cx| Shell::pick_cert_file(false, cx)),
                ),
            );
        panel
    }
    #[allow(clippy::too_many_lines)]
    pub(crate) fn settings_arm_ai(
        &self,
        mut panel: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let suggestions = domain::model_suggestions(&self.ai.model_text);
        let mut suggestion_row = div().flex().flex_wrap().gap_1();
        for (index, model) in suggestions.iter().take(8).enumerate() {
            let model = (*model).to_string();
            suggestion_row = suggestion_row.child(
                components::filter_chip(
                    &theme,
                    format!("ai-model-suggest-{index}"),
                    model.clone(),
                    self.ai.model_text.trim() == model,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.ai.model_text.clone_from(&model);
                        this.apply_settings_texts();
                        cx.notify();
                    }),
                ),
            );
        }
        panel = panel
                .child(div().text_sm().text_color(theme.text_muted).child(
                    "Asisten AI (beta): penyedia OpenAI-compatible. API key hanya di                          settings.yaml lokal, dimask di UI/log, tidak ikut export.                          Chat/generate/inline-assist di rail AI.",
                ))
                .child(self.setting_field(
                    cx,
                    "ai-endpoint",
                    "Endpoint AI (https://…/v1)",
                    &self.ai.endpoint_text.clone(),
                    SettingField::AiEndpoint,
                ))
                .child(self.setting_field(
                    cx,
                    "ai-model",
                    "Model AI (autocomplete di bawah)",
                    &self.ai.model_text.clone(),
                    SettingField::AiModel,
                ))
                .child(suggestion_row)
                .child(self.setting_field(
                    cx,
                    "ai-api-key",
                    &format!(
                        "API key AI (tersimpan: {})",
                        domain::mask_secret(&self.settings.ai_api_key)
                    ),
                    &self.ai.api_key_text.clone(),
                    SettingField::AiApiKey,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            components::button(
                                &theme,
                                "ai-test",
                                ButtonVariant::Outlined,
                                Some(Icon::Plug),
                                "Tes koneksi AI",
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.ai_test(cx)),
                            ),
                        )
                        .child(
                            components::button(
                                &theme,
                                "ai-open-panel",
                                ButtonVariant::Tonal,
                                Some(Icon::Bolt),
                                "Buka panel AI",
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.nav.go(SidebarSection::Ai);
                                    this.overlays.close(Overlay::Settings);
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .child(
                    widgets::toggle_row(
                        &theme,
                        "toggle-beta-ai",
                        "Aktifkan asisten AI (beta)",
                        self.settings.beta_ai_assistant,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.settings.beta_ai_assistant = !this.settings.beta_ai_assistant;
                            this.persist_settings();
                            cx.notify();
                        }),
                    ),
                );
        if !self.ai.status.is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(SharedString::from(self.ai.status.clone())),
            );
        }
        panel
    }
    #[allow(clippy::too_many_lines)]
    pub(crate) fn settings_arm_beta(
        &self,
        mut panel: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        panel = panel
            .child(
                widgets::toggle_row(
                    &theme,
                    "toggle-beta-mock",
                    "Mock server (beta)",
                    self.settings.beta_mock_server,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.beta_mock_server = !this.settings.beta_mock_server;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(
                widgets::toggle_row(
                    &theme,
                    "toggle-beta-ai-2",
                    "Asisten AI (beta)",
                    self.settings.beta_ai_assistant,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.beta_ai_assistant = !this.settings.beta_ai_assistant;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(
                widgets::toggle_row(
                    &theme,
                    "toggle-beta-apps",
                    "Collection Apps HTML/JS (beta)",
                    self.settings.beta_collection_apps,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.beta_collection_apps = !this.settings.beta_collection_apps;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            );
        panel
    }
    #[allow(clippy::too_many_lines)]
    pub(crate) fn settings_arm_cache(
        &self,
        mut panel: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let size = self
            .container
            .storage
            .as_ref()
            .map_or(0, nyawit_core::Storage::cache_size_bytes);
        panel = panel
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(SharedString::from(format!(
                        "Cache + exports: {:.1} KiB (collection/settings tidak disentuh)",
                        f64::from(u32::try_from(size).unwrap_or(u32::MAX)) / 1024.0
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        components::button(
                            &theme,
                            "cache-open-data",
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
                            "cache-open-exports",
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
                    )
                    .child(
                        components::button(
                            &theme,
                            "cache-clear",
                            ButtonVariant::Outlined,
                            Some(Icon::Trash),
                            "Bersihkan cache + exports",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                let result = this
                                    .container
                                    .storage
                                    .as_ref()
                                    .map(nyawit_core::Storage::clear_cache);
                                this.status_left = match result {
                                    Some(Ok(bytes)) => {
                                        format!("cache dibersihkan ({bytes} byte bebas)").into()
                                    }
                                    Some(Err(error)) => {
                                        format!("bersihkan cache gagal: {error}").into()
                                    }
                                    None => "storage tidak tersedia".into(),
                                };
                                cx.notify();
                            }),
                        ),
                    ),
            );
        panel
    }
    #[allow(clippy::too_many_lines)]
    pub(crate) fn settings_arm_about(
        &self,
        mut panel: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        panel = panel.child(self.render_about(cx));
        panel
    }
}
