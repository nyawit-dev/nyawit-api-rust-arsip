//! Sheet Pengaturan: nested navigator (daftar seksi -> isi
//! seksi) dengan header dan footer Simpan yang sticky —
//! hanya isi tengah yang scroll.

#[allow(clippy::wildcard_imports)] // modul internal satu crate
use crate::*;

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let width = 680f32.min(self.nav.viewport.0 - 32.).max(300.);
        let in_section = self.settings_ui.navigator.depth() > 1;
        let section = self.settings_ui.section();
        let identity = SettingsScreen { section }.identity();

        // Header sticky: kembali (bila di seksi) + judul + tutup.
        let mut header = div()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .pt_2()
            .flex_none();
        if in_section {
            header = header.child(
                components::icon_button_tooltip(
                    &theme,
                    "settings-back",
                    Icon::ChevronLeft,
                    "Semua pengaturan",
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.settings_ui.navigator.pop();
                    cx.notify();
                })),
            );
        }
        header = header
            .child(div().flex_1().min_w_0().child(components::section_title(
                &theme,
                if in_section {
                    identity.icon
                } else {
                    Icon::Settings
                },
                if in_section {
                    identity.title
                } else {
                    "Pengaturan"
                },
            )))
            .child(
                components::icon_button_tooltip(
                    &theme,
                    "settings-close",
                    Icon::Close,
                    "Tutup pengaturan",
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.overlays.close(Overlay::Settings);
                    cx.notify();
                })),
            );

        // Isi scroll: daftar seksi atau arm seksi aktif.
        let content = if in_section {
            let panel = div().flex().flex_col().gap_2().w_full().min_w_0();
            match section {
                PrefSection::General => self.settings_arm_general(panel, cx),
                PrefSection::Display => self.settings_arm_display(panel, cx),
                PrefSection::Keybindings => self.settings_arm_keybindings(panel, cx),
                PrefSection::Proxy => self.settings_arm_proxy(panel, cx),
                PrefSection::Certs => self.settings_arm_certs(panel, cx),
                PrefSection::Cache => self.settings_arm_cache(panel, cx),
                PrefSection::About => self.settings_arm_about(panel, cx),
            }
        } else {
            let mut list = div().flex().flex_col().gap_0().w_full().min_w_0();
            for (index, candidate) in PrefSection::all().into_iter().enumerate() {
                list = list.child(
                    components::menu_item(
                        &theme,
                        ("pref-section", index),
                        Some(candidate.icon()),
                        candidate.label(),
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings_ui.go_section(candidate);
                        this.persist_session(cx);
                        cx.notify();
                    })),
                );
            }
            list
        };

        let mut sheet = components::dialog_panel(&theme, width)
            .max_h(px((self.nav.viewport.1 - 80.).max(240.)))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key))
            .child(header)
            .child(components::menu_separator(&theme))
            .child(
                div()
                    .id("settings-scroll")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_y_scroll()
                    .px_2()
                    .pb_2()
                    .child(content),
            );
        if in_section {
            // Footer sticky: Simpan selalu terlihat.
            sheet = sheet.child(components::menu_separator(&theme)).child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .px_2()
                    .pb_2()
                    .flex_none()
                    .child(
                        components::button(
                            &theme,
                            "settings-save",
                            ButtonVariant::Filled,
                            Some(Icon::Save),
                            "Simpan pengaturan",
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.apply_settings_texts();
                            cx.notify();
                        })),
                    ),
            );
        }
        sheet
    }
}
