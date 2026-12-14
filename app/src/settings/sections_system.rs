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
                        "Mode proxy: {} (klik untuk ganti)",
                        self.settings.proxy_mode.label()
                    ),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.settings.proxy_mode = this.settings.proxy_mode.next();
                    this.persist_settings();
                    cx.notify();
                })),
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
                "Sumber PAC (path file .pac / URL http://…)",
                &self.settings_ui.proxy_pac_text.clone(),
                SettingField::ProxyPac,
            ))
            .child(
                components::button(
                    &theme,
                    "proxy-pac-pick",
                    ButtonVariant::Text,
                    Some(Icon::FolderOpen),
                    "Pilih file .pac…",
                )
                .on_click(cx.listener(|_this, _, _, cx| {
                    Shell::pick_path(true, false, "Pilih file PAC", cx, |this, path, cx| {
                        this.settings_ui.proxy_pac_text = path;
                        this.settings.proxy_mode = domain::models::ProxyMode::Pac;
                        this.apply_settings_texts();
                        cx.notify();
                    });
                })),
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
                    "Pilih file CA…",
                )
                .on_click(cx.listener(|_this, _, _, cx| Shell::pick_cert_file(true, cx))),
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
                    "Pilih sertifikat klien…",
                )
                .on_click(cx.listener(|_this, _, _, cx| Shell::pick_cert_file(false, cx))),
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
                    .text_size(theme.text(typography::BODY_SMALL))
                    .line_height(theme.line(typography::BODY_SMALL))
                    .text_color(theme.on_surface_variant)
                    .child(SharedString::from(format!(
                        "Cache + exports: {:.1} KiB (koleksi/pengaturan tidak disentuh)",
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
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_action(AppAction::OpenDataFolder, window, cx);
                        })),
                    )
                    .child(
                        components::button(
                            &theme,
                            "cache-open-exports",
                            ButtonVariant::Outlined,
                            Some(Icon::FolderOpen),
                            "Buka folder exports",
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_action(AppAction::OpenExportsFolder, window, cx);
                        })),
                    )
                    .child(
                        components::button(
                            &theme,
                            "cache-clear",
                            ButtonVariant::Outlined,
                            Some(Icon::Trash),
                            "Bersihkan cache + exports",
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let result = this
                                .container
                                .storage
                                .as_ref()
                                .map(nyawit_core::Storage::clear_cache);
                            this.status_left = match result {
                                Some(Ok(bytes)) => {
                                    format!("Cache dibersihkan ({bytes} byte bebas)").into()
                                }
                                Some(Err(error)) => {
                                    format!("Bersihkan cache gagal: {error}").into()
                                }
                                None => "Penyimpanan tidak tersedia".into(),
                            };
                            cx.notify();
                        })),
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
        panel = panel.child(self.render_about_inline(cx));
        panel
    }
}
