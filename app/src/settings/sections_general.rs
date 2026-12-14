//! Isi seksi Pengaturan: Umum, Tampilan, Pintasan.

#[allow(clippy::wildcard_imports)]
use crate::*;

impl Shell {
    /// Baris label + stepper ringkas pkg/ui (pengganti pasangan
    /// tombol -/+ selebar penuh).
    fn stepper_row(&self, label: &str, stepper: gpui::Div) -> gpui::Div {
        let theme = self.theme;
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .w_full()
            .min_w_0()
            .px_3()
            .py_1()
            .rounded(px(theme.tokens().radius_card))
            .bg(theme.surface_container)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(theme.text(typography::BODY_MEDIUM))
                    .line_height(theme.line(typography::BODY_MEDIUM))
                    .text_color(theme.on_surface)
                    .child(SharedString::from(label.to_string())),
            )
            .child(stepper)
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn settings_arm_general(
        &self,
        mut panel: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        panel = panel
            .child(self.stepper_row(
                "Timeout request",
                components::stepper_with_state(
                    &theme,
                    "timeout-stepper",
                    format!("{} dtk", self.settings.timeout_secs),
                    self.settings.timeout_secs <= 1,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.settings.timeout_secs =
                            this.settings.timeout_secs.saturating_sub(5).max(1);
                        this.persist_settings();
                        cx.notify();
                    }),
                    cx.listener(|this, _, _, cx| {
                        this.settings.timeout_secs += 5;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
            .child(
                widgets::toggle_row(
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
                widgets::toggle_row(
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
                widgets::toggle_row(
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
                widgets::toggle_row(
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
            .child(self.stepper_row(
                "Jeda auto-save",
                components::stepper_with_state(
                    &theme,
                    "autosave-stepper",
                    format!("{} dtk", self.settings.auto_save_delay_secs),
                    self.settings.auto_save_delay_secs <= 5,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.settings.auto_save_delay_secs =
                            this.settings.auto_save_delay_secs.saturating_sub(10).max(5);
                        this.persist_settings();
                        cx.notify();
                    }),
                    cx.listener(|this, _, _, cx| {
                        this.settings.auto_save_delay_secs += 10;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            ))
            .child(
                widgets::toggle_row(
                    &theme,
                    "toggle-notifications",
                    "Notifikasi dalam aplikasi",
                    self.settings.notifications_enabled,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.notifications_enabled = !this.settings.notifications_enabled;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(
                widgets::toggle_row(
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
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.check_updates(cx);
                            cx.notify();
                        })),
                    )
                    .child(
                        components::button(
                            &theme,
                            "show-changelog",
                            ButtonVariant::Text,
                            Some(Icon::History),
                            "Changelog",
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.overlays.toggle(Overlay::Changelog);
                            cx.notify();
                        })),
                    ),
            )
            .child(
                components::button(
                    &theme,
                    "script-mode",
                    ButtonVariant::Outlined,
                    Some(Icon::Code),
                    format!(
                        "Mode script: {} (klik untuk ganti)",
                        self.settings.script_mode.label()
                    ),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.settings.script_mode = this.settings.script_mode.next();
                    this.persist_settings();
                    cx.notify();
                })),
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
                    .child(
                        div()
                            .text_size(theme.text(typography::BODY_SMALL))
                            .line_height(theme.line(typography::BODY_SMALL))
                            .text_color(theme.on_surface_variant)
                            .child(SharedString::from(format!(
                                "Monitor proses: {}",
                                self.devtools.monitor_text
                            ))),
                    )
                    .child(
                        components::button(
                            &theme,
                            "monitor-refresh",
                            ButtonVariant::Text,
                            Some(Icon::Refresh),
                            "Segarkan",
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_monitor();
                            cx.notify();
                        })),
                    ),
            );
        panel
    }
    #[allow(clippy::too_many_lines)]
    pub(crate) fn settings_arm_display(
        &self,
        mut panel: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let mut style_chips = div().flex().flex_wrap().gap_2();
        for (index, id) in StyleId::ALL.into_iter().enumerate() {
            let preview = Theme::for_style(id);
            style_chips = style_chips.child(
                components::filter_chip(
                    &theme,
                    ("style-chip", index),
                    id.label(),
                    theme.style_id == id,
                )
                .child(div().size(px(10.)).rounded_full().bg(preview.bg))
                .child(div().size(px(10.)).rounded_full().bg(preview.primary))
                .child(div().size(px(10.)).rounded_full().bg(preview.secondary))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| this.apply_style(id, cx)),
                ),
            );
        }
        let mut accent_chips = div().flex().flex_wrap().gap_2().child(
            components::filter_chip(
                &theme,
                "accent-chip-default",
                "Bawaan gaya",
                self.settings.accent_palette.is_none(),
            )
            .on_click(cx.listener(|this, _, _, cx| this.apply_accent_palette(None, cx))),
        );
        for (index, preset) in ::ui::ACCENT_PRESETS.iter().enumerate() {
            let active = self
                .settings
                .accent_palette
                .as_deref()
                .is_some_and(|spec| spec.eq_ignore_ascii_case(preset.slug));
            let slug = preset.slug.to_string();
            accent_chips = accent_chips.child(
                components::filter_chip(&theme, ("accent-chip", index), preset.label, active)
                    .child(
                        div()
                            .size(px(10.))
                            .rounded_full()
                            .bg(gpui::rgb(preset.color)),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.apply_accent_palette(Some(slug.clone()), cx);
                        }),
                    ),
            );
        }
        panel = panel
            .child(components::section_title(
                &theme,
                Icon::Palette,
                "Gaya tema",
            ))
            .child(style_chips)
            .child(
                div()
                    .text_size(theme.text(typography::BODY_SMALL))
                    .line_height(theme.line(typography::BODY_SMALL))
                    .text_color(theme.on_surface_variant)
                    .child("Palet warna aksen"),
            )
            .child(accent_chips)
            .child(
                div()
                    .font_family(theme.tokens().label_font())
                    .text_size(theme.text(typography::BODY_SMALL))
                    .text_color(theme.on_surface_variant)
                    .child(SharedString::from(theme.style_id.description())),
            )
            .child(self.stepper_row(
                "Ukuran font",
                components::stepper_with_state(
                    &theme,
                    "font-stepper",
                    format!("{} px", self.settings.font_size),
                    self.settings.font_size <= 10,
                    self.settings.font_size >= 24,
                    cx.listener(|this, _, _, cx| {
                        this.settings.font_size = this.settings.font_size.saturating_sub(1).max(10);
                        this.persist_settings();
                        this.refresh_theme_scale(cx);
                        cx.notify();
                    }),
                    cx.listener(|this, _, _, cx| {
                        this.settings.font_size = (this.settings.font_size + 1).min(24);
                        this.persist_settings();
                        this.refresh_theme_scale(cx);
                        cx.notify();
                    }),
                ),
            ))
            .child(self.stepper_row(
                "Zoom antarmuka",
                components::stepper_with_state(
                    &theme,
                    "zoom-stepper",
                    format!("{}%", self.settings.zoom_percent),
                    self.settings.zoom_percent <= 50,
                    self.settings.zoom_percent >= 200,
                    cx.listener(|this, _, window, cx| {
                        this.execute_action(AppAction::ZoomOut, window, cx);
                    }),
                    cx.listener(|this, _, window, cx| {
                        this.execute_action(AppAction::ZoomIn, window, cx);
                    }),
                ),
            ));
        panel
    }
    #[allow(clippy::too_many_lines)]
    pub(crate) fn settings_arm_keybindings(
        &self,
        mut panel: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        let conflicts = keybinding_conflicts(&effective_keybindings(&self.settings.keybindings));
        panel = panel
            .child(
                div()
                    .text_size(theme.text(typography::BODY_SMALL))
                    .line_height(theme.line(typography::BODY_SMALL))
                    .text_color(theme.on_surface_variant)
                    .child(
                        "Satu baris per aksi: slug = chord (mis. send_request = ctrl+enter). \
                         Chord kosong mematikan pintasan. Simpan untuk menerapkan.",
                    ),
            )
            .child(self.setting_field(
                cx,
                "keybindings",
                "Pintasan keyboard",
                &self.settings_ui.keybindings_text.clone(),
                SettingField::Keybindings,
            ));
        if !conflicts.is_empty() {
            panel = panel.child(
                div()
                    .text_size(theme.text(typography::BODY_SMALL))
                    .line_height(theme.line(typography::BODY_SMALL))
                    .text_color(theme.error)
                    .child(SharedString::from(format!(
                        "Konflik chord: {}",
                        conflicts.join(", ")
                    ))),
            );
        }
        panel = panel.child(
            components::button(
                &theme,
                "keybindings-reset",
                ButtonVariant::Text,
                Some(Icon::Refresh),
                "Kembalikan pintasan bawaan",
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.settings.keybindings.clear();
                this.settings_ui.keybindings_text =
                    keybindings_to_text(&effective_keybindings(&this.settings.keybindings));
                this.persist_settings();
                cx.notify();
            })),
        );
        panel
    }
}
