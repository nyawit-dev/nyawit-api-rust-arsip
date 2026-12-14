//! Tab Params/Headers/Vars: grid dua kolom (kunci | nilai)
//! edit di tempat ala Bruno, atau edit teks massal; keduanya
//! menyunting teks baris yang sama (`#` = nonaktif), jadi
//! model data dan event tidak berubah.

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

/// Pisah satu baris KV menjadi (aktif, kunci, nilai).
/// Headers memakai pemisah `:`, Params/Vars memakai `=`.
pub(crate) fn split_kv_line(kind: KvKind, line: &str) -> (bool, String, String) {
    let trimmed = line.trim_start();
    let (enabled, rest) = match trimmed.strip_prefix('#') {
        Some(rest) => (false, rest.trim_start()),
        None => (true, trimmed),
    };
    let separator = if kind == KvKind::Headers { ':' } else { '=' };
    match rest.split_once(separator) {
        Some((key, value)) => (enabled, key.trim().to_string(), value.trim().to_string()),
        None => (enabled, rest.trim().to_string(), String::new()),
    }
}

/// Gabung kembali (aktif, kunci, nilai) menjadi satu baris KV.
pub(crate) fn join_kv_line(kind: KvKind, enabled: bool, key: &str, value: &str) -> String {
    let prefix = if enabled { "" } else { "# " };
    match kind {
        KvKind::Headers if value.is_empty() => format!("{prefix}{key}:"),
        KvKind::Headers => format!("{prefix}{key}: {value}"),
        _ => format!("{prefix}{key}={value}"),
    }
}

impl EditorView {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_kv_tab(&self, cx: &mut Context<Self>, kind: KvKind) -> gpui::Div {
        let theme = self.theme;
        let text = self.kv_text(kind).to_string();
        let column = div().flex().flex_col().gap_2().w_full().min_w_0().child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    components::filter_chip(&theme, "kv-table-mode", "Tabel", self.table_mode)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.table_mode = true;
                            cx.notify();
                        })),
                )
                .child(
                    components::filter_chip(&theme, "kv-bulk-mode", "Edit teks", !self.table_mode)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.table_mode = false;
                            cx.notify();
                        })),
                )
                .child(
                    components::button(
                        &theme,
                        "kv-add-row",
                        ButtonVariant::Text,
                        Some(Icon::Plus),
                        "Tambah baris",
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.add_kv_row(kind, window, cx);
                    })),
                ),
        );
        if !self.table_mode {
            return column.h_full().min_h_0().child(self.text_area_fill(
                cx,
                match kind {
                    KvKind::Params => "params-field",
                    KvKind::Headers => "headers-field",
                    KvKind::Vars => "vars-field",
                },
                match kind {
                    KvKind::Params => "Edit teks params (kunci=nilai per baris, # nonaktif)",
                    KvKind::Headers => "Edit teks headers (Nama: nilai per baris, # nonaktif)",
                    KvKind::Vars => {
                        "Edit teks vars (nama=nilai per baris, # nonaktif) — dipakai {{nama}}"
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
            return column.child(components::empty_state(
                &theme,
                Icon::Layers,
                match kind {
                    KvKind::Params => "Belum ada parameter",
                    KvKind::Headers => "Belum ada header",
                    KvKind::Vars => "Belum ada variabel request",
                },
                match kind {
                    KvKind::Vars => {
                        "Variabel pre-request ala Bruno: nama=nilai, lalu pakai {{nama}} di URL, header, atau body."
                    }
                    _ => "Tambah baris di atas atau gunakan edit teks.",
                },
            ));
        }
        let (key_label, value_label) = match kind {
            KvKind::Params => ("Kunci", "Nilai"),
            KvKind::Headers | KvKind::Vars => ("Nama", "Nilai"),
        };
        // Kepala grid sejajar persis dengan sel: kolom centang
        // 36 (checkbox 14 di tengah), kunci, nilai, aksi 36.
        let mut grid = div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .rounded(px(theme.tokens().radius_card))
            .border_1()
            .border_color(theme.divider)
            .child(
                div()
                    .flex()
                    .items_stretch()
                    .h(px(28.))
                    .bg(theme.surface_container_low)
                    .border_b_1()
                    .border_color(theme.divider)
                    .child(
                        div()
                            .w(px(36.))
                            .flex_none()
                            .border_r_1()
                            .border_color(theme.divider),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .px_2()
                            .border_r_1()
                            .border_color(theme.divider)
                            .child(ui::caption(&theme, key_label, theme.text_muted)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .px_2()
                            .border_r_1()
                            .border_color(theme.divider)
                            .child(ui::caption(&theme, value_label, theme.text_muted)),
                    )
                    .child(div().w(px(36.)).flex_none()),
            );
        let last = lines.len() - 1;
        for (index, line) in lines.iter().enumerate() {
            grid = grid.child(self.render_kv_row(
                cx,
                kind,
                index,
                line,
                key_label,
                value_label,
                index == last,
            ));
        }
        column.child(grid)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_kv_row(
        &self,
        cx: &mut Context<Self>,
        kind: KvKind,
        index: usize,
        line: &str,
        key_label: &'static str,
        value_label: &'static str,
        is_last: bool,
    ) -> gpui::Div {
        let theme = self.theme;
        let (enabled, key, value) = split_kv_line(kind, line);
        let editing = self.row_edit_target == Some((kind, index));
        let group = format!("kv-row-{}-{index}", kind.id_suffix());
        let row = div()
            .group(group.clone())
            .flex()
            .items_stretch()
            .w_full()
            .min_w_0()
            .h(px(theme.tokens().density.table_row_h))
            .hover(|style| style.bg(theme.row_hover_bg));
        let row = if is_last {
            row
        } else {
            row.border_b_1().border_color(theme.divider)
        };
        row.child(
            div()
                .w(px(36.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .border_r_1()
                .border_color(theme.divider)
                .child(
                    components::checkbox(
                        &theme,
                        format!("kv-check-{}-{index}", kind.id_suffix()),
                        enabled,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_kv_line(kind, index);
                        cx.notify();
                    })),
                ),
        )
        .child(self.render_kv_cell(cx, kind, index, KvCell::Key, &key, key_label, enabled))
        .child(self.render_kv_cell(cx, kind, index, KvCell::Value, &value, value_label, enabled))
        .child(
            div()
                .w(px(36.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .opacity(if editing { 1. } else { 0. })
                .group_hover(group, |style| style.opacity(1.))
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        format!("kv-delete-{}-{index}", kind.id_suffix()),
                        Icon::Trash,
                        "Hapus baris",
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.delete_kv_line(kind, index);
                        cx.notify();
                    })),
                ),
        )
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn render_kv_cell(
        &self,
        cx: &mut Context<Self>,
        kind: KvKind,
        index: usize,
        cell: KvCell,
        static_text: &str,
        placeholder: &'static str,
        enabled: bool,
    ) -> Stateful<gpui::Div> {
        let theme = self.theme;
        let editing = self.row_edit_target == Some((kind, index))
            && self.row_edit_cell == cell
            && self.active == Field::RowEdit;
        let shown = if editing {
            self.row_edit_text.clone()
        } else {
            static_text.to_string()
        };
        let known_vars = self.known_var_names();
        let selection = if editing {
            self.cursor.selection().map(|(a, b)| a..b)
        } else {
            None
        };
        // Scroll horizontal mengikuti kursor seperti field URL:
        // ujung nilai panjang yang diketik tetap terlihat.
        let char_width = ::ui::mono_char_width(
            f32::from(::ui::theme::typography::BODY_SMALL.size) * theme.scale,
        );
        #[allow(clippy::cast_precision_loss)]
        let text_width = shown.chars().count() as f32 * char_width;
        let caret_x = if editing {
            let pos = self.cursor.caret.min(shown.len());
            #[allow(clippy::cast_precision_loss)]
            let col = shown[..pos].chars().count() as f32;
            Some(col * char_width)
        } else {
            None
        };
        let viewport = if editing {
            self.field_bounds[Field::RowEdit.index()]
                .get()
                .map(|bounds| f32::from(bounds.size.width))
        } else {
            None
        };
        let offset = if editing {
            let offset =
                ui::caret_scroll_offset(self.row_scroll.get(), caret_x, text_width, viewport);
            self.row_scroll.set(offset);
            offset
        } else {
            0.
        };
        let bounds_cell = self.field_bounds[Field::RowEdit.index()].clone();
        let mut inner = div()
            .relative()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .font_family(::ui::theme::font::MONO)
            .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
            .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
            .text_color(if shown.is_empty() {
                theme.placeholder
            } else if enabled {
                theme.text
            } else {
                theme.text_muted
            });
        if editing {
            inner = inner.child(
                canvas(
                    move |bounds, _, _| bounds_cell.set(Some(bounds)),
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        }
        inner = inner.child(div().relative().ml(px(-offset)).whitespace_nowrap().child(
            if shown.is_empty() {
                gpui::StyledText::new(placeholder.to_string())
            } else {
                ::ui::highlighted_text_selected(&theme, shown, Some(&known_vars), selection)
            },
        ));
        if let Some(caret_x) = caret_x {
            inner = inner.child(
                div()
                    .absolute()
                    .left(px(caret_x - offset))
                    .top(px(0.))
                    .w(px(2.))
                    .h(theme.line(::ui::theme::typography::BODY_SMALL))
                    .bg(theme.primary),
            );
        }
        let hover_bg = theme.surface_container_low;
        let focus_bg = ::ui::theme::mix(
            theme.surface_container_low,
            theme.text,
            ::ui::theme::state_layer::FOCUS,
        );
        let primary = theme.primary;
        let mut element = div()
            .id(format!(
                "kv-cell-{}-{index}-{}",
                kind.id_suffix(),
                if cell == KvCell::Key { "key" } else { "value" }
            ))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .px_2()
            .border_r_1()
            .border_color(if editing {
                theme.primary
            } else {
                theme.divider
            })
            .cursor_text()
            .tab_index(0)
            .hover(move |style| style.bg(hover_bg))
            .focus_visible(move |style| style.bg(focus_bg).border_color(primary))
            .child(inner);
        if editing {
            element = element.bg(theme.surface_container_low);
        }
        element
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.activate_kv_cell(kind, index, cell, Some(event), window, cx);
                }),
            )
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    this.activate_kv_cell(kind, index, cell, None, window, cx);
                }
            }))
    }

    /// Klik sel grid: mulai edit di tempat (buffer = isi sel),
    /// atau tempatkan kursor/seleksi bila sel itu sudah diedit.
    pub(crate) fn activate_kv_cell(
        &mut self,
        kind: KvKind,
        index: usize,
        cell: KvCell,
        event: Option<&MouseDownEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.row_edit_target == Some((kind, index))
            && self.row_edit_cell == cell
            && self.active == Field::RowEdit
        {
            if let Some(event) = event {
                self.on_field_mouse_down(Field::RowEdit, event, window, cx);
            }
            return;
        }
        let mut index = index;
        // Baris kosong yang ditinggalkan (baru ditambah lalu
        // klik sel lain) dibuang agar tidak ikut terkirim.
        if let Some((old_kind, old_index)) = self.row_edit_target {
            if old_kind == kind && old_index != index {
                let lines = self.kv_lines_mut(kind);
                if let Some(line) = lines.get(old_index) {
                    let (_, key, value) = split_kv_line(kind, line);
                    if key.is_empty() && value.is_empty() {
                        self.delete_kv_line(kind, old_index);
                        if old_index < index {
                            index -= 1;
                        }
                    }
                }
            }
        }
        let lines = self.kv_lines_mut(kind);
        let Some(line) = lines.get(index).cloned() else {
            return;
        };
        let same_row = self.row_edit_target == Some((kind, index));
        let (_, key, value) = split_kv_line(kind, &line);
        self.row_edit_text = if cell == KvCell::Key { key } else { value };
        if !same_row {
            self.row_edit_original = line;
        }
        self.row_edit_target = Some((kind, index));
        self.row_edit_cell = cell;
        self.row_scroll.set(0.);
        self.active = Field::RowEdit;
        self.cursor = TextCursor::at_end(&self.row_edit_text);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Tambah baris: mode tabel langsung mengedit sel kunci
    /// baris kosong baru; mode teks menambah baris contoh.
    pub(crate) fn add_kv_row(&mut self, kind: KvKind, window: &mut Window, cx: &mut Context<Self>) {
        if !self.table_mode {
            let target = self.kv_text_mut(kind);
            if !target.is_empty() && !target.ends_with('\n') {
                target.push('\n');
            }
            target.push_str(match kind {
                KvKind::Params => "kunci=nilai",
                KvKind::Headers => "X-Header: nilai",
                KvKind::Vars => "nama=nilai",
            });
            self.dirty = true;
            cx.emit(EditorEvent::Changed);
            cx.notify();
            return;
        }
        // Baris kosong yang sedang diedit dibuang dulu agar
        // tidak menumpuk baris kosong.
        if let Some((old_kind, old_index)) = self.row_edit_target {
            if old_kind == kind {
                let lines = self.kv_lines_mut(kind);
                if let Some(line) = lines.get(old_index) {
                    let (_, key, value) = split_kv_line(kind, line);
                    if key.is_empty() && value.is_empty() {
                        self.delete_kv_line(kind, old_index);
                    }
                }
            }
        }
        let mut lines = self.kv_lines_mut(kind);
        lines.push(join_kv_line(kind, true, "", ""));
        let index = lines.len() - 1;
        self.set_kv_lines(kind, &lines);
        self.row_edit_text = String::new();
        self.row_edit_original = join_kv_line(kind, true, "", "");
        self.row_edit_target = Some((kind, index));
        self.row_edit_cell = KvCell::Key;
        self.row_scroll.set(0.);
        self.active = Field::RowEdit;
        self.cursor = TextCursor::at_end("");
        self.dirty = true;
        cx.emit(EditorEvent::Changed);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Tulis buffer sel aktif balik ke barisnya (tiap ketikan),
    /// mempertahankan sel sebelah + status aktif/nonaktif.
    pub(crate) fn sync_row_edit(&mut self) {
        let Some((kind, index)) = self.row_edit_target else {
            return;
        };
        let separator = if kind == KvKind::Headers { ':' } else { '=' };
        let mut clean: String = self
            .row_edit_text
            .chars()
            .filter(|ch| *ch != '\n' && *ch != '\r')
            .collect();
        if self.row_edit_cell == KvCell::Key {
            clean.retain(|ch| ch != separator);
        }
        if clean != self.row_edit_text {
            self.cursor.caret = self.cursor.caret.min(clean.len());
            self.row_edit_text = clean;
        }
        let mut lines = self.kv_lines_mut(kind);
        let Some(line) = lines.get(index).cloned() else {
            return;
        };
        let (enabled, key, value) = split_kv_line(kind, &line);
        let (key, value) = match self.row_edit_cell {
            KvCell::Key => (self.row_edit_text.clone(), value),
            KvCell::Value => (key, self.row_edit_text.clone()),
        };
        lines[index] = join_kv_line(kind, enabled, &key, &value);
        self.set_kv_lines(kind, &lines);
    }

    /// Selesai edit sel (Enter): baris yang masih kosong
    /// dibuang, fokus kembali ke field tab KV.
    pub(crate) fn finish_row_edit(&mut self) {
        if let Some((kind, index)) = self.row_edit_target.take() {
            let lines = self.kv_lines_mut(kind);
            if let Some(line) = lines.get(index) {
                let (_, key, value) = split_kv_line(kind, line);
                if key.is_empty() && value.is_empty() {
                    self.delete_kv_line(kind, index);
                }
            }
            self.active = match kind {
                KvKind::Params => Field::Params,
                KvKind::Headers => Field::Headers,
                KvKind::Vars => Field::Vars,
            };
            let text = self.field_text(self.active).to_string();
            self.cursor = TextCursor::at_end(&text);
        }
    }

    /// Batal edit sel (Escape): baris dipulihkan seperti
    /// sebelum sel pertama kali diklik.
    pub(crate) fn cancel_row_edit(&mut self) {
        if let Some((kind, index)) = self.row_edit_target.take() {
            let mut lines = self.kv_lines_mut(kind);
            if index < lines.len() {
                lines[index].clone_from(&self.row_edit_original);
                self.set_kv_lines(kind, &lines);
            }
            self.active = match kind {
                KvKind::Params => Field::Params,
                KvKind::Headers => Field::Headers,
                KvKind::Vars => Field::Vars,
            };
            let text = self.field_text(self.active).to_string();
            self.cursor = TextCursor::at_end(&text);
        }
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
            match self.row_edit_target {
                Some((target_kind, target_index)) if target_kind == kind => {
                    if target_index == index {
                        self.row_edit_target = None;
                    } else if target_index > index {
                        self.row_edit_target = Some((kind, target_index - 1));
                    }
                }
                _ => {}
            }
            self.set_kv_lines(kind, &lines);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{join_kv_line, split_kv_line, KvKind};

    #[test]
    fn pisah_gabung_baris_kv() {
        assert_eq!(
            split_kv_line(KvKind::Params, "q=halo dunia"),
            (true, "q".into(), "halo dunia".into())
        );
        assert_eq!(
            split_kv_line(KvKind::Params, "# token=abc=def"),
            (false, "token".into(), "abc=def".into())
        );
        assert_eq!(
            split_kv_line(KvKind::Headers, "X-Token: a:b"),
            (true, "X-Token".into(), "a:b".into())
        );
        assert_eq!(join_kv_line(KvKind::Headers, false, "X-A", "1"), "# X-A: 1");
        assert_eq!(join_kv_line(KvKind::Params, true, "", ""), "=");
        let (enabled, key, value) = split_kv_line(KvKind::Vars, "nama=nilai");
        assert_eq!(
            join_kv_line(KvKind::Vars, enabled, &key, &value),
            "nama=nilai"
        );
    }
}
