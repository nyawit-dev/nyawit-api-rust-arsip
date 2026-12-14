//! Modul: `kv` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EditorView {
    /// Tab Params/Headers/Vars: mode tabel (baris + toggle/hapus/
    /// klik edit) atau bulk-edit teks; keduanya menyunting teks
    /// yang sama (`#` = nonaktif).
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_kv_tab(&self, cx: &mut Context<Self>, kind: KvKind) -> gpui::Div {
        let theme = self.theme;
        let text = self.kv_text(kind).to_string();
        let mut column = div().flex().flex_col().gap_2().w_full().min_w_0().child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    components::filter_chip(&theme, "kv-table-mode", "Tabel", self.table_mode)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.table_mode = true;
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    components::filter_chip(&theme, "kv-bulk-mode", "Bulk edit", !self.table_mode)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.table_mode = false;
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    components::button(
                        &theme,
                        "kv-add-row",
                        ButtonVariant::Text,
                        Some(Icon::Plus),
                        "Baris",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            let target = this.kv_text_mut(kind);
                            if !target.is_empty() && !target.ends_with('\n') {
                                target.push('\n');
                            }
                            target.push_str(match kind {
                                KvKind::Params => "kunci=nilai",
                                KvKind::Headers => "X-Header: nilai",
                                KvKind::Vars => "nama=nilai",
                            });
                            this.dirty = true;
                            cx.notify();
                        }),
                    ),
                ),
        );
        if !self.table_mode {
            return column.child(self.text_area(
                cx,
                match kind {
                    KvKind::Params => "params-field",
                    KvKind::Headers => "headers-field",
                    KvKind::Vars => "vars-field",
                },
                match kind {
                    KvKind::Params => "Bulk edit params (kunci=nilai per baris, # nonaktif)",
                    KvKind::Headers => "Bulk edit headers (Nama: nilai per baris, # nonaktif)",
                    KvKind::Vars => {
                        "Bulk edit vars (nama=nilai per baris, # nonaktif) — dipakai {{nama}}"
                    }
                },
                &text,
                match kind {
                    KvKind::Params => Field::Params,
                    KvKind::Headers => Field::Headers,
                    KvKind::Vars => Field::Vars,
                },
            ));
        }
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        if lines.is_empty() {
            column = column.child(components::empty_state(
                &theme,
                Icon::Layers,
                match kind {
                    KvKind::Params => "Belum ada param",
                    KvKind::Headers => "Belum ada header",
                    KvKind::Vars => "Belum ada variabel request",
                },
                match kind {
                    KvKind::Vars => {
                        "Variabel pre-request ala Bruno: nama=nilai, lalu pakai {{nama}} di URL/header/body."
                    }
                    _ => "Tambah baris di atas atau pakai bulk edit.",
                },
            ));
        } else {
            // Kepala kolom tabel: toggle | isi baris | hapus.
            column = column.child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .px_2()
                    .child(div().w(px(40.)).flex_shrink_0())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .text_color(theme.text_muted)
                            .child(match kind {
                                KvKind::Params => "kunci=nilai (klik baris untuk edit)",
                                KvKind::Headers => "Nama: nilai (klik baris untuk edit)",
                                KvKind::Vars => "nama=nilai (klik baris untuk edit)",
                            }),
                    )
                    .child(div().w(px(40.)).flex_shrink_0()),
            );
        }
        let known_vars = self.known_var_names();
        for (index, line) in lines.iter().enumerate() {
            let enabled = !line.trim_start().starts_with('#');
            let line_clone = line.clone();
            column = column.child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .w_full()
                    .min_w_0()
                    .px_2()
                    .py_1()
                    .rounded(px(theme.tokens().radius_chip))
                    .hover(|style| style.bg(theme.surface_container_low))
                    .child(
                        components::checkbox(
                            &theme,
                            format!("kv-check-{}-{index}", kind.id_suffix()),
                            enabled,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.toggle_kv_line(kind, index);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .text_sm()
                            .font_family(::ui::theme::font::MONO)
                            .text_color(if enabled {
                                theme.text
                            } else {
                                theme.text_muted
                            })
                            .child(::ui::highlighted_text(&theme, line.clone(), &known_vars))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    this.row_edit_text = line_clone
                                        .trim_start()
                                        .trim_start_matches('#')
                                        .trim()
                                        .to_string();
                                    this.row_edit_target = Some((kind, index));
                                    this.active = Field::RowEdit;
                                    this.cursor = TextCursor::at_end(&this.row_edit_text);
                                    window.focus(&this.focus, cx);
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            format!("kv-delete-{}-{index}", kind.id_suffix()),
                            Icon::Trash,
                            "Hapus baris",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.delete_kv_line(kind, index);
                                cx.notify();
                            }),
                        ),
                    ),
            );
        }
        if self
            .row_edit_target
            .is_some_and(|(target, _)| target == kind)
        {
            column = column
                .child(self.text_area(
                    cx,
                    "kv-row-edit",
                    match kind {
                        KvKind::Params => "Edit baris (kunci=nilai)",
                        KvKind::Headers => "Edit baris (Nama: nilai)",
                        KvKind::Vars => "Edit baris (nama=nilai)",
                    },
                    &self.row_edit_text.clone(),
                    Field::RowEdit,
                ))
                .child(
                    components::button(
                        &theme,
                        "kv-row-save",
                        ButtonVariant::Filled,
                        Some(Icon::Save),
                        "Simpan baris",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.apply_row_edit();
                            cx.notify();
                        }),
                    ),
                );
        }
        column
    }
    pub(crate) fn kv_text(&self, kind: KvKind) -> &str {
        match kind {
            KvKind::Params => &self.params_text,
            KvKind::Headers => &self.headers_text,
            KvKind::Vars => &self.vars_text,
        }
    }
    pub(crate) fn kv_text_mut(&mut self, kind: KvKind) -> &mut String {
        match kind {
            KvKind::Params => &mut self.params_text,
            KvKind::Headers => &mut self.headers_text,
            KvKind::Vars => &mut self.vars_text,
        }
    }
    pub(crate) fn kv_lines_mut(&mut self, kind: KvKind) -> Vec<String> {
        self.kv_text(kind).lines().map(str::to_string).collect()
    }
    pub(crate) fn set_kv_lines(&mut self, kind: KvKind, lines: &[String]) {
        *self.kv_text_mut(kind) = lines.join("\n");
        self.dirty = true;
    }
    pub(crate) fn toggle_kv_line(&mut self, kind: KvKind, index: usize) {
        let mut lines = self.kv_lines_mut(kind);
        if let Some(line) = lines.get_mut(index) {
            if let Some(rest) = line.trim_start().strip_prefix('#') {
                *line = rest.trim().to_string();
            } else {
                *line = format!("# {line}");
            }
            self.set_kv_lines(kind, &lines);
        }
    }
    pub(crate) fn delete_kv_line(&mut self, kind: KvKind, index: usize) {
        let mut lines = self.kv_lines_mut(kind);
        if index < lines.len() {
            lines.remove(index);
            self.row_edit_target = None;
            self.set_kv_lines(kind, &lines);
        }
    }
    pub(crate) fn apply_row_edit(&mut self) {
        if let Some((kind, index)) = self.row_edit_target {
            let mut lines = self.kv_lines_mut(kind);
            if let Some(line) = lines.get_mut(index) {
                let disabled = line.trim_start().starts_with('#');
                *line = if disabled {
                    format!("# {}", self.row_edit_text.trim())
                } else {
                    self.row_edit_text.trim().to_string()
                };
                self.set_kv_lines(kind, &lines);
            }
            self.row_edit_target = None;
        }
    }
}
