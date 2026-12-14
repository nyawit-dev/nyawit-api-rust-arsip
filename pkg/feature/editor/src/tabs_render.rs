//! Modul: `tabs_render` (pecahan lib.rs tahap 2, mekanis).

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
        let mut row = div()
            .id("editor-tabs")
            .flex()
            .gap_2()
            .pb_1()
            .overflow_x_scroll();
        for (id, label, candidate, field, indicator) in [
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
            (
                "tab-graphql",
                "GraphQL Docs",
                RequestTab::GraphQl,
                Field::GraphQlSearch,
                ui::TabIndicator::None,
            ),
            (
                "tab-settings",
                "Settings",
                RequestTab::Settings,
                Field::SettingsText,
                ui::TabIndicator::None,
            ),
        ] {
            row = row.child(
                ui::sub_tab(&theme, id, label, tab == candidate, indicator).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.tab = candidate;
                        this.active = field;
                        this.cursor = TextCursor::at_end(this.field_text(field));
                        cx.notify();
                    }),
                ),
            );
        }
        div().w_full().min_w_0().child(row)
    }
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_tab_content(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        match self.tab {
            RequestTab::Params => self.render_kv_tab(cx, KvKind::Params),
            RequestTab::Headers => self.render_kv_tab(cx, KvKind::Headers),
            RequestTab::Vars => self.render_kv_tab(cx, KvKind::Vars),
            RequestTab::Auth => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.render_auth_picker(cx))
                .child(self.text_area(
                    cx,
                    "auth-field",
                    self.auth_kind.hint(),
                    &self.auth_text.clone(),
                    Field::Auth,
                ))
                .children(self.oauth2_authorize_hint()),
            RequestTab::Body => {
                let mut column = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.render_body_picker(cx))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(self.render_data_type_picker(cx))
                            .child(
                                components::button(
                                    &theme,
                                    "body-infer-type",
                                    ButtonVariant::Text,
                                    Some(Icon::Search),
                                    "Tebak dari isi",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.raw_content_type =
                                            infer_data_type(&this.body_text).to_string();
                                        this.dirty = true;
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "body-prettify",
                                    ButtonVariant::Text,
                                    Some(Icon::Code),
                                    "Prettify JSON/XML",
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.prettify_body(cx);
                                    }),
                                ),
                            ),
                    )
                    .child(self.text_area(
                        cx,
                        "raw-content-type-field",
                        "Content-Type raw/binary (teks bebas, mis. application/vnd.api+json)",
                        &self.raw_content_type.clone(),
                        Field::RawContentType,
                    ))
                    .child(
                        components::button(
                            &theme,
                            "body-pick-file",
                            ButtonVariant::Text,
                            Some(Icon::Layers),
                            "Pilih file upload (native)...",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_, _, _, cx| {
                                cx.emit(EditorEvent::PickBodyFile);
                            }),
                        ),
                    )
                    .child(self.text_area(
                        cx,
                        "body-field",
                        "Isi body (Binary: path file)",
                        &self.body_text.clone(),
                        Field::Body,
                    ));
                if let Some(status) = self.json_status() {
                    column = column.child(ui::json_indicator(&theme, &status));
                }
                column
            }
            RequestTab::Script => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    components::assist_chip(
                        &theme,
                        "script-hint",
                        Icon::Code,
                        "bru.* — mode safe/developer di Settings",
                    )
                    .max_w_full()
                    .overflow_hidden(),
                )
                .child(self.text_area(
                    cx,
                    "pre-script-field",
                    "Pre-request script (bru.setVar, req.setHeader, bru.sendRequest)",
                    &self.pre_script_text.clone(),
                    Field::PreScript,
                ))
                .child(self.text_area(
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
                .child(
                    components::assist_chip(
                        &theme,
                        "tests-hint",
                        Icon::Check,
                        "test('nama', () => expect(res.status).to.equal(200))",
                    )
                    .max_w_full()
                    .overflow_hidden(),
                )
                .child(self.text_area(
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
                .child(
                    components::assist_chip(
                        &theme,
                        "assertions-hint",
                        Icon::Check,
                        "Tanpa kode, satu per baris",
                    ),
                )
                .child(self.text_area(
                    cx,
                    "assertions-field",
                    "Assertions: status == 200 | body contains x | json data.id == 7 | header Content-Type contains json | time < 1000",
                    &self.assertions_text.clone(),
                    Field::Assertions,
                )),
            RequestTab::Docs => {
                let mut column = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.text_area(
                        cx,
                        "docs-field",
                        "Docs Markdown request",
                        &self.docs_text.clone(),
                        Field::Docs,
                    ));
                for block in markdown_blocks(&self.docs_text) {
                    column = column.child(feature_collections_docs_block(&theme, &block));
                }
                if !self.examples.is_empty() {
                    column = column.child(
                        div()
                            .text_sm()
                            .text_color(theme.text_muted)
                            .child(format!(
                                "{} response example tersimpan (tab Examples di panel response)",
                                self.examples.len()
                            )),
                    );
                }
                column
            }
            RequestTab::Settings => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.text_area(
                    cx,
                    "tags-field",
                    "Tags (koma: smoke, reg)",
                    &self.tags_text.clone(),
                    Field::Tags,
                ))
                .child(self.text_area(
                    cx,
                    "request-settings-field",
                    "Settings per-request: timeout=detik, max_redirects=n, follow_redirects=true/false, follow_auth_redirect=false, url_encoding=true (kosong = ikut global)",
                    &self.settings_text.clone(),
                    Field::SettingsText,
                )),
            RequestTab::GraphQl => self.render_graphql_tab(cx),
        }
    }
}
