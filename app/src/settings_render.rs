//! Modul: `settings_render` (pecahan main.rs tahap 2, mekanis).

use crate::screen::Screen as _;
#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    /// Settings nested navigator: kedalaman 1 = daftar seksi,
    /// kedalaman 2 = isi seksi + tombol kembali ke daftar.
    pub(crate) fn render_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        if self.settings_ui.navigator.depth() == 1 {
            let mut panel = ui::settings_panel(&theme, self.settings.timeout_secs)
                .track_focus(&self.focus)
                .on_key_down(cx.listener(Self::on_settings_key));
            for (index, section) in PrefSection::all().into_iter().enumerate() {
                panel = panel.child(
                    components::menu_item(
                        &theme,
                        ("pref-section", index),
                        Some(Icon::Settings),
                        SettingsScreen { section }.identity().title,
                        false,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.settings_ui.go_section(section);
                            this.persist_session(cx);
                            cx.notify();
                        }),
                    ),
                );
            }
            return panel;
        }
        self.render_settings_section(cx)
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_settings_section(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let section = self.settings_ui.section();
        let panel = ui::settings_panel(&theme, self.settings.timeout_secs)
            .child(
                components::button(
                    &theme,
                    "settings-back",
                    ButtonVariant::Text,
                    Some(Icon::ChevronLeft),
                    format!(
                        "← Semua pengaturan · {}",
                        SettingsScreen { section }.identity().title
                    ),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings_ui.navigator.pop();
                        cx.notify();
                    }),
                ),
            )
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key));
        let panel = match section {
            PrefSection::General => self.settings_arm_general(panel, cx),
            PrefSection::Display => self.settings_arm_display(panel, cx),
            PrefSection::Keybindings => self.settings_arm_keybindings(panel, cx),
            PrefSection::Proxy => self.settings_arm_proxy(panel, cx),
            PrefSection::Certs => self.settings_arm_certs(panel, cx),
            PrefSection::Ai => self.settings_arm_ai(panel, cx),
            PrefSection::Beta => self.settings_arm_beta(panel, cx),
            PrefSection::Cache => self.settings_arm_cache(panel, cx),
            PrefSection::About => self.settings_arm_about(panel, cx),
        };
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
