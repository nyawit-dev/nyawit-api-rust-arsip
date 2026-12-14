//! Modul: `kv` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EditorView {
    /// Tab Params/Headers: mode tabel (baris + toggle/hapus/klik
    /// edit) atau bulk-edit teks; keduanya menyunting teks yang
    /// sama (`#` = nonaktif).
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_kv_tab(&self, cx: &mut Context<Self>, params: bool) -> gpui::Div {
        let theme = self.theme;
        let text = if params {
            self.params_text.clone()
        } else {
            self.headers_text.clone()
        };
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
                            let target = if params {
                                &mut this.params_text
                            } else {
                                &mut this.headers_text
                            };
                            if !target.is_empty() && !target.ends_with('\n') {
                                target.push('\n');
                            }
                            target.push_str(if params {
                                "kunci=nilai"
                            } else {
                                "X-Header: nilai"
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
                if params {
                    "params-field"
                } else {
                    "headers-field"
                },
                if params {
                    "Bulk edit params (kunci=nilai per baris, # nonaktif)"
                } else {
                    "Bulk edit headers (Nama: nilai per baris, # nonaktif)"
                },
                &text,
                if params {
                    Field::Params
                } else {
                    Field::Headers
                },
            ));
        }
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        if lines.is_empty() {
            column = column.child(components::empty_state(
                &theme,
                Icon::Layers,
                if params {
                    "Belum ada param"
                } else {
                    "Belum ada header"
                },
                "Tambah baris di atas atau pakai bulk edit.",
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
                            .child(if params {
                                "kunci=nilai (klik baris untuk edit)"
                            } else {
                                "Nama: nilai (klik baris untuk edit)"
                            }),
                    )
                    .child(div().w(px(40.)).flex_shrink_0()),
            );
        }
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
                        components::checkbox(&theme, format!("kv-check-{params}-{index}"), enabled)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.toggle_kv_line(params, index);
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
                            .child(gpui::SharedString::from(line.clone()))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    this.row_edit_text = line_clone
                                        .trim_start()
                                        .trim_start_matches('#')
                                        .trim()
                                        .to_string();
                                    this.row_edit_target = Some((params, index));
                                    this.active = Field::RowEdit;
                                    window.focus(&this.focus, cx);
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            format!("kv-delete-{params}-{index}"),
                            Icon::Trash,
                            "Hapus baris",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.delete_kv_line(params, index);
                                cx.notify();
                            }),
                        ),
                    ),
            );
        }
        if self.row_edit_target.is_some_and(|(kind, _)| kind == params) {
            column = column
                .child(self.text_area(
                    cx,
                    "kv-row-edit",
                    if params {
                        "Edit baris (kunci=nilai)"
                    } else {
                        "Edit baris (Nama: nilai)"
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
    pub(crate) fn kv_lines_mut(&mut self, params: bool) -> Vec<String> {
        let text = if params {
            &self.params_text
        } else {
            &self.headers_text
        };
        text.lines().map(str::to_string).collect()
    }
    pub(crate) fn set_kv_lines(&mut self, params: bool, lines: &[String]) {
        let joined = lines.join("\n");
        if params {
            self.params_text = joined;
        } else {
            self.headers_text = joined;
        }
        self.dirty = true;
    }
    pub(crate) fn toggle_kv_line(&mut self, params: bool, index: usize) {
        let mut lines = self.kv_lines_mut(params);
        if let Some(line) = lines.get_mut(index) {
            if let Some(rest) = line.trim_start().strip_prefix('#') {
                *line = rest.trim().to_string();
            } else {
                *line = format!("# {line}");
            }
            self.set_kv_lines(params, &lines);
        }
    }
    pub(crate) fn delete_kv_line(&mut self, params: bool, index: usize) {
        let mut lines = self.kv_lines_mut(params);
        if index < lines.len() {
            lines.remove(index);
            self.row_edit_target = None;
            self.set_kv_lines(params, &lines);
        }
    }
    pub(crate) fn apply_row_edit(&mut self) {
        if let Some((params, index)) = self.row_edit_target {
            let mut lines = self.kv_lines_mut(params);
            if let Some(line) = lines.get_mut(index) {
                let disabled = line.trim_start().starts_with('#');
                *line = if disabled {
                    format!("# {}", self.row_edit_text.trim())
                } else {
                    self.row_edit_text.trim().to_string()
                };
                self.set_kv_lines(params, &lines);
            }
            self.row_edit_target = None;
        }
    }
}
