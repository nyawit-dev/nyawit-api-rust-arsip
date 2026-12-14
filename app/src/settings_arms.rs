//! Modul: `settings_arms` (isi seksi Settings, pecahan tahap 6).

#[allow(clippy::wildcard_imports)]
use crate::*;

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn settings_arm_general(
        &self,
        mut panel: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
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
                                this.settings.auto_save_delay_secs =
                                    this.settings.auto_save_delay_secs.saturating_sub(10).max(5);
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
                        this.settings.notifications_enabled = !this.settings.notifications_enabled;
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
                                this.overlays.toggle(Overlay::Changelog);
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
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.text_muted)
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
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.refresh_monitor();
                                cx.notify();
                            }),
                        ),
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
                "Bawaan style",
                self.settings.accent_palette.is_none(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.apply_accent_palette(None, cx)),
            ),
        );
        for (index, preset) in ::ui::ACCENT_PRESETS.iter().enumerate() {
            let active = self
                .settings
                .accent_palette
                .as_deref()
                .is_some_and(|spec| spec.eq_ignore_ascii_case(preset.slug));
            let slug = preset.slug.to_string();
            accent_chips = accent_chips.child(
                components::filter_chip(
                    &theme,
                    ("accent-chip", index),
                    preset.label,
                    active,
                )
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
                "Style tema",
            ))
            .child(style_chips)
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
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
                                this.settings.font_size = (this.settings.font_size + 1).min(24);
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
            panel = panel.child(
                div()
                    .text_sm()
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
                "Kembalikan keybinding bawaan",
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.settings.keybindings.clear();
                    this.settings_ui.keybindings_text =
                        keybindings_to_text(&effective_keybindings(&this.settings.keybindings));
                    this.persist_settings();
                    cx.notify();
                }),
            ),
        );
        panel
    }
}
