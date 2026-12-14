//! Strip sub-tab request + isi tiap tab (Params/Body/Headers/
//! Auth/Vars/Script/Assert/Tests/Docs/GraphQL Docs/Settings).
//! Tab GraphQL Docs hanya tampil untuk jenis GraphQL.

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EditorView {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_tabs(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let tab = self.tab;
        let count_kv = |text: &str| {
            parse_key_value_lines(text)
                .iter()
                .filter(|row| row.enabled && !row.key.is_empty())
                .count()
        };
        let count_headers = self
            .headers_text
            .lines()
            .filter(|line| {
                let line = line.trim();
                !line.is_empty() && !line.starts_with('#')
            })
            .count();
        let dot = |filled: bool| {
            if filled {
                ui::TabIndicator::Dot
            } else {
                ui::TabIndicator::None
            }
        };
        let mut tabs = vec![
            (
                "tab-params",
                "Params",
                RequestTab::Params,
                Field::Params,
                ui::TabIndicator::Count(count_kv(&self.params_text)),
            ),
            (
                "tab-body",
                "Body",
                RequestTab::Body,
                Field::Body,
                ui::TabIndicator::None,
            ),
            (
                "tab-headers",
                "Headers",
                RequestTab::Headers,
                Field::Headers,
                ui::TabIndicator::Count(count_headers),
            ),
            (
                "tab-auth",
                "Auth",
                RequestTab::Auth,
                Field::Auth,
                ui::TabIndicator::None,
            ),
            (
                "tab-vars",
                "Vars",
                RequestTab::Vars,
                Field::Vars,
                ui::TabIndicator::Count(count_kv(&self.vars_text)),
            ),
            (
                "tab-script",
                "Script",
                RequestTab::Script,
                Field::PreScript,
                dot(!self.pre_script_text.trim().is_empty()
                    || !self.post_script_text.trim().is_empty()),
            ),
            (
                "tab-assertions",
                "Assert",
                RequestTab::Assertions,
                Field::Assertions,
                dot(!self.assertions_text.trim().is_empty()),
            ),
            (
                "tab-tests",
                "Tests",
                RequestTab::Tests,
                Field::TestsScript,
                dot(!self.tests_script_text.trim().is_empty()),
            ),
            (
                "tab-docs",
                "Docs",
                RequestTab::Docs,
                Field::Docs,
                ui::TabIndicator::None,
            ),
        ];
        if self.kind == RequestKind::GraphQl {
            tabs.push((
                "tab-graphql",
                "GraphQL Docs",
                RequestTab::GraphQl,
                Field::GraphQlSearch,
                ui::TabIndicator::None,
            ));
        }
        tabs.push((
            "tab-settings",
            "Settings",
            RequestTab::Settings,
            Field::SettingsText,
            ui::TabIndicator::None,
        ));
        let mut row = div()
            .id("editor-tabs")
            .flex()
            .gap_1()
            .pb_1()
            .overflow_x_scroll();
        for (id, label, candidate, field, indicator) in tabs {
            row = row.child(
                ui::sub_tab(&theme, id, label, tab == candidate, indicator)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.activate_tab(candidate, field, window, cx);
                        }),
                    )
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                            this.activate_tab(candidate, field, window, cx);
                        }
                    })),
            );
        }
        div().w_full().min_w_0().child(row)
    }

    /// Pindah sub-tab (klik/Enter/Space): field pertama tab
    /// itu aktif, kursor di akhir teksnya.
    fn activate_tab(
        &mut self,
        candidate: RequestTab,
        field: Field,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tab = candidate;
        if candidate == RequestTab::Auth && !auth_keys(self.auth_kind).is_empty() {
            self.active = Field::AuthKey(0);
            self.load_auth_buffer(0);
            let text = self.auth_edit.clone();
            self.cursor = TextCursor::at_end(&text);
        } else {
            self.active = field;
            self.cursor = TextCursor::at_end(self.field_text(field));
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Tab yang editornya mengisi panel (tanpa scroll luar):
    /// Body/Script/Tests/Assert/Docs/Settings, dan tab KV
    /// saat mode edit teks. Tab lain scroll di panelnya.
    pub(crate) fn tab_fills_pane(&self) -> bool {
        match self.tab {
            RequestTab::Body
            | RequestTab::Script
            | RequestTab::Tests
            | RequestTab::Assertions
            | RequestTab::Docs
            | RequestTab::Settings => true,
            RequestTab::Params | RequestTab::Headers | RequestTab::Vars => !self.table_mode,
            RequestTab::Auth | RequestTab::GraphQl => false,
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_tab_content(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        match self.tab {
            RequestTab::Params => self.render_kv_tab(cx, KvKind::Params),
            RequestTab::Headers => self.render_kv_tab(cx, KvKind::Headers),
            RequestTab::Vars => self.render_kv_tab(cx, KvKind::Vars),
            RequestTab::Auth => self.render_auth_tab(cx),
            RequestTab::Body => self.render_body_tab(cx),
            RequestTab::Script => div()
                .flex()
                .flex_col()
                .gap_2()
                .h_full()
                .min_h_0()
                .child(ui::caption(
                    &theme,
                    "API bru.* tersedia di kedua script — mode safe/developer diatur di Settings.",
                    theme.text_muted,
                ))
                .child(self.text_area_fill(
                    cx,
                    "pre-script-field",
                    "Pre-request script (bru.setVar, req.setHeader, bru.sendRequest)",
                    &self.pre_script_text.clone(),
                    Field::PreScript,
                ))
                .child(self.text_area_fill(
                    cx,
                    "post-script-field",
                    "Post-response script (res.status/body, bru.setEnvVar, bru.visualize)",
                    &self.post_script_text.clone(),
                    Field::PostScript,
                )),
            RequestTab::Tests => div()
                .flex()
                .flex_col()
                .gap_2()
                .h_full()
                .min_h_0()
                .child(ui::caption(
                    &theme,
                    "Contoh: test('nama', () => expect(res.status).to.equal(200))",
                    theme.text_muted,
                ))
                .child(self.text_area_fill(
                    cx,
                    "tests-script-field",
                    "Tests script (test/expect)",
                    &self.tests_script_text.clone(),
                    Field::TestsScript,
                )),
            RequestTab::Assertions => div()
                .flex()
                .flex_col()
                .gap_2()
                .h_full()
                .min_h_0()
                .child(ui::caption(
                    &theme,
                    "Tanpa kode, satu per baris. Contoh: status == 200 · body contains x · \
                     json data.id == 7 · header Content-Type contains json · time < 1000",
                    theme.text_muted,
                ))
                .child(self.text_area_fill(
                    cx,
                    "assertions-field",
                    "Assertions",
                    &self.assertions_text.clone(),
                    Field::Assertions,
                )),
            RequestTab::Docs => self.render_docs_tab(cx),
            RequestTab::Settings => div()
                .flex()
                .flex_col()
                .gap_2()
                .h_full()
                .min_h_0()
                .child(self.text_area(
                    cx,
                    "tags-field",
                    "Tag (pisahkan koma: smoke, reg)",
                    &self.tags_text.clone(),
                    Field::Tags,
                ))
                .child(self.text_area_fill(
                    cx,
                    "request-settings-field",
                    "Settings per-request: timeout=detik, max_redirects=n, follow_redirects=true/false, follow_auth_redirect=false, url_encoding=true (kosong = ikut global)",
                    &self.settings_text.clone(),
                    Field::SettingsText,
                )),
            RequestTab::GraphQl => self.render_graphql_tab(cx),
        }
    }

    /// Tab Auth: pemilih jenis + field berlabel per jenis
    /// (bukan satu blob teks). Jenis tanpa field (Tanpa auth/
    /// Ikuti collection) hanya caption penjelasan.
    fn render_auth_tab(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut column = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.render_auth_picker(cx));
        let keys = auth_keys(self.auth_kind);
        if keys.is_empty() {
            column = column.child(ui::caption(&theme, self.auth_kind.hint(), theme.text_muted));
        } else {
            for (index, (key, label, secret)) in keys.iter().enumerate() {
                column = column.child(self.labeled_auth_field(cx, index, key, label, *secret));
            }
        }
        column.children(self.oauth2_authorize_hint(cx))
    }

    /// Tab Body ringkas ala Bruno: satu baris mode (pemilih
    /// mode + kontrol kontekstual sebaris: Content-Type hanya
    /// untuk Raw/Binary, Pilih file hanya Multipart/Binary,
    /// Rapikan hanya JSON/XML/GraphQL) lalu editor mengisi
    /// sisa panel.
    #[allow(clippy::too_many_lines)]
    fn render_body_tab(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut mode_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(self.render_body_picker(cx));
        match self.body_kind {
            BodyKind::Raw | BodyKind::Binary => {
                mode_row = mode_row
                    .child(self.render_data_type_picker(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.))
                            .child(self.compact_text_field(
                                cx,
                                "raw-content-type-field",
                                "Content-Type (mis. application/vnd.api+json)",
                                &self.raw_content_type.clone(),
                                Field::RawContentType,
                            )),
                    )
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            "body-infer-type",
                            Icon::Search,
                            "Tebak tipe data dari isi body",
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.raw_content_type = infer_data_type(&this.body_text).to_string();
                            this.dirty = true;
                            cx.emit(EditorEvent::Changed);
                            cx.notify();
                        })),
                    );
            }
            BodyKind::Json | BodyKind::Xml | BodyKind::Soap | BodyKind::GraphQl => {
                mode_row = mode_row.child(
                    components::button_disabled(
                        &theme,
                        "body-prettify",
                        ButtonVariant::Text,
                        Some(Icon::Code),
                        "Rapikan",
                        self.body_text.trim().is_empty(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.body_text.trim().is_empty() {
                            this.prettify_body(cx);
                            cx.emit(EditorEvent::Changed);
                        }
                    })),
                );
            }
            BodyKind::None | BodyKind::Form | BodyKind::Multipart | BodyKind::Sparql => {}
        }
        if matches!(self.body_kind, BodyKind::Multipart | BodyKind::Binary) {
            mode_row = mode_row.child(
                components::button(
                    &theme,
                    "body-pick-file",
                    ButtonVariant::Text,
                    Some(Icon::Layers),
                    "Pilih file…",
                )
                .on_click(cx.listener(|_, _, _, cx| {
                    cx.emit(EditorEvent::PickBodyFile);
                })),
            );
        }
        if let Some(status) = self.json_status() {
            mode_row = mode_row.child(ui::json_indicator(&theme, &status));
        }
        let mut column = div()
            .flex()
            .flex_col()
            .gap_2()
            .h_full()
            .min_h_0()
            .child(mode_row);
        if self.body_kind == BodyKind::None && self.body_text.trim().is_empty() {
            column = column.child(components::empty_state(
                &theme,
                Icon::Code,
                "Tanpa body",
                "Pilih mode body di atas (JSON, Raw, Form, Multipart, GraphQL, XML, SOAP, SPARQL, Binary) untuk mulai menulis isi body.",
            ));
        } else {
            let label = match self.body_kind {
                BodyKind::None => "Isi body",
                BodyKind::Json => "Body JSON",
                BodyKind::Raw => "Body raw",
                BodyKind::Form => "Form URL-encoded (kunci=nilai per baris, # nonaktif)",
                BodyKind::Multipart => {
                    "Multipart (kunci=nilai per baris, kunci=@file untuk upload)"
                }
                BodyKind::GraphQl => "Query GraphQL (pisahkan variables dengan ---variables---)",
                BodyKind::Xml => "Body XML",
                BodyKind::Soap => "SOAP (baris SOAPAction: ... lalu ---envelope---)",
                BodyKind::Sparql => "Query SPARQL",
                BodyKind::Binary => "Path file binary",
            };
            column = column.child(self.text_area_fill(
                cx,
                "body-field",
                label,
                &self.body_text.clone(),
                Field::Body,
            ));
        }
        column
    }

    /// Tab Docs: toggle Edit/Pratinjau (satu pane penuh),
    /// bukan editor+preview bertumpuk separuh-separuh.
    fn render_docs_tab(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let toggle = div()
            .flex()
            .gap_1()
            .child(
                components::filter_chip(&theme, "docs-mode-edit", "Edit", !self.docs_preview)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.docs_preview = false;
                        this.active = Field::Docs;
                        this.cursor = TextCursor::at_end(&this.docs_text.clone());
                        window.focus(&this.focus, cx);
                        cx.notify();
                    })),
            )
            .child(
                components::filter_chip(
                    &theme,
                    "docs-mode-preview",
                    "Pratinjau",
                    self.docs_preview,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.docs_preview = true;
                    cx.notify();
                })),
            );
        let mut column = div()
            .flex()
            .flex_col()
            .gap_2()
            .h_full()
            .min_h_0()
            .child(toggle);
        if !self.docs_preview {
            return column.child(self.text_area_fill(
                cx,
                "docs-field",
                "Docs Markdown request",
                &self.docs_text.clone(),
                Field::Docs,
            ));
        }
        let mut preview = div()
            .id("editor-docs-preview")
            .flex()
            .flex_col()
            .gap_2()
            .flex_1()
            .min_h_0()
            .w_full()
            .min_w_0()
            .overflow_y_scroll();
        let blocks = markdown_blocks(&self.docs_text);
        if blocks.is_empty() {
            preview = preview.child(ui::body_small(
                &theme,
                "Pratinjau muncul di sini saat Docs ditulis.",
                theme.text_muted,
            ));
        } else {
            for (index, block) in blocks.iter().enumerate() {
                preview = preview.child(feature_collections_docs_block(&theme, block, index));
            }
        }
        if !self.examples.is_empty() {
            preview = preview.child(ui::caption(
                &theme,
                format!(
                    "{} response example tersimpan (tab Examples di panel response).",
                    self.examples.len()
                ),
                theme.text_muted,
            ));
        }
        column = column.child(preview);
        column
    }
}
