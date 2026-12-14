//! Modul: `settings_render` (pecahan main.rs tahap 2, mekanis).

use crate::screen::Screen as _;
#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        // Chip seksi Preferences: General/Display/Keybindings/
        // Proxy/Certs/AI/Beta/Cache.
        let mut section_chips = div().flex().flex_wrap().gap_2();
        for (index, section) in PrefSection::all().into_iter().enumerate() {
            section_chips = section_chips.child(
                components::filter_chip(
                    &theme,
                    ("pref-section", index),
                    SettingsScreen { section }.identity().title,
                    self.settings_ui.pref_section == section,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.settings_ui.pref_section = section;
                        this.overlays.settings_open = true;
                        cx.notify();
                    }),
                ),
            );
        }
        let mut panel = ui::settings_panel(&theme, self.settings.timeout_secs)
            .child(section_chips)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key));
        match self.settings_ui.pref_section {
            PrefSection::General => {
                panel = panel
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                components::button(
                                    &theme,
                                    "timeout-minus",
                                    ButtonVariant::Tonal,
                                    Some(Icon::Clock),
                                    "Timeout -5s",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.timeout_secs =
                                            this.settings.timeout_secs.saturating_sub(5).max(1);
                                        this.persist_settings();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "timeout-plus",
                                    ButtonVariant::Tonal,
                                    Some(Icon::Clock),
                                    "Timeout +5s",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.timeout_secs += 5;
                                        this.persist_settings();
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-redirect",
                            "Ikuti redirect",
                            self.settings.follow_redirects,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.follow_redirects = !this.settings.follow_redirects;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-tls",
                            "Verifikasi TLS",
                            self.settings.verify_tls,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.verify_tls = !this.settings.verify_tls;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-cookies",
                            "Cookie jar otomatis",
                            self.settings.cookies_enabled,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.cookies_enabled = !this.settings.cookies_enabled;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-autosave",
                            format!(
                                "Auto-save tab (tiap {} detik)",
                                self.settings.auto_save_delay_secs
                            ),
                            self.settings.auto_save,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.auto_save = !this.settings.auto_save;
                                this.services.last_autosave = std::time::Instant::now();
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                components::button(
                                    &theme,
                                    "autosave-minus",
                                    ButtonVariant::Text,
                                    Some(Icon::Clock),
                                    "Delay auto-save -10s",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.auto_save_delay_secs = this
                                            .settings
                                            .auto_save_delay_secs
                                            .saturating_sub(10)
                                            .max(5);
                                        this.persist_settings();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "autosave-plus",
                                    ButtonVariant::Text,
                                    Some(Icon::Clock),
                                    "Delay auto-save +10s",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.auto_save_delay_secs += 10;
                                        this.persist_settings();
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-notifications",
                            "Notifikasi dalam aplikasi",
                            self.settings.notifications_enabled,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.notifications_enabled =
                                    !this.settings.notifications_enabled;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ui::toggle_row(
                            &theme,
                            "toggle-update-check",
                            "Cek pembaruan saat dibuka (tanpa pasang otomatis)",
                            self.settings.check_updates_on_start,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.check_updates_on_start =
                                    !this.settings.check_updates_on_start;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                components::button(
                                    &theme,
                                    "check-updates",
                                    ButtonVariant::Outlined,
                                    Some(Icon::Refresh),
                                    "Cek pembaruan sekarang",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.check_updates(cx);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "show-changelog",
                                    ButtonVariant::Text,
                                    Some(Icon::History),
                                    "Changelog",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.overlays.changelog_open =
                                            !this.overlays.changelog_open;
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "show-onboarding",
                                    ButtonVariant::Text,
                                    Some(Icon::Star),
                                    "Tampilkan onboarding lagi",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.onboarding_done = false;
                                        this.persist_settings();
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "script-mode",
                            ButtonVariant::Outlined,
                            Some(Icon::Code),
                            format!(
                                "Script mode: {} (klik ganti safe/developer)",
                                self.settings.script_mode.label()
                            ),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.script_mode = this.settings.script_mode.next();
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(self.setting_field(
                        cx,
                        "global-vars",
                        "Variabel global per baris kunci=nilai (!kunci = secret)",
                        &self.settings_ui.global_vars_text.clone(),
                        SettingField::GlobalVars,
                    ))
                    .child(self.setting_field(
                        cx,
                        "prompt-vars",
                        "Prompt variable {{?nama}} per baris nama=nilai",
                        &self.settings_ui.prompt_vars_text.clone(),
                        SettingField::PromptVars,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().text_color(theme.text_muted).child(
                                SharedString::from(format!(
                                    "Monitor proses: {}",
                                    self.devtools.monitor_text
                                )),
                            ))
                            .child(
                                components::button(
                                    &theme,
                                    "monitor-refresh",
                                    ButtonVariant::Text,
                                    Some(Icon::Refresh),
                                    "Segarkan",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.refresh_monitor();
                                        cx.notify();
                                    }),
                                ),
                            ),
                    );
            }
            PrefSection::Display => {
                let mut style_chips = div().flex().flex_wrap().gap_2();
                for (index, id) in StyleId::ALL.into_iter().enumerate() {
                    style_chips = style_chips.child(
                        components::filter_chip(
                            &theme,
                            ("style-chip", index),
                            id.label(),
                            theme.style_id == id,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| this.apply_style(id, cx)),
                        ),
                    );
                }
                panel = panel
                    .child(components::section_title(
                        &theme,
                        Icon::Palette,
                        "Style tema",
                    ))
                    .child(style_chips)
                    .child(
                        div()
                            .font_family(theme.tokens().label_font())
                            .text_size(theme.text(typography::BODY_SMALL))
                            .text_color(theme.on_surface_variant)
                            .child(SharedString::from(theme.style_id.description())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                components::button(
                                    &theme,
                                    "font-minus",
                                    ButtonVariant::Tonal,
                                    Some(Icon::Edit),
                                    format!("Font {}px -", self.settings.font_size),
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.font_size =
                                            this.settings.font_size.saturating_sub(1).max(10);
                                        this.persist_settings();
                                        this.refresh_theme_scale(cx);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "font-plus",
                                    ButtonVariant::Tonal,
                                    Some(Icon::Edit),
                                    format!("Font {}px +", self.settings.font_size),
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.font_size =
                                            (this.settings.font_size + 1).min(24);
                                        this.persist_settings();
                                        this.refresh_theme_scale(cx);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "zoom-minus",
                                    ButtonVariant::Outlined,
                                    Some(Icon::Search),
                                    format!("Zoom {}% -", self.settings.zoom_percent),
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, window, cx| {
                                        this.execute_action(AppAction::ZoomOut, window, cx);
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "zoom-plus",
                                    ButtonVariant::Outlined,
                                    Some(Icon::Search),
                                    format!("Zoom {}% +", self.settings.zoom_percent),
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, window, cx| {
                                        this.execute_action(AppAction::ZoomIn, window, cx);
                                    }),
                                ),
                            ),
                    );
            }
            PrefSection::Keybindings => {
                let conflicts =
                    keybinding_conflicts(&effective_keybindings(&self.settings.keybindings));
                panel = panel
                    .child(div().text_sm().text_color(theme.text_muted).child(
                        "Satu baris per aksi: slug = chord (mis. send_request = ctrl+enter). \
                             Chord kosong mematikan shortcut. Simpan untuk menerapkan.",
                    ))
                    .child(self.setting_field(
                        cx,
                        "keybindings",
                        "Keybindings",
                        &self.settings_ui.keybindings_text.clone(),
                        SettingField::Keybindings,
                    ));
                if !conflicts.is_empty() {
                    panel = panel.child(div().text_sm().text_color(theme.error).child(
                        SharedString::from(format!("Konflik chord: {}", conflicts.join(", "))),
                    ));
                }
                panel = panel.child(
                    components::button(
                        &theme,
                        "keybindings-reset",
                        ButtonVariant::Text,
                        Some(Icon::Refresh),
                        "Kembalikan keybinding bawaan",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.settings.keybindings.clear();
                            this.settings_ui.keybindings_text = keybindings_to_text(
                                &effective_keybindings(&this.settings.keybindings),
                            );
                            this.persist_settings();
                            cx.notify();
                        }),
                    ),
                );
            }
            PrefSection::Proxy => {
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
                                Shell::pick_path(false, "Pilih file PAC", cx, |this, path, cx| {
                                    this.settings_ui.proxy_pac_text = path;
                                    this.settings.proxy_mode = domain::models::ProxyMode::Pac;
                                    this.apply_settings_texts();
                                    cx.notify();
                                });
                            }),
                        ),
                    );
            }
            PrefSection::Certs => {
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
            }
            PrefSection::Ai => {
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
                                        this.overlays.settings_open = false;
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        ui::toggle_row(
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
            }
            PrefSection::Beta => {
                panel = panel
                    .child(
                        ui::toggle_row(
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
                        ui::toggle_row(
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
                        ui::toggle_row(
                            &theme,
                            "toggle-beta-apps",
                            "Collection Apps HTML/JS (beta)",
                            self.settings.beta_collection_apps,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings.beta_collection_apps =
                                    !this.settings.beta_collection_apps;
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    );
            }
            PrefSection::Cache => {
                let size = self
                    .container
                    .storage
                    .as_ref()
                    .map_or(0, nyawit_core::Storage::cache_size_bytes);
                panel =
                    panel
                        .child(div().text_sm().text_color(theme.text_muted).child(
                            SharedString::from(format!(
                                "Cache + exports: {:.1} KiB (collection/settings tidak disentuh)",
                                f64::from(u32::try_from(size).unwrap_or(u32::MAX)) / 1024.0
                            )),
                        ))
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
                        );
            }
            PrefSection::About => {
                panel = panel.child(self.render_about(cx));
            }
        }
        panel.child(
            components::button(
                &theme,
                "settings-save",
                ButtonVariant::Filled,
                Some(Icon::Save),
                "Simpan settings",
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.apply_settings_texts();
                    cx.notify();
                }),
            ),
        )
    }
}
