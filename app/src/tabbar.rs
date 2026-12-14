//! Modul: `tabbar` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_tab_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let compact = self.compact();
        // Strip tab: scroll horizontal, tab tidak menyusut;
        // tombol aksi di kanan selalu terlihat (flex_none).
        let mut tabs = div()
            .id("tab-strip")
            .flex()
            .gap_1()
            .items_center()
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .pb_1();
        for (index, tab) in self.workbench.tabs.items.iter().enumerate() {
            let (title, dirty) = {
                let editor = tab.editor.read(cx);
                (editor.title(), editor.is_dirty())
            };
            tabs = tabs.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .child(
                        ui::request_tab(
                            &theme,
                            ("tab", index),
                            &title,
                            index == self.workbench.tabs.active,
                            dirty,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.workbench.tabs.active = index;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            ("tab-close", index),
                            Icon::Close,
                            "Tutup tab (Ctrl+W)",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| this.close_tab(index, cx)),
                        ),
                    ),
            );
        }
        tabs = tabs.child(
            components::icon_button_tooltip(&theme, "tab-new", Icon::Plus, "Tab baru (Ctrl+T)")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.add_tab(cx);
                        this.workbench.tabs.active = this.workbench.tabs.items.len() - 1;
                        cx.notify();
                    }),
                ),
        );
        let env_label = match &self.settings.active_environment {
            Some(name) => format!("Env: {} ▾", short_label(name, 16)),
            None => "Env: — ▾".to_string(),
        };
        let mut actions = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .child(
                components::button(
                    &theme,
                    "env-selector",
                    if self.overlays.env_menu_open {
                        ButtonVariant::Tonal
                    } else {
                        ButtonVariant::Outlined
                    },
                    Some(Icon::Globe),
                    env_label,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.overlays.env_menu_open = !this.overlays.env_menu_open;
                        this.overlays.style_menu_open = false;
                        cx.notify();
                    }),
                ),
            )
            .child(
                components::button(
                    &theme,
                    "style-selector",
                    if self.overlays.style_menu_open {
                        ButtonVariant::Tonal
                    } else {
                        ButtonVariant::Outlined
                    },
                    Some(Icon::Palette),
                    if compact {
                        "▾".to_string()
                    } else {
                        format!("{} ▾", theme.style_id.label())
                    },
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.overlays.style_menu_open = !this.overlays.style_menu_open;
                        this.overlays.env_menu_open = false;
                        cx.notify();
                    }),
                ),
            );
        if compact {
            // Sempit: aksi sekunder icon-only + tooltip.
            actions = actions
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "save-all",
                        Icon::Save,
                        "Simpan semua tab",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.save_all_tabs(cx)),
                    ),
                )
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "reopen-closed",
                        Icon::History,
                        "Buka tab tertutup",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.reopen_closed_tab(cx)),
                    ),
                )
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "palette-open",
                        Icon::Search,
                        "Command palette (Ctrl+K)",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| this.open_palette(window, cx)),
                    ),
                )
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "terminal-toggle",
                        Icon::Terminal,
                        "Terminal",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.execute_action(AppAction::Terminal, window, cx);
                        }),
                    ),
                )
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "notifications-toggle",
                        Icon::Star,
                        format!("Notifikasi ({})", self.overlays.notifications.len()),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.overlays.notifications_open = !this.overlays.notifications_open;
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "settings-toggle",
                        Icon::Settings,
                        "Settings (Ctrl+,)",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.overlays.settings_open = !this.overlays.settings_open;
                            cx.notify();
                        }),
                    ),
                );
        } else {
            actions = actions
                .child(
                    components::button(
                        &theme,
                        "save-all",
                        ButtonVariant::Tonal,
                        Some(Icon::Save),
                        "Save all",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.save_all_tabs(cx)),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "reopen-closed",
                        ButtonVariant::Text,
                        Some(Icon::History),
                        "Buka tab tertutup",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.reopen_closed_tab(cx)),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "palette-open",
                        ButtonVariant::Outlined,
                        Some(Icon::Search),
                        "Ctrl+K",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| this.open_palette(window, cx)),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "terminal-toggle",
                        ButtonVariant::Text,
                        Some(Icon::Terminal),
                        "Terminal",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.execute_action(AppAction::Terminal, window, cx);
                        }),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "notifications-toggle",
                        ButtonVariant::Text,
                        Some(Icon::Star),
                        format!("Notifikasi ({})", self.overlays.notifications.len()),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.overlays.notifications_open = !this.overlays.notifications_open;
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "settings-toggle",
                        ButtonVariant::Outlined,
                        Some(Icon::Settings),
                        "Settings",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.overlays.settings_open = !this.overlays.settings_open;
                            cx.notify();
                        }),
                    ),
                );
        }
        div()
            .flex()
            .gap_2()
            .items_center()
            .w_full()
            .min_w_0()
            .flex_none()
            .child(tabs)
            .child(actions)
    }
    pub(crate) fn setting_field(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: SettingField,
    ) -> gpui::Div {
        let theme = self.theme;
        let mut spec = TextField::new(label, value, self.settings_ui.active_setting == Some(field));
        spec.leading = Some(match field {
            SettingField::ProxyUrl
            | SettingField::ProxyBypass
            | SettingField::ProxyPac
            | SettingField::SpecSource => Icon::Globe,
            SettingField::DotEnv => Icon::Code,
            SettingField::CustomCa | SettingField::ClientCerts => Icon::Key,
            SettingField::GlobalVars | SettingField::PromptVars | SettingField::Keybindings => {
                Icon::Code
            }
            SettingField::AiEndpoint
            | SettingField::AiModel
            | SettingField::AiApiKey
            | SettingField::AiChat => Icon::Bolt,
            SettingField::WorkspaceName
            | SettingField::WorkspaceDocs
            | SettingField::WorkspaceVars => Icon::Layers,
            SettingField::TerminalInput => Icon::Terminal,
        });
        div().w_full().min_w_0().child(
            components::outlined_text_field(&theme, id, &spec).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.settings_ui.active_setting = Some(field);
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
        )
    }
}
