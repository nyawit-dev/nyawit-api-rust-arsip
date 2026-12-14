//! Modul: `settings_render` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl CollectionsView {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_settings(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let theme = self.theme;
        let state = self.settings.as_ref()?;
        let title = match &state.folder {
            None => "Pengaturan collection".to_string(),
            Some(path) => format!("Pengaturan folder {path}"),
        };
        let mut panel = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .child(ui::section_title(&theme, &title));
        let mut tabs = div().flex().flex_wrap().gap_1();
        for (id, label, tab) in [
            ("set-tab-auth", "Auth", SettingsTab::Auth),
            ("set-tab-headers", "Headers", SettingsTab::Headers),
            ("set-tab-vars", "Vars", SettingsTab::Vars),
            ("set-tab-script", "Script", SettingsTab::Script),
            ("set-tab-tests", "Tests", SettingsTab::Tests),
            ("set-tab-docs", "Docs", SettingsTab::Docs),
            ("set-tab-advanced", "Lanjutan", SettingsTab::Advanced),
        ] {
            tabs = tabs.child(
                components::filter_chip(&theme, id, label, state.tab == tab).on_click(cx.listener(
                    move |this, _, window, cx| {
                        if let Some(settings) = &mut this.settings {
                            settings.tab = tab;
                        }
                        this.active = match tab {
                            SettingsTab::Auth => ActiveField::SettingsAuth,
                            SettingsTab::Headers => ActiveField::SettingsHeaders,
                            SettingsTab::Vars => ActiveField::SettingsVars,
                            SettingsTab::Script => ActiveField::SettingsPre,
                            SettingsTab::Tests => ActiveField::SettingsTests,
                            SettingsTab::Docs => ActiveField::SettingsDocs,
                            SettingsTab::Advanced => ActiveField::SettingsPresets,
                        };
                        window.focus(&this.focus, cx);
                        cx.notify();
                    },
                )),
            );
        }
        panel = panel.child(tabs);
        panel = match state.tab {
            SettingsTab::Auth => panel.child(self.settings_field(
                cx,
                "set-auth",
                "Auth (type=inherit|none|bearer|basic|... lalu kunci=nilai)",
                &state.auth_text.clone(),
                ActiveField::SettingsAuth,
                "Inherit = ikut folder induk/collection",
            )),
            SettingsTab::Headers => panel.child(self.settings_field(
                cx,
                "set-headers",
                "Headers warisan (Nama: nilai per baris)",
                &state.headers_text.clone(),
                ActiveField::SettingsHeaders,
                "Header request menang bila nama sama",
            )),
            SettingsTab::Vars => panel.child(self.settings_field(
                cx,
                "set-vars",
                "Variabel (kunci=nilai, !kunci = secret)",
                &state.vars_text.clone(),
                ActiveField::SettingsVars,
                "Scope folder/collection untuk {{variabel}} + bru.*",
            )),
            SettingsTab::Script => panel
                .child(self.settings_field(
                    cx,
                    "set-pre",
                    "Pre-request script bru.*",
                    &state.pre_text.clone(),
                    ActiveField::SettingsPre,
                    "Jalan collection -> folder -> request",
                ))
                .child(self.settings_field(
                    cx,
                    "set-post",
                    "Post-response script bru.*",
                    &state.post_text.clone(),
                    ActiveField::SettingsPost,
                    "Jalan request -> folder -> collection",
                )),
            SettingsTab::Tests => panel
                .child(self.settings_field(
                    cx,
                    "set-tests",
                    "Tests script test/expect",
                    &state.tests_text.clone(),
                    ActiveField::SettingsTests,
                    "Diwarisi semua request di dalamnya",
                ))
                .child(self.settings_field(
                    cx,
                    "set-assertions",
                    "Assertions no-code (satu per baris)",
                    &state.assertions_text.clone(),
                    ActiveField::SettingsAssertions,
                    "status == 200 | body contains x | time < 1000",
                )),
            SettingsTab::Docs => {
                let mut docs_panel = panel.child(self.settings_field(
                    cx,
                    "set-docs",
                    "Docs Markdown",
                    &state.docs_text.clone(),
                    ActiveField::SettingsDocs,
                    "# Judul, - list, ```kode```, > kutip",
                ));
                for block in markdown_blocks(&state.docs_text) {
                    docs_panel = docs_panel.child(render_md_block(&theme, &block));
                }
                docs_panel
            }
            SettingsTab::Advanced => {
                if state.folder.is_some() {
                    panel.child(div().text_size(theme.text(::ui::theme::typography::BODY_SMALL)).line_height(theme.line(::ui::theme::typography::BODY_SMALL)).text_color(theme.text_muted).child(
                        "Preset/protobuf/proxy/cert/OpenAPI/App hanya di pengaturan collection.",
                    ))
                } else {
                    let collection_name = self
                        .collections
                        .get(state.collection)
                        .map_or_default(|collection| collection.name.clone());
                    let app_preview = html_to_text(&state.app_text);
                    let check_name = collection_name.clone();
                    let sync_name = collection_name.clone();
                    let app_title = collection_name.clone();
                    let app_html = state.app_text.clone();
                    panel
                        .child(self.settings_field(
                            cx,
                            "set-presets",
                            "Presets request: nama | METHOD | url | Header: nilai; Header2: nilai",
                            &state.presets_text.clone(),
                            ActiveField::SettingsPresets,
                            "Satu preset per baris; tombol Pakai preset membuat request darinya",
                        ))
                        .child(self.settings_field(
                            cx,
                            "set-advanced",
                            "Protobuf/proxy/certs/OpenAPI (kunci=nilai per baris)",
                            &state.advanced_text.clone(),
                            ActiveField::SettingsAdvanced,
                            "proto=path.proto, proto-import=dir, proxy-mode=off|manual|system|pac, proxy-url=, proxy-bypass=, proxy-pac=path|url, cert=host=path|pass, ca=path, openapi=url|file",
                        ))
                        .child(self.settings_field(
                            cx,
                            "set-app",
                            "Collection App HTML/JS (beta)",
                            &state.app_text.clone(),
                            ActiveField::SettingsApp,
                            "Pratinjau teks di bawah; buka penuh di browser sistem (GPUI tanpa webview)",
                        ))
                        .child(
                            div()
                                .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
            .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                                .text_color(theme.text_muted)
                                .child(SharedString::from(if app_preview.trim().is_empty() {
                                    "(pratinjau app kosong)".to_string()
                                } else {
                                    app_preview.chars().take(600).collect::<String>()
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1()
                                .child(
                                    components::button(
                                        &theme,
                                        "set-use-preset",
                                        ButtonVariant::Tonal,
                                        Some(Icon::Plus),
                                        "Pakai preset pertama",
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                            this.use_first_preset(cx);
                                        }),
                                    ),
                                )
                                .child(
                                    components::button(
                                        &theme,
                                        "set-open-app",
                                        ButtonVariant::Outlined,
                                        Some(Icon::Globe),
                                        "Buka app di browser",
                                    )
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                            cx.emit(CollectionsEvent::OpenCollectionApp(
                                                app_title.clone(),
                                                app_html.clone(),
                                            ));
                                        }),
                                    ),
                                )
                                .child(
                                    components::button(
                                        &theme,
                                        "set-openapi-check",
                                        ButtonVariant::Outlined,
                                        Some(Icon::Search),
                                        "Periksa pembaruan OpenAPI",
                                    )
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                            cx.emit(CollectionsEvent::OpenApiCheck(
                                                check_name.clone(),
                                            ));
                                        }),
                                    ),
                                )
                                .child(
                                    components::button(
                                        &theme,
                                        "set-openapi-sync",
                                        ButtonVariant::Outlined,
                                        Some(Icon::Refresh),
                                        "Sinkron OpenAPI",
                                    )
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                            cx.emit(CollectionsEvent::OpenApiSync(
                                                sync_name.clone(),
                                            ));
                                        }),
                                    ),
                                ),
                        )
                }
            }
        };
        panel = panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    components::button(
                        &theme,
                        "set-save",
                        ButtonVariant::Filled,
                        Some(Icon::Save),
                        "Simpan pengaturan",
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.save_settings(cx))),
                )
                .child(
                    components::button(
                        &theme,
                        "set-close",
                        ButtonVariant::Text,
                        Some(Icon::Close),
                        "Tutup",
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings = None;
                        this.active = ActiveField::None;
                        cx.notify();
                    })),
                ),
        );
        Some(panel)
    }
}

pub fn render_md_block(theme: &Theme, block: &MdBlock) -> gpui::Div {
    match block {
        MdBlock::Heading(level, text) => div()
            .text_color(theme.primary)
            .font_weight(gpui::FontWeight::BOLD)
            .text_size(theme.text(match level {
                1 => ::ui::theme::typography::TITLE_LARGE,
                2 => ::ui::theme::typography::TITLE_MEDIUM,
                _ => ::ui::theme::typography::TITLE_SMALL,
            }))
            .line_height(theme.line(match level {
                1 => ::ui::theme::typography::TITLE_LARGE,
                2 => ::ui::theme::typography::TITLE_MEDIUM,
                _ => ::ui::theme::typography::TITLE_SMALL,
            }))
            .child(SharedString::from(text.clone())),
        MdBlock::Paragraph(text) => div()
            .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
            .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
            .text_color(theme.text)
            .child(SharedString::from(text.clone())),
        MdBlock::ListItem(text) => div()
            .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
            .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
            .text_color(theme.text)
            .child(SharedString::from(format!("• {text}"))),
        MdBlock::Code(text) => div().w_full().min_w_0().child(
            components::panel(theme)
                .id("collections-docs-code")
                .overflow_x_scroll()
                .whitespace_nowrap()
                .font_family(::ui::theme::font::MONO)
                .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                .text_color(theme.success)
                .child(SharedString::from(text.clone())),
        ),
        MdBlock::Quote(text) => div()
            .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
            .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
            .text_color(theme.text_muted)
            .child(SharedString::from(format!("❝ {text}"))),
    }
}
