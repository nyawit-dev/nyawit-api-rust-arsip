//! Tab GraphQL Docs (explorer + visual builder dari
//! introspection), field teks bersama editor, hint `OAuth2`,
//! dan blok pratinjau Docs Markdown.

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

/// Batas chip field/tipe GraphQL yang dirender; sisanya
/// ditunjukkan sebagai indikator "+N … lain", bukan dipotong
/// diam-diam.
const GQL_CHIP_LIMIT: usize = 40;

impl EditorView {
    /// Docs explorer + visual builder GraphQL dari skema
    /// introspection: cari tipe, lihat field, pilih field root,
    /// hasilkan query ke tab Body. Sebelum introspection hanya
    /// toolbar + keadaan kosong (pencarian/operasi/builder
    /// yang belum bisa bekerja tidak ditampilkan).
    pub(crate) fn render_graphql_tab(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let has_schema = self.gql_schema.is_some();
        let mut toolbar = div().flex().flex_wrap().items_center().gap_2().child(
            components::button(
                &theme,
                "gql-introspect",
                ButtonVariant::Filled,
                Some(Icon::Search),
                "Introspection",
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.gql_status = "Mengambil introspection…".to_string();
                cx.emit(EditorEvent::Introspect(Box::new(this.build_request())));
                cx.notify();
            })),
        );
        if has_schema {
            toolbar = toolbar.child(self.render_gql_operation_picker(cx)).child(
                components::button_disabled(
                    &theme,
                    "gql-build",
                    ButtonVariant::Tonal,
                    Some(Icon::Code),
                    "Buat query dari pilihan",
                    self.gql_selected.is_empty(),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.gql_selected.is_empty() {
                        return;
                    }
                    if let Some(schema) = &this.gql_schema {
                        let selected: Vec<String> = this.gql_selected.iter().cloned().collect();
                        this.body_text = schema.build_query(this.gql_operation, &selected);
                        this.body_kind = BodyKind::GraphQl;
                        this.kind = RequestKind::GraphQl;
                        this.tab = RequestTab::Body;
                        this.active = Field::Body;
                        this.dirty = true;
                        cx.emit(EditorEvent::KindChanged(this.kind));
                        cx.emit(EditorEvent::Changed);
                    }
                    cx.notify();
                })),
            );
        }
        let column = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(toolbar)
            .child(ui::caption(
                &theme,
                self.gql_status.clone(),
                theme.text_muted,
            ));
        let Some(schema) = &self.gql_schema else {
            return column.child(components::empty_state(
                &theme,
                Icon::Globe,
                "Skema GraphQL belum dimuat",
                "Tekan Introspection untuk memuat skema dari endpoint ini. \
                 Setelah termuat, cari tipe di sini dan susun query dari field root.",
            ));
        };
        let column = column.child(self.text_area(
            cx,
            "gql-search",
            "Cari tipe/field GraphQL",
            &self.gql_search.clone(),
            Field::GraphQlSearch,
        ));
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
            column = column.child(ui::caption(
                &theme,
                format!(
                    "Field root {} (klik untuk memilih):",
                    self.gql_operation.label()
                ),
                theme.text_muted,
            ));
            let mut row = div().flex().flex_wrap().items_center().gap_1();
            for (index, field) in root_fields.iter().take(GQL_CHIP_LIMIT).enumerate() {
                let name = field.name.clone();
                let selected = self.gql_selected.contains(&field.name);
                row = row.child(
                    components::chip_sized(
                        &theme,
                        ("gql-root-field", index),
                        None,
                        format!("{}: {}", field.name, field.type_name),
                        selected,
                        components::ControlSize::Sm,
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.gql_selected.remove(&name) {
                            this.gql_selected.insert(name.clone());
                        }
                        cx.notify();
                    })),
                );
            }
            if root_fields.len() > GQL_CHIP_LIMIT {
                row = row.child(components::badge_neutral(
                    &theme,
                    format!("+{} field lain", root_fields.len() - GQL_CHIP_LIMIT),
                ));
            }
            column = column.child(row);
        }
        // Daftar tipe hasil pencarian: klik untuk docs-nya.
        let types = schema.search_types(&self.gql_search);
        column = column.child(ui::caption(
            &theme,
            format!("{} tipe (klik untuk dokumentasi):", types.len()),
            theme.text_muted,
        ));
        if types.is_empty() {
            column = column.child(components::empty_state_compact(
                &theme,
                Icon::Search,
                "Tidak ada tipe yang cocok",
                "Ubah kata kunci pencarian di atas.",
            ));
        } else {
            let mut type_row = div().flex().flex_wrap().items_center().gap_1();
            for (index, type_def) in types.iter().take(GQL_CHIP_LIMIT).enumerate() {
                let name = type_def.name.clone();
                let selected = self.gql_selected_type.as_deref() == Some(type_def.name.as_str());
                type_row = type_row.child(
                    components::chip_sized(
                        &theme,
                        ("gql-type", index),
                        None,
                        format!("{} {}", type_def.kind.label(), type_def.name),
                        selected,
                        components::ControlSize::Sm,
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.gql_selected_type = Some(name.clone());
                        cx.notify();
                    })),
                );
            }
            if types.len() > GQL_CHIP_LIMIT {
                type_row = type_row.child(components::badge_neutral(
                    &theme,
                    format!("+{} tipe lain", types.len() - GQL_CHIP_LIMIT),
                ));
            }
            column = column.child(type_row);
        }
        if let Some(type_name) = &self.gql_selected_type {
            if let Some(type_def) = schema.type_by_name(type_name) {
                let docs = type_def.docs_lines().join("\n");
                column = column.child(components::panel(&theme).w_full().min_w_0().child(
                    ui::body_small(&theme, docs, theme.text).font_family(::ui::theme::font::MONO),
                ));
            }
        }
        column
    }

    /// URL otorisasi `OAuth2`: caption + URL mono yang bisa
    /// di-scroll horizontal + tombol salin (buka di browser,
    /// tempel code/token ke field Authorization code).
    pub(crate) fn oauth2_authorize_hint(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        if self.auth_kind != AuthKind::OAuth2 {
            return None;
        }
        let theme = self.theme;
        let auth = self.build_auth();
        let url = oauth2_authorize_url(&auth, "nyawit")?;
        let copied = url.clone();
        Some(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .w_full()
                .min_w_0()
                .child(ui::caption(
                    &theme,
                    "URL otorisasi (buka di browser, tempel code/token ke field di atas):",
                    theme.text_muted,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .w_full()
                        .min_w_0()
                        .child(
                            div()
                                .id("oauth2-authorize-url")
                                .flex_1()
                                .min_w_0()
                                .overflow_x_scroll()
                                .whitespace_nowrap()
                                .font_family(::ui::theme::font::MONO)
                                .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                                .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                                .text_color(theme.text_secondary)
                                .child(gpui::SharedString::from(url)),
                        )
                        .child(
                            components::icon_button_tooltip(
                                &theme,
                                "oauth2-copy-url",
                                Icon::Copy,
                                "Salin URL otorisasi",
                            )
                            .on_click(cx.listener(
                                move |_, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copied.clone(),
                                    ));
                                    cx.notify();
                                },
                            )),
                        ),
                ),
        )
    }

    /// Field teks editor (label di atas dari pkg/ui). Varian
    /// `fill` mengisi sisa tinggi panel (`flex_1`, tanpa cap
    /// 260px) untuk editor Body/Script/Tests/Docs.
    pub(crate) fn text_area(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: Field,
    ) -> gpui::Div {
        self.text_area_impl(cx, id, label, value, field, false)
    }

    pub(crate) fn text_area_fill(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: Field,
    ) -> gpui::Div {
        self.text_area_impl(cx, id, label, value, field, true)
    }

    fn text_area_impl(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: Field,
        fill: bool,
    ) -> gpui::Div {
        let theme = self.theme;
        let known_vars = self.known_var_names();
        let mut spec = TextField::new(label, value, self.active == field);
        spec.multiline = Self::is_multiline(field);
        spec.fill = fill && spec.multiline;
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
        let field_element = components::outlined_text_field(&theme, id, &spec).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.on_field_mouse_down(field, event, window, cx);
            }),
        );
        if spec.fill {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .min_w_0()
                .child(field_element)
        } else {
            div().w_full().min_w_0().child(field_element)
        }
    }

    /// Field satu baris ringkas sebaris toolbar (tanpa label
    /// di atas; placeholder menjelaskan isinya), mis.
    /// Content-Type raw di baris mode Body.
    pub(crate) fn compact_text_field(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        placeholder: &'static str,
        value: &str,
        field: Field,
    ) -> gpui::Div {
        let theme = self.theme;
        let known_vars = self.known_var_names();
        let mut spec = TextField::new(placeholder, value, self.active == field);
        spec.compact = true;
        spec.mono = true;
        spec.placeholder = Some(placeholder);
        spec.known_vars = Some(&known_vars);
        spec.text_bounds = Some(self.field_bounds[field.index()].clone());
        if self.active == field {
            spec.set_cursor(&self.cursor);
        }
        div().w_full().min_w_0().child(
            components::outlined_text_field(&theme, id, &spec).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.on_field_mouse_down(field, event, window, cx);
                }),
            ),
        )
    }

    /// Satu field Auth berlabel: label Indonesia di kiri,
    /// field satu baris ringkas di kanan. Nilai diedit lewat
    /// buffer `auth_edit` dan ditulis balik ke baris
    /// `kunci=nilai` di `auth_text` tiap ketikan.
    pub(crate) fn labeled_auth_field(
        &self,
        cx: &mut Context<Self>,
        index: usize,
        key: &'static str,
        label: &'static str,
        secret: bool,
    ) -> gpui::Div {
        let theme = self.theme;
        let field = Field::AuthKey(index);
        let value = if self.auth_edit_key == Some(key) {
            self.auth_edit.clone()
        } else {
            self.auth_value(key)
        };
        let known_vars = self.known_var_names();
        let placeholder = if secret {
            "••••••••"
        } else {
            key
        };
        let mut spec = TextField::new(label, &value, self.active == field);
        spec.compact = true;
        spec.mono = true;
        spec.placeholder = Some(placeholder);
        spec.known_vars = Some(&known_vars);
        spec.text_bounds = Some(self.field_bounds[field.index()].clone());
        if self.active == field {
            spec.set_cursor(&self.cursor);
        }
        div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .w(px(220.))
                    .flex_none()
                    .min_w_0()
                    .truncate()
                    .child(components::label_text(&theme, label, theme.text_secondary)),
            )
            .child(
                div().flex_1().min_w_0().child(
                    components::outlined_text_field(&theme, format!("auth-field-{key}"), &spec)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                this.on_field_mouse_down(field, event, window, cx);
                            }),
                        ),
                ),
            )
    }
}

/// Satu blok pratinjau Docs Markdown: heading bertingkat
/// (ukuran/bobot token per level), paragraf body, kutipan
/// beraksen, item daftar berindentasi, kode mono di panel
/// dengan id unik per blok.
pub(crate) fn feature_collections_docs_block(
    theme: &Theme,
    block: &domain::response_tools::MdBlock,
    index: usize,
) -> gpui::Div {
    use ::ui::theme::typography;
    use domain::response_tools::MdBlock;
    match block {
        MdBlock::Heading(level, text) => {
            let style = match level {
                1 => typography::XL,
                2 => typography::LG,
                3 => typography::HEADLINE_SMALL,
                _ => typography::TITLE_SMALL,
            };
            div()
                .pt_2()
                .text_size(theme.text(style))
                .line_height(theme.line(style))
                .font_weight(typography::WEIGHT_EMPHASIS)
                .font_family(theme.tokens().label_font())
                .text_color(theme.text)
                .child(gpui::SharedString::from(text.clone()))
        }
        MdBlock::Paragraph(text) => components::body_text(theme, text.clone(), theme.text),
        MdBlock::Quote(text) => div()
            .border_l_2()
            .border_color(theme.primary)
            .pl_2()
            .italic()
            .child(components::body_text(
                theme,
                text.clone(),
                theme.text_secondary,
            )),
        MdBlock::ListItem(text) => div()
            .flex()
            .gap_2()
            .pl_2()
            .child(ui::body_small(theme, "•", theme.text_muted))
            .child(div().flex_1().min_w_0().child(components::body_text(
                theme,
                text.clone(),
                theme.text,
            ))),
        MdBlock::Code(text) => div().w_full().min_w_0().child(
            components::panel(theme)
                .id(format!("editor-docs-code-{index}"))
                .overflow_x_scroll()
                .whitespace_nowrap()
                .child(
                    ui::body_small(theme, text.clone(), theme.success)
                        .font_family(::ui::theme::font::MONO),
                ),
        ),
    }
}
