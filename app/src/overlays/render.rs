//! Isi overlay melayang: menu environment, palette perintah,
//! notifikasi, changelog, menu overflow. Semuanya memakai
//! primitif pkg/ui (menu/dialog panel, menu item, empty
//! state) dan tipografi token.

#[allow(clippy::wildcard_imports)] // modul internal satu crate
use crate::*;

impl Shell {
    /// Menu dropdown pemilih environment (popover non-modal
    /// menempel ke tombol environment di tab bar).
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
            .gap_0()
            .min_h_0()
            .max_h(px((self.nav.viewport.1 - 220.).clamp(120., 400.)))
            .overflow_y_scroll()
            .pr_1()
            .child(
                components::menu_item(
                    &theme,
                    "env-none",
                    Some(Icon::Close),
                    "Tanpa environment",
                    self.settings.active_environment.is_none(),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.settings.active_environment = None;
                    this.overlays.close(Overlay::EnvMenu);
                    this.persist_settings();
                    this.refresh_environments(cx);
                    this.status_left = "Tanpa environment".into();
                    cx.notify();
                })),
            );
        if envs.is_empty() {
            list = list.child(components::empty_state_compact(
                &theme,
                Icon::Globe,
                "Belum ada environment",
                "Buat environment pertama di panel Env.",
            ));
        }
        for (index, env) in envs.iter().enumerate() {
            let name = env.name.clone();
            let active = self.settings.active_environment.as_deref() == Some(env.name.as_str());
            list = list.child(
                components::menu_item(
                    &theme,
                    ("env-menu", index),
                    Some(Icon::Globe),
                    format!("{}  ·  {} variabel", env.name, env.variables.len()),
                    active,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.active_environment = Some(name.clone());
                    this.overlays.close(Overlay::EnvMenu);
                    this.persist_settings();
                    this.refresh_environments(cx);
                    this.status_left = format!("Environment aktif: {name}").into();
                    cx.notify();
                })),
            );
        }
        components::menu_panel(&theme)
            .w(px(320f32.min(self.nav.viewport.0 - 32.).max(240.)))
            .min_w_0()
            .child(div().px_2().py_1().child(components::section_title(
                &theme,
                Icon::Globe,
                "Environment aktif",
            )))
            .child(list)
            .child(components::menu_separator(&theme))
            .child(
                components::menu_item(
                    &theme,
                    "env-manage",
                    Some(Icon::Settings),
                    "Kelola environment…",
                    false,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.overlays.close(Overlay::EnvMenu);
                    // go() menyinkronkan tab drawer ke Env.
                    this.navigate(SidebarSection::Environments, cx);
                })),
            )
    }

    /// Palette perintah (dialog modal): query + hasil yang
    /// mengikuti seleksi keyboard + petunjuk kaki.
    pub(crate) fn render_palette(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let all_items = self.palette_items(cx);
        // Satu lebih dari yang ditampilkan untuk indikator "+N".
        let mut items = search_palette(&all_items, &self.overlays.palette_query, 13);
        let has_more = items.len() > 12;
        items.truncate(12);
        let selected = self
            .overlays
            .palette_selected
            .min(items.len().saturating_sub(1));
        if !items.is_empty() {
            self.overlays.palette_scroll.scroll_to_item(selected);
        }
        let mut list = div()
            .id("palette-list")
            .flex()
            .flex_col()
            .gap_0()
            .min_h_0()
            .max_h(px((self.nav.viewport.1 - 260.).clamp(160., 520.)))
            .overflow_y_scroll()
            .track_scroll(&self.overlays.palette_scroll)
            .pr_1();
        if items.is_empty() {
            list = list.child(components::empty_state_compact(
                &theme,
                Icon::Search,
                "Tidak ada hasil",
                "Coba kata kunci lain, atau Esc untuk tutup.",
            ));
        }
        for (index, item) in items.into_iter().enumerate() {
            let item_clone = item.clone();
            list = list.child(
                components::menu_item(
                    &theme,
                    ("palette", index),
                    Some(Icon::Bolt),
                    format!("{}  ·  {}  ·  {}", item.title, item.category, item.subtitle),
                    index == selected,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.execute_palette_item(item_clone.clone(), window, cx);
                })),
            );
        }
        let query = &self.overlays.palette_query;
        let query_row = if query.is_empty() {
            div()
                .text_size(theme.text(typography::BODY_MEDIUM))
                .line_height(theme.line(typography::BODY_MEDIUM))
                .text_color(theme.on_surface_variant)
                .truncate()
                .child("Ketik perintah, koleksi, atau environment…")
        } else {
            div()
                .text_size(theme.text(typography::BODY_MEDIUM))
                .line_height(theme.line(typography::BODY_MEDIUM))
                .text_color(theme.on_surface)
                .truncate()
                .child(SharedString::from(format!("{query}▌")))
        };
        let width = 560f32.min(self.nav.viewport.0 - 32.).max(280.);
        let mut column = components::dialog_panel(&theme, width)
            .child(div().px_2().pt_2().child(components::section_title(
                &theme,
                Icon::Search,
                "Palette perintah",
            )))
            .child(div().px_3().py_1().child(query_row))
            .child(components::menu_separator(&theme))
            .child(list);
        if has_more {
            column = column.child(
                div()
                    .px_3()
                    .py_1()
                    .text_size(theme.text(typography::LABEL_SMALL))
                    .line_height(theme.line(typography::LABEL_SMALL))
                    .text_color(theme.on_surface_variant)
                    .child("Hasil lain tersedia — persempit kata kunci."),
            );
        }
        column.child(
            div()
                .px_3()
                .py_2()
                .text_size(theme.text(typography::LABEL_SMALL))
                .line_height(theme.line(typography::LABEL_SMALL))
                .text_color(theme.on_surface_variant)
                .child("↑↓ pilih · Enter jalankan · Esc tutup"),
        )
    }

    /// Panel notifikasi: severity + waktu per entri, keadaan
    /// kosong baku, tombol bersihkan hanya bila ada isi.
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
        if self.overlays.notifications.is_empty() {
            list = list.child(components::empty_state_compact(
                &theme,
                Icon::Star,
                "Belum ada notifikasi",
                "Pembaruan dan peristiwa penting muncul di sini.",
            ));
        }
        for note in self.overlays.notifications.iter().rev().take(30) {
            let (icon_kind, color) = match note.severity {
                NotificationSeverity::Info => (Icon::Info, theme.primary),
                NotificationSeverity::Warning => (Icon::Alert, theme.warning),
                NotificationSeverity::Error => (Icon::Alert, theme.error),
            };
            list = list.child(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded(px(theme.tokens().radius_card))
                    .bg(theme.surface_container)
                    .child(icon(icon_kind, icon_size::SMALL, color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(theme.text(typography::BODY_SMALL))
                                    .line_height(theme.line(typography::BODY_SMALL))
                                    .text_color(theme.on_surface)
                                    .child(SharedString::from(note.message.clone())),
                            )
                            .child(
                                div()
                                    .text_size(theme.text(typography::LABEL_SMALL))
                                    .line_height(theme.line(typography::LABEL_SMALL))
                                    .text_color(theme.on_surface_variant)
                                    .child(SharedString::from(note.at.clone())),
                            ),
                    ),
            );
        }
        let width = 380f32.min(self.nav.viewport.0 - 32.).max(260.);
        let mut column = components::dialog_panel(&theme, width)
            .child(div().px_2().pt_2().child(components::section_title(
                &theme,
                Icon::Star,
                "Notifikasi",
            )))
            .child(div().p_1().child(list));
        if !self.overlays.notifications.is_empty() {
            column = column.child(
                components::menu_item(
                    &theme,
                    "notifications-clear",
                    Some(Icon::Trash),
                    "Bersihkan notifikasi",
                    false,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.overlays.notifications.clear();
                    cx.notify();
                })),
            );
        }
        column
    }

    /// Changelog: judul versi bergaya heading, bukan markdown
    /// mentah; pemotongan dinyatakan terang-terangan.
    pub(crate) fn render_changelog(&self, _cx: &mut Context<Self>) -> gpui::Div {
        const SHOWN_LINES: usize = 300;
        let theme = self.theme;
        let changelog = include_str!("../../../CHANGELOG.md");
        let total_lines = changelog.lines().count();
        let mut list = div()
            .id("changelog-list")
            .flex()
            .flex_col()
            .gap_1()
            .min_h_0()
            .max_h(px((self.nav.viewport.1 - 220.).clamp(160., 560.)))
            .overflow_y_scroll()
            .pr_1();
        for line in changelog.lines().take(SHOWN_LINES) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let (text, style, color) = if let Some(heading) = trimmed.strip_prefix("## ") {
                (
                    heading.to_string(),
                    typography::TITLE_SMALL,
                    theme.on_surface,
                )
            } else if let Some(heading) = trimmed.strip_prefix("### ") {
                (heading.to_string(), typography::LABEL_LARGE, theme.primary)
            } else if let Some(heading) = trimmed.strip_prefix("# ") {
                (
                    heading.to_string(),
                    typography::TITLE_MEDIUM,
                    theme.on_surface,
                )
            } else if let Some(bullet) = trimmed.strip_prefix("- ") {
                (
                    format!("• {bullet}"),
                    typography::BODY_SMALL,
                    theme.on_surface,
                )
            } else {
                (
                    trimmed.to_string(),
                    typography::BODY_SMALL,
                    theme.on_surface_variant,
                )
            };
            list = list.child(
                div()
                    .text_size(theme.text(style))
                    .line_height(theme.line(style))
                    .text_color(color)
                    .child(SharedString::from(text)),
            );
        }
        if total_lines > SHOWN_LINES {
            list = list.child(
                div()
                    .pt_2()
                    .text_size(theme.text(typography::LABEL_SMALL))
                    .line_height(theme.line(typography::LABEL_SMALL))
                    .text_color(theme.on_surface_variant)
                    .child(SharedString::from(format!(
                        "Menampilkan {SHOWN_LINES} baris pertama dari {total_lines} — \
                         versi lengkap di CHANGELOG.md repositori."
                    ))),
            );
        }
        let width = 640f32.min(self.nav.viewport.0 - 32.).max(280.);
        components::dialog_panel(&theme, width)
            .child(div().px_2().pt_2().child(components::section_title(
                &theme,
                Icon::History,
                "Changelog",
            )))
            .child(div().p_2().child(list))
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
        components::menu_item(&self.theme, id, Some(icon_kind), label, selected).on_click(
            cx.listener(move |this, _, window, cx| {
                this.overlays.close(Overlay::Overflow);
                action(this, window, cx);
            }),
        )
    }

    /// Menu overflow tab bar (popover menempel ke tombol …).
    pub(crate) fn render_overflow_menu(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        components::menu_panel(&theme)
            .child(self.overflow_item(
                cx,
                "overflow-new-tab",
                Icon::Plus,
                "Tab baru",
                false,
                |this, window, cx| this.execute_action(AppAction::NewTab, window, cx),
            ))
            .child(self.overflow_item(
                cx,
                "overflow-save-all",
                Icon::Save,
                "Simpan semua tab",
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
                "overflow-notifications",
                Icon::Star,
                "Notifikasi",
                self.overlays.is_open(Overlay::Notifications),
                |this, _, cx| {
                    this.overlays.toggle(Overlay::Notifications);
                    cx.notify();
                },
            ))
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
                "Pengaturan",
                self.overlays.is_open(Overlay::Settings),
                |this, _, cx| {
                    this.overlays.toggle(Overlay::Settings);
                    cx.notify();
                },
            ))
            .child(self.overflow_item(
                cx,
                "overflow-about",
                Icon::Info,
                "Tentang",
                self.overlays.is_open(Overlay::About),
                |this, _, cx| {
                    this.overlays.toggle(Overlay::About);
                    cx.notify();
                },
            ))
    }
}
