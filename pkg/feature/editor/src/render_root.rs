//! Modul: `render_root` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EventEmitter<EditorEvent> for EditorView {}

impl Render for EditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let url = self.url.clone();
        let active = self.active;
        let kind = self.kind;
        let method_picker = self.render_method_picker(cx);
        let (send_label, send_icon) = match kind {
            RequestKind::Http | RequestKind::GraphQl => ("Kirim", Icon::Send),
            RequestKind::WebSocket => ("Hubungkan", Icon::Plug),
            RequestKind::Grpc => ("Panggil", Icon::Bolt),
        };

        let var_bar = self.render_variable_bar(cx);

        let mut root = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .h_full()
            .min_h_0()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                this.on_mouse_move(event, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.on_mouse_up(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.on_mouse_up(cx)),
            )
            // URL bar tergrup satu baris ~34px ala Bruno: jenis +
            // method + URL + Kirim dalam satu border bersama.
            // Hint shortcut = tooltip Kirim + placeholder.
            .child(
                ui::url_bar_group(&theme, active == Field::Url)
                    .child(self.render_kind_picker(cx))
                    .child(method_picker)
                    .child(
                        ui::url_input(
                            &theme,
                            "url-field",
                            &url,
                            "https://api.contoh.com/endpoint atau {{baseUrl}}/path",
                            active == Field::Url,
                            &self.known_var_names(),
                            if active == Field::Url {
                                Some(self.cursor)
                            } else {
                                None
                            },
                            &self.field_bounds[Field::Url.index()],
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, event: &MouseDownEvent, window, cx| {
                                this.on_field_mouse_down(Field::Url, event, window, cx);
                            }),
                        ),
                    )
                    .child(
                        components::with_tooltip(
                            ui::url_send_segment(&theme, "send-button", send_icon, send_label),
                            &theme,
                            "Ctrl+Enter kirim · Ctrl+S simpan · Ctrl+T tab baru · Ctrl+W tutup",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                cx.emit(EditorEvent::Send(Box::new(this.build_request())));
                            }),
                        ),
                    ),
            );
        if let Some(bar) = var_bar {
            root = root.child(bar);
        }
        root.child(div().flex_none().child(self.render_tabs(cx)))
            // Konten tab mengisi sisa tinggi panel editor dan
            // scroll di dalam panelnya sendiri (bukan void mati).
            .child(
                div()
                    .id("editor-tab-scroll")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_y_scroll()
                    .child(self.render_tab_content(cx)),
            )
    }
}

impl EditorView {
    /// Baris pintar `{{variabel}}`: autocomplete saat mengetik `{{...`
    /// dan preview URL ter-resolve bila URL mengandung `{{...}}`.
    #[allow(clippy::too_many_lines)]
    fn render_variable_bar(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let theme = self.theme;
        let active_text = match self.active {
            Field::Url => &self.url,
            Field::Params => &self.params_text,
            Field::Headers => &self.headers_text,
            Field::Vars => &self.vars_text,
            Field::Auth => &self.auth_text,
            Field::Body => &self.body_text,
            Field::PreScript => &self.pre_script_text,
            Field::PostScript => &self.post_script_text,
            Field::TestsScript => &self.tests_script_text,
            Field::Assertions => &self.assertions_text,
            Field::GraphQlSearch => &self.gql_search,
            Field::Docs => &self.docs_text,
            Field::Tags => &self.tags_text,
            Field::SettingsText => &self.settings_text,
            Field::RowEdit => &self.row_edit_text,
            Field::RawContentType => &self.raw_content_type,
        };
        let mut caret = self.cursor.caret.min(active_text.len());
        while caret > 0 && !active_text.is_char_boundary(caret) {
            caret -= 1;
        }
        let before = &active_text[..caret];
        let typing_var = before.rfind("{{").and_then(|start| {
            let tail = &before[start + 2..];
            if tail.contains("}}") || tail.contains('\n') {
                None
            } else {
                Some((start, tail.to_string()))
            }
        });
        let url_has_var = self.url.contains("{{");
        if typing_var.is_none() && !url_has_var {
            return None;
        }

        let mut bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .w_full()
            .min_w_0()
            .flex_none();

        if let Some((open_idx, query)) = typing_var {
            let mut candidates: Vec<(String, String)> = self.request_vars();
            for var in &self.available_vars {
                if !candidates.iter().any(|(name, _)| name == &var.0) {
                    candidates.push(var.clone());
                }
            }
            for dyn_var in ["$randomUUID", "$timestamp", "$isoTimestamp", "$randomInt"] {
                if !candidates.iter().any(|(name, _)| name == dyn_var) {
                    candidates.push((dyn_var.to_string(), "dinamis".to_string()));
                }
            }
            let query_low = query.to_ascii_lowercase();
            let matches: Vec<(String, String)> = candidates
                .into_iter()
                .filter(|(name, _)| {
                    query_low.is_empty() || name.to_ascii_lowercase().contains(&query_low)
                })
                .take(8)
                .collect();
            bar = bar.child(
                div()
                    .text_xs()
                    .text_color(theme.primary)
                    .child("Sisipkan {{variabel}}:"),
            );
            if matches.is_empty() {
                bar = bar.child(
                    div()
                        .text_xs()
                        .text_color(theme.text_muted)
                        .child("(belum ada variabel cocok — tambah di tab Vars / Env / Global)"),
                );
            }
            for (index, (name, preview)) in matches.into_iter().enumerate() {
                let name_insert = name.clone();
                let label = if preview.is_empty() {
                    format!("{{{{{name}}}}}")
                } else {
                    format!("{{{{{name}}}}} = {preview}")
                };
                bar = bar.child(
                    components::assist_chip(&theme, ("var-suggest", index), Icon::Code, label)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                let replacement = format!("{{{{{name_insert}}}}}");
                                let mut text = this.active_text_mut().clone();
                                let mut end = this.cursor.caret.min(text.len());
                                while end > 0 && !text.is_char_boundary(end) {
                                    end -= 1;
                                }
                                if open_idx <= end && text.is_char_boundary(open_idx) {
                                    text.replace_range(open_idx..end, &replacement);
                                    this.cursor.caret = open_idx + replacement.len();
                                    this.cursor.anchor = None;
                                    *this.active_text_mut() = text;
                                    this.auto_body_kind_if_needed();
                                    this.dirty = true;
                                    cx.emit(EditorEvent::Changed);
                                }
                                window.focus(&this.focus, cx);
                                cx.notify();
                            }),
                        ),
                );
            }
        } else if url_has_var {
            let (resolved, missing) = self.preview_url_vars();
            let text = if missing.is_empty() {
                format!("URL ter-resolve: {resolved}")
            } else {
                format!(
                    "URL: {resolved}  (belum terdefinisi: {})",
                    missing.join(", ")
                )
            };
            bar = bar.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(::ui::theme::font::MONO)
                    .text_xs()
                    .text_color(if missing.is_empty() {
                        theme.success
                    } else {
                        theme.warning
                    })
                    .child(gpui::SharedString::from(text)),
            );
        }
        Some(bar)
    }

    /// Nama variabel yang dikenal untuk highlight
    /// `{{variabel}}`: tab Vars + env/global dari shell.
    pub fn known_var_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .request_vars()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        for (name, _) in &self.available_vars {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        names
    }

    /// Variabel aktif tab Vars (presedensi di atas env/global
    /// untuk preview & autocomplete, sama seperti saat Kirim).
    fn request_vars(&self) -> Vec<(String, String)> {
        parse_key_value_lines(&self.vars_text)
            .into_iter()
            .filter(|row| row.enabled && !row.key.is_empty())
            .map(|row| (row.key, row.value))
            .collect()
    }

    fn preview_url_vars(&self) -> (String, Vec<String>) {
        let mut out = String::with_capacity(self.url.len());
        let mut missing = Vec::new();
        let mut rest = self.url.as_str();
        while let Some(start) = rest.find("{{") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 2..];
            if let Some(end) = after.find("}}") {
                let name = after[..end].trim();
                if let Some(val) = self
                    .request_vars()
                    .iter()
                    .chain(self.available_vars.iter())
                    .find(|(k, _)| k == name)
                    .map(|(_, val)| val.clone())
                {
                    out.push_str(&val);
                } else {
                    out.push_str("{{");
                    out.push_str(name);
                    out.push_str("}}");
                    if !name.is_empty()
                        && !name.starts_with('$')
                        && !missing.iter().any(|m| m == name)
                    {
                        missing.push(name.to_string());
                    }
                }
                rest = &after[end + 2..];
            } else {
                out.push_str(&rest[start..]);
                rest = "";
                break;
            }
        }
        out.push_str(rest);
        (out, missing)
    }
}
