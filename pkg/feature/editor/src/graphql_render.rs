//! Modul: `graphql_render` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EditorView {
    /// Docs explorer + visual builder GraphQL dari skema
    /// introspection: cari tipe, lihat field, pilih field root,
    /// hasilkan query ke tab Body.
    pub(crate) fn render_graphql_tab(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let column = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        components::button(
                            &theme,
                            "gql-introspect",
                            ButtonVariant::Filled,
                            Some(Icon::Search),
                            "Introspection",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.gql_status = "mengambil introspection...".to_string();
                                cx.emit(EditorEvent::Introspect(Box::new(this.build_request())));
                                cx.notify();
                            }),
                        ),
                    )
                    .child(self.render_gql_operation_picker(cx))
                    .child(
                        components::button(
                            &theme,
                            "gql-build",
                            ButtonVariant::Tonal,
                            Some(Icon::Code),
                            "Buat query dari pilihan",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                if let Some(schema) = &this.gql_schema {
                                    let selected: Vec<String> =
                                        this.gql_selected.iter().cloned().collect();
                                    this.body_text =
                                        schema.build_query(this.gql_operation, &selected);
                                    this.body_kind = BodyKind::GraphQl;
                                    this.kind = RequestKind::GraphQl;
                                    this.tab = RequestTab::Body;
                                    this.active = Field::Body;
                                    this.dirty = true;
                                    cx.emit(EditorEvent::KindChanged(this.kind));
                                    cx.emit(EditorEvent::Changed);
                                }
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(gpui::SharedString::from(self.gql_status.clone())),
            )
            .child(self.text_area(
                cx,
                "gql-search",
                "Cari tipe/field GraphQL",
                &self.gql_search.clone(),
                Field::GraphQlSearch,
            ));

        let Some(schema) = &self.gql_schema else {
            return column;
        };
        self.render_graphql_schema(column, schema, cx)
    }
    pub(crate) fn render_graphql_schema(
        &self,
        mut column: gpui::Div,
        schema: &GqlSchema,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = self.theme;
        // Field root operasi terpilih: klik untuk toggle pilihan.
        let root_fields = schema.root_fields(self.gql_operation);
        if !root_fields.is_empty() {
            column = column.child(div().text_sm().text_color(theme.text_muted).child(
                gpui::SharedString::from(format!(
                    "Field root {} (klik untuk memilih):",
                    self.gql_operation.label()
                )),
            ));
            let mut row = div().flex().flex_wrap().gap_1();
            for (index, field) in root_fields.iter().enumerate() {
                let name = field.name.clone();
                let selected = self.gql_selected.contains(&field.name);
                row = row.child(
                    ui::editor_tab(
                        &theme,
                        ("gql-root-field", index),
                        &format!("{}: {}", field.name, field.type_name),
                        selected,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if !this.gql_selected.remove(&name) {
                                this.gql_selected.insert(name.clone());
                            }
                            cx.notify();
                        }),
                    ),
                );
            }
            column = column.child(row);
        }
        // Daftar tipe hasil pencarian: klik untuk docs-nya.
        let types = schema.search_types(&self.gql_search);
        column = column.child(div().text_sm().text_color(theme.text_muted).child(
            gpui::SharedString::from(format!("{} tipe (klik untuk dokumentasi):", types.len())),
        ));
        let mut type_row = div().flex().flex_wrap().gap_1();
        for (index, type_def) in types.iter().take(40).enumerate() {
            let name = type_def.name.clone();
            let selected = self.gql_selected_type.as_deref() == Some(type_def.name.as_str());
            type_row = type_row.child(
                ui::editor_tab(
                    &theme,
                    ("gql-type", index),
                    &format!("{} {}", type_def.kind.label(), type_def.name),
                    selected,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.gql_selected_type = Some(name.clone());
                        cx.notify();
                    }),
                ),
            );
        }
        column = column.child(type_row);
        if let Some(type_name) = &self.gql_selected_type {
            if let Some(type_def) = schema.type_by_name(type_name) {
                let docs = type_def.docs_lines().join("\n");
                column = column.child(
                    components::panel(&theme)
                        .id("gql-type-docs")
                        .max_h(px(260.))
                        .overflow_scroll()
                        .font_family(::ui::theme::font::MONO)
                        .text_sm()
                        .text_color(theme.text)
                        .child(gpui::SharedString::from(docs)),
                );
            }
        }
        column
    }
    pub(crate) fn oauth2_authorize_hint(&self) -> Option<gpui::Div> {
        if self.auth_kind != AuthKind::OAuth2 {
            return None;
        }
        let auth = self.build_auth();
        let url = oauth2_authorize_url(&auth, "nyawit")?;
        Some(
            div().w_full().min_w_0().child(
                div()
                    .id("oauth2-authorize-url")
                    .w_full()
                    .min_w_0()
                    .overflow_x_scroll()
                    .whitespace_nowrap()
                    .text_sm()
                    .text_color(self.theme.text_muted)
                    .child(format!(
                        "URL otorisasi (buka di browser, tempel code/token di atas): {url}"
                    )),
            ),
        )
    }
    pub(crate) fn text_area(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: Field,
    ) -> gpui::Div {
        let theme = self.theme;
        let known_vars = self.known_var_names();
        let mut spec = TextField::new(label, value, self.active == field);
        spec.multiline = Self::is_multiline(field);
        spec.known_vars = Some(&known_vars);
        spec.text_bounds = Some(self.field_bounds[field.index()].clone());
        if self.active == field {
            spec.set_cursor(&self.cursor);
        }
        spec.leading = Some(match id {
            "auth-field" => Icon::Key,
            "headers-field" => Icon::Terminal,
            "gql-search" => Icon::Search,
            "body-field" | "pre-script-field" | "post-script-field" | "tests-script-field" => {
                Icon::Code
            }
            "assertions-field" => Icon::Check,
            _ => Icon::Layers,
        });
        div().w_full().min_w_0().child(
            components::outlined_text_field(&theme, id, &spec).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.on_field_mouse_down(field, event, window, cx);
                }),
            ),
        )
    }
}

pub(crate) fn feature_collections_docs_block(
    theme: &Theme,
    block: &domain::response_tools::MdBlock,
) -> gpui::Div {
    use domain::response_tools::MdBlock;
    match block {
        MdBlock::Heading(_, text) => div()
            .text_color(theme.primary)
            .font_weight(gpui::FontWeight::BOLD)
            .child(gpui::SharedString::from(text.clone())),
        MdBlock::Paragraph(text) | MdBlock::Quote(text) => div()
            .text_sm()
            .text_color(theme.text)
            .child(gpui::SharedString::from(text.clone())),
        MdBlock::ListItem(text) => div()
            .text_sm()
            .text_color(theme.text)
            .child(gpui::SharedString::from(format!("• {text}"))),
        MdBlock::Code(text) => div().w_full().min_w_0().child(
            components::panel(theme)
                .id("editor-docs-code")
                .overflow_x_scroll()
                .whitespace_nowrap()
                .font_family(::ui::theme::font::MONO)
                .text_sm()
                .text_color(theme.success)
                .child(gpui::SharedString::from(text.clone())),
        ),
    }
}
