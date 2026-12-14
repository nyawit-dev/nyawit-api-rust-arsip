//! Modul: `overlays_render` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    /// Menu dropdown pemilih environment (overlay, lihat
    /// `overlay`): tidak menggeser layout, klik luar/Esc tutup.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_env_menu(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let envs = self
            .container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let mut list = div()
            .id("env-menu-list")
            .flex()
            .flex_col()
            .gap_1()
            .min_h_0()
            .max_h(px((self.nav.viewport.1 - 220.).clamp(120., 400.)))
            .overflow_y_scroll()
            .pr_1()
            .child(
                components::navigation_drawer_item(
                    &theme,
                    "env-none",
                    Icon::Close,
                    "Tanpa environment",
                    self.settings.active_environment.is_none(),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.active_environment = None;
                        this.overlays.close(Overlay::EnvMenu);
                        this.persist_settings();
                        this.refresh_environments(cx);
                        this.status_left = "tanpa environment".into();
                        cx.notify();
                    }),
                ),
            );
        if envs.is_empty() {
            list = list.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .px_2()
                    .py_1()
                    .child("(belum ada environment)"),
            );
        }
        for (index, env) in envs.iter().enumerate() {
            let name = env.name.clone();
            let active = self.settings.active_environment.as_deref() == Some(env.name.as_str());
            list = list.child(
                components::navigation_drawer_item(
                    &theme,
                    format!("env-menu-{index}"),
                    if active { Icon::Check } else { Icon::Globe },
                    format!(
                        "{}  ·  {} variabel",
                        short_label(&env.name, 28),
                        env.variables.len()
                    ),
                    active,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.settings.active_environment = Some(name.clone());
                        this.overlays.close(Overlay::EnvMenu);
                        this.persist_settings();
                        this.refresh_environments(cx);
                        this.status_left = format!("environment aktif: {name}").into();
                        cx.notify();
                    }),
                ),
            );
        }
        components::menu_panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w(px(320f32.min(self.nav.viewport.0 - 32.).max(240.)))
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Globe,
                "Environment aktif",
            ))
            .child(list)
            .child(
                components::button(
                    &theme,
                    "env-manage",
                    ButtonVariant::Text,
                    Some(Icon::Settings),
                    "Kelola environment…",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.overlays.close(Overlay::EnvMenu);
                        this.nav.go(SidebarSection::Environments);
                        if this.sidebar_collapsed() {
                            if this.nav.viewport.0 < 1100. {
                                this.overlays.open(Overlay::Panel);
                            } else {
                                this.nav.sidebar_pref = Some(false);
                            }
                        }
                        cx.notify();
                    }),
                ),
            )
    }
    /// Menu dropdown pemilih style tema + palet warna aksen (overlay).
    pub(crate) fn render_style_menu(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut list = div().id("style-menu-list").flex().flex_col().gap_1();
        for (index, id) in StyleId::ALL.into_iter().enumerate() {
            let active = theme.style_id == id;
            let preview = Theme::for_style(id);
            let swatches = div()
                .flex()
                .items_center()
                .gap_1()
                .child(div().size(px(10.)).rounded_full().bg(preview.bg))
                .child(
                    div()
                        .size(px(10.))
                        .rounded_full()
                        .bg(preview.surface_container),
                )
                .child(div().size(px(10.)).rounded_full().bg(preview.primary))
                .child(div().size(px(10.)).rounded_full().bg(preview.secondary));
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div().flex_1().min_w_0().child(
                            components::navigation_drawer_item(
                                &theme,
                                format!("style-menu-{index}"),
                                if active { Icon::Check } else { Icon::Palette },
                                format!(
                                    "{}  ·  {}",
                                    id.label(),
                                    short_label(id.description(), 34)
                                ),
                                active,
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.apply_style(id, cx);
                                }),
                            ),
                        ),
                    )
                    .child(swatches),
            );
        }
        let mut accents = div().flex().flex_wrap().gap_1().child(
            components::filter_chip(
                &theme,
                "accent-menu-default",
                "Bawaan",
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
            accents = accents.child(
                components::filter_chip(
                    &theme,
                    format!("accent-menu-{index}"),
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
        components::menu_panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w(px(390f32.min(self.nav.viewport.0 - 32.).max(260.)))
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Palette,
                "Style & Palet warna",
            ))
            .child(list)
            .child(components::menu_separator(&theme))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_muted)
                    .child("Palet aksen"),
            )
            .child(accents)
    }
    pub(crate) fn render_palette(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let items = search_palette(&self.palette_items(cx), &self.overlays.palette_query, 12);
        let selected = self
            .overlays
            .palette_selected
            .min(items.len().saturating_sub(1));
        let mut list = div()
            .id("palette-list")
            .flex()
            .flex_col()
            .gap_1()
            .min_h_0()
            .max_h(px((self.nav.viewport.1 - 220.).clamp(160., 520.)))
            .overflow_y_scroll()
            .pr_1();
        let column = components::menu_panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w(px(560f32.min(self.nav.viewport.0 - 32.).max(280.)))
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Search,
                "Command palette",
            ))
            .child(
                div()
                    .text_size(px(f32::from(self.settings.font_size)))
                    .text_color(theme.on_surface)
                    .truncate()
                    .child(SharedString::from(format!(
                        "> {}▌",
                        self.overlays.palette_query
                    ))),
            );
        if items.is_empty() {
            list = list.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("(tidak ada hasil — Esc untuk tutup)"),
            );
        }
        for (index, item) in items.into_iter().enumerate() {
            let item_clone = item.clone();
            list = list.child(
                components::navigation_drawer_item(
                    &theme,
                    format!("palette-{index}"),
                    Icon::Bolt,
                    format!("{}  ·  {}  ·  {}", item.title, item.category, item.subtitle),
                    index == selected,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.execute_palette_item(item_clone.clone(), window, cx);
                    }),
                ),
            );
        }
        column.child(list)
    }
    pub(crate) fn render_onboarding(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        components::menu_panel(&theme)
            .flex()
            .flex_col()
            .gap_3()
            .w(px(520f32.min(self.nav.viewport.0 - 32.).max(280.)))
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Bolt,
                "Selamat datang di Nyawit API",
            ))
            .child(div().text_sm().text_color(theme.text).child(
                "1. Buat/import collection di sidebar (Ctrl+O import, Ctrl+F cari).\n\
                         2. Ctrl+Enter kirim request, Ctrl+S simpan, Ctrl+T tab baru.\n\
                         3. Ctrl+K command palette: aksi, request, collection, settings.\n\
                         4. Mock server dari examples collection/OpenAPI di rail Mock.\n\
                         5. Preferences Ctrl+, : style tema, keybinding, proxy, certs, beta.",
            ))
            .child(
                components::button(
                    &theme,
                    "onboarding-done",
                    ButtonVariant::Filled,
                    Some(Icon::Check),
                    "Mulai",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.onboarding_done = true;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
    }
    pub(crate) fn render_terminal(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut output = div()
            .id("terminal-output")
            .flex()
            .flex_col()
            .gap_1()
            .min_h_0()
            .max_h(px((self.nav.viewport.1 * 0.32).clamp(80., 260.)))
            .overflow_y_scroll()
            .pr_1();
        for line in self.overlays.terminal_output.iter().rev().take(60).rev() {
            output = output.child(
                div()
                    .font_family(theme.tokens().label_font())
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(line.clone())),
            );
        }
        let column = components::menu_panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key))
            .child(components::section_title(
                &theme,
                Icon::Terminal,
                "Terminal",
            ))
            .child(output);
        column
            .child(self.setting_field(
                cx,
                "terminal-input",
                "Perintah shell (Enter untuk jalan)",
                &self.overlays.terminal_input.clone(),
                SettingField::TerminalInput,
            ))
            .child(
                components::button(
                    &theme,
                    "terminal-run",
                    ButtonVariant::Tonal,
                    Some(Icon::Play),
                    "Jalankan",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.run_terminal(cx)),
                ),
            )
    }
    pub(crate) fn render_notifications(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut list = div()
            .id("notifications-list")
            .flex()
            .flex_col()
            .gap_1()
            .min_h_0()
            .max_h(px((self.nav.viewport.1 - 240.).clamp(120., 420.)))
            .overflow_y_scroll()
            .pr_1();
        let column = components::menu_panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w(px(380f32.min(self.nav.viewport.0 - 32.).max(260.)))
            .min_w_0()
            .child(components::section_title(&theme, Icon::Star, "Notifikasi"));
        if self.overlays.notifications.is_empty() {
            list = list.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("(belum ada notifikasi)"),
            );
        }
        for note in self.overlays.notifications.iter().rev().take(30) {
            list = list.child(
                div()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(note.clone())),
            );
        }
        column.child(list).child(
            components::button(
                &theme,
                "notifications-clear",
                ButtonVariant::Text,
                Some(Icon::Trash),
                "Bersihkan",
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.overlays.notifications.clear();
                    cx.notify();
                }),
            ),
        )
    }
    pub(crate) fn render_changelog(&self, _cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let changelog = include_str!("../../CHANGELOG.md");
        let mut list = div()
            .id("changelog-list")
            .flex()
            .flex_col()
            .gap_1()
            .min_h_0()
            .max_h(px((self.nav.viewport.1 - 200.).clamp(160., 560.)))
            .overflow_y_scroll()
            .pr_1();
        let column = components::menu_panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w(px(640f32.min(self.nav.viewport.0 - 32.).max(280.)))
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::History,
                "Changelog",
            ));
        for line in changelog.lines().take(120) {
            if line.trim().is_empty() {
                continue;
            }
            list = list.child(
                div()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(line.to_string())),
            );
        }
        column.child(list)
    }

    /// Satu baris menu overflow: tutup menu lalu jalankan aksi.
    fn overflow_item(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        icon_kind: Icon,
        label: impl Into<SharedString>,
        selected: bool,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        components::menu_item(&self.theme, id, Some(icon_kind), label, selected).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                this.overlays.close(Overlay::Overflow);
                action(this, window, cx);
            }),
        )
    }

    /// Menu overflow top bar (primitif menu pkg/ui).
    pub(crate) fn render_overflow_menu(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        components::menu_panel(&theme)
            .child(self.overflow_item(
                cx,
                "overflow-save-all",
                Icon::Save,
                "Save all",
                false,
                |this, _, cx| this.save_all_tabs(cx),
            ))
            .child(self.overflow_item(
                cx,
                "overflow-reopen",
                Icon::History,
                "Buka tab tertutup",
                false,
                |this, _, cx| this.reopen_closed_tab(cx),
            ))
            .child(components::menu_separator(&theme))
            .child(self.overflow_item(
                cx,
                "overflow-style",
                Icon::Palette,
                format!("Style: {} ▾", theme.style_id.label()),
                self.overlays.is_open(Overlay::StyleMenu),
                |this, _, cx| {
                    this.overlays.open(Overlay::StyleMenu);
                    cx.notify();
                },
            ))
            .child(self.overflow_item(
                cx,
                "overflow-terminal",
                Icon::Terminal,
                "Terminal",
                self.overlays.is_open(Overlay::Terminal),
                |this, window, cx| {
                    this.execute_action(AppAction::Terminal, window, cx);
                },
            ))
            .child(self.overflow_item(
                cx,
                "overflow-notifications",
                Icon::Star,
                format!("Notifikasi ({})", self.overlays.notifications.len()),
                self.overlays.is_open(Overlay::Notifications),
                |this, _, cx| {
                    this.overlays.toggle(Overlay::Notifications);
                    cx.notify();
                },
            ))
            .child(components::menu_separator(&theme))
            .child(self.overflow_item(
                cx,
                "overflow-open-data",
                Icon::FolderOpen,
                "Buka folder data",
                false,
                |this, window, cx| {
                    this.execute_action(AppAction::OpenDataFolder, window, cx);
                },
            ))
            .child(self.overflow_item(
                cx,
                "overflow-open-exports",
                Icon::FolderOpen,
                "Buka folder exports",
                false,
                |this, window, cx| {
                    this.execute_action(AppAction::OpenExportsFolder, window, cx);
                },
            ))
            .child(components::menu_separator(&theme))
            .child(self.overflow_item(
                cx,
                "overflow-settings",
                Icon::Settings,
                "Settings",
                self.overlays.is_open(Overlay::Settings),
                |this, _, cx| {
                    this.overlays.toggle(Overlay::Settings);
                    cx.notify();
                },
            ))
    }
}
