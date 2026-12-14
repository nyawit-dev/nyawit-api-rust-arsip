//! Modul: `tabbar` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;
use ::ui::Component as _;

impl Shell {
    pub(crate) fn render_tab_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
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
        div()
            .flex()
            .gap_2()
            .items_center()
            .w_full()
            .min_w_0()
            .flex_none()
            .child(tabs)
            .child(self.render_top_actions(cx))
    }

    /// Aksi top bar ramping: Env + palette + overflow saja.
    /// Save all/reopen/terminal/notifikasi/style/settings ada
    /// di menu overflow (dan rail Settings).
    pub(crate) fn render_top_actions(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let env_label = match &self.settings.active_environment {
            Some(name) => format!("Env: {} ▾", short_label(name, 16)),
            None => "Env: — ▾".to_string(),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .child(
                components::button(
                    &theme,
                    "env-selector",
                    if self.overlays.is_open(Overlay::EnvMenu) {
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
                        this.overlays.toggle(Overlay::EnvMenu);
                        this.overlays.close(Overlay::StyleMenu);
                        this.overlays.close(Overlay::Overflow);
                        cx.notify();
                    }),
                ),
            )
            .child(
                components::button(
                    &theme,
                    "palette-open",
                    ButtonVariant::Outlined,
                    Some(Icon::Search),
                    if self.compact() {
                        "Ctrl+K"
                    } else {
                        "Palette · Ctrl+K"
                    },
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.open_palette(window, cx)),
                ),
            )
            .child(
                components::icon_button_tooltip(
                    &theme,
                    "overflow-open",
                    Icon::More,
                    "Menu lainnya",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.overlays.toggle(Overlay::Overflow);
                        this.overlays.close(Overlay::EnvMenu);
                        this.overlays.close(Overlay::StyleMenu);
                        cx.notify();
                    }),
                ),
            )
    }

    /// Header halaman non-workbench (pengganti tab bar, D4):
    /// ikon+judul screen dari identity + aksi top bar.
    pub(crate) fn render_page_header(&self, route: Route, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let identity = page_screen(route).identity();
        div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .min_w_0()
            .flex_none()
            .child(icon(identity.icon, icon_size::LARGE, theme.primary))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_lg()
                    .text_color(theme.on_surface)
                    .child(identity.title),
            )
            .child(self.render_top_actions(cx))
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
        let leading = match field {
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
        };
        div().w_full().min_w_0().child(
            ::ui::Field::new(
                id,
                label,
                value,
                self.settings_ui.active_setting == Some(field),
            )
            .leading(leading)
            .render(&theme)
            .on_mouse_down(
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
