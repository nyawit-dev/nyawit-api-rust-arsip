//! Akar render editor: grup URL bar, overlay variabel
//! `{{...}}` (tidak menggeser layout), strip sub-tab, dan
//! isi tab (mengisi panel atau scroll, tergantung tab).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

/// Nama variabel yang nilainya tidak boleh tampil di preview/
/// saran (token, kata sandi, kunci, kredensial, sesi).
pub(crate) fn is_secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        "token",
        "secret",
        "password",
        "passwd",
        "credential",
        "private",
        "apikey",
        "api_key",
        "api-key",
        "session",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// Preview nilai variabel untuk saran: rahasia disamarkan,
/// nilai panjang dipotong ellipsis.
fn masked_preview(name: &str, preview: &str) -> String {
    const MAX: usize = 28;
    if is_secret_name(name) {
        return "••••••".to_string();
    }
    if preview.chars().count() > MAX {
        let cut: String = preview.chars().take(MAX).collect();
        format!("{cut}…")
    } else {
        preview.to_string()
    }
}

impl EventEmitter<EditorEvent> for EditorView {}

impl Render for EditorView {
    #[allow(clippy::too_many_lines)]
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
        let var_overlay = self.render_variable_overlay(cx);
        let tab_content = self.render_tab_content(cx);
        let content = if self.tab_fills_pane() {
            // Editor mengisi sisa tinggi panel; scroll ada di
            // dalam field-nya sendiri, bukan scroll luar.
            div()
                .id("editor-tab-fill")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .w_full()
                .child(tab_content)
        } else {
            div()
                .id("editor-tab-scroll")
                .flex_1()
                .min_h_0()
                .min_w_0()
                .w_full()
                .overflow_y_scroll()
                .child(tab_content)
        };

        div()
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
                            &self.url_scroll,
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
                        )
                        .on_key_down(cx.listener(
                            |this, event: &KeyDownEvent, _, cx| {
                                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                    cx.stop_propagation();
                                    cx.emit(EditorEvent::Send(Box::new(this.build_request())));
                                }
                            },
                        )),
                    ),
            )
            .children(var_overlay)
            .child(div().flex_none().child(self.render_tabs(cx)))
            .child(content)
    }
}

impl EditorView {
    /// Popover pintar `{{variabel}}` sebagai overlay di bawah
    /// field URL: autocomplete saat mengetik `{{...` dan
    /// preview URL hasil substitusi bila URL mengandung
    /// `{{...}}`. Overlay deferred, jadi tab strip + isi tab
    /// tidak pernah bergeser saat popover muncul/hilang.
    /// Nilai variabel rahasia disamarkan di saran maupun
    /// preview.
    #[allow(clippy::too_many_lines)]
    fn render_variable_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let active_text = self.field_text(self.active).to_string();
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
        let bounds = self.field_bounds[Field::Url.index()].get()?;

        let mut bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .w_full()
            .min_w_0();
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
            bar = bar.child(ui::caption(&theme, "Sisipkan {{variabel}}:", theme.primary));
            if matches.is_empty() {
                bar = bar.child(ui::caption(
                    &theme,
                    "Belum ada variabel yang cocok. Tambah di tab Vars, Env, atau Global.",
                    theme.text_muted,
                ));
            }
            for (index, (name, preview)) in matches.into_iter().enumerate() {
                let name_insert = name.clone();
                let label = if preview.is_empty() {
                    format!("{{{{{name}}}}}")
                } else {
                    format!("{{{{{name}}}}} = {}", masked_preview(&name, &preview))
                };
                bar = bar.child(
                    components::chip_sized(
                        &theme,
                        ("var-suggest", index),
                        Some(Icon::Code),
                        label,
                        false,
                        components::ControlSize::Sm,
                        false,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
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
                            this.sync_active_buffer();
                            this.auto_body_kind_if_needed();
                            this.dirty = true;
                            cx.emit(EditorEvent::Changed);
                        }
                        window.focus(&this.focus, cx);
                        cx.notify();
                    })),
                );
            }
        } else if url_has_var {
            let (resolved, missing) = self.preview_url_vars();
            let text = if missing.is_empty() {
                format!("URL hasil substitusi: {resolved}")
            } else {
                format!(
                    "URL hasil substitusi: {resolved}  (belum terdefinisi: {})",
                    missing.join(", ")
                )
            };
            bar = bar.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(::ui::theme::font::MONO)
                    .text_size(theme.text(::ui::theme::typography::LABEL_SMALL))
                    .line_height(theme.line(::ui::theme::typography::LABEL_SMALL))
                    .text_color(if missing.is_empty() {
                        theme.success
                    } else {
                        theme.warning
                    })
                    .child(gpui::SharedString::from(text)),
            );
        }
        let panel = components::menu_panel_sized(&theme, Some(320.), Some(560.), None)
            .id("var-bar")
            .child(bar);
        Some(
            components::overlay_menu(bounds, components::OverlayPlacement::BelowStart, panel)
                .into_any_element(),
        )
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
                    // Nilai rahasia tidak ditampilkan di preview.
                    if is_secret_name(name) {
                        out.push_str("••••••");
                    } else {
                        out.push_str(&val);
                    }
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

#[cfg(test)]
mod tests {
    use super::{is_secret_name, masked_preview};

    #[test]
    fn preview_rahasia_disamarkan() {
        assert!(is_secret_name("access_token"));
        assert!(is_secret_name("clientSecret"));
        assert!(is_secret_name("DB_PASSWORD"));
        assert!(!is_secret_name("baseUrl"));
        assert_eq!(masked_preview("token", "abc123"), "••••••");
        assert_eq!(
            masked_preview("baseUrl", "https://api.id"),
            "https://api.id"
        );
        assert!(masked_preview("nama", &"x".repeat(40)).ends_with('…'));
    }
}
