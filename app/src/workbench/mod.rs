//! Workbench: tab dokumen, URL bar, editor sub-tab, response.
use gpui::{div, prelude::*, px, AnyElement, Context, Entity};
use ui::{Badge, Button, ButtonVariant, Chip, EmptyState, IconButton, Tab, TextField, Tone};

use crate::shell::{click, method_color, EditorTab, FocusField, Overlay, Shell};

#[allow(clippy::too_many_lines)]
pub(crate) fn workbench(
    shell: &Shell,
    entity: &Entity<Shell>,
    _cx: &mut Context<Shell>,
) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    let mut tabs = div()
        .flex()
        .flex_row()
        .items_end()
        .gap(px(theme.spacing.xs))
        .h(px(theme.metrics.tab_height))
        .px(px(theme.spacing.md))
        .bg(c.app_bg)
        .overflow_hidden();
    if !shell.sidebar_open {
        tabs = tabs.child(
            IconButton::new("sidebar-open", "☰")
                .tooltip("Buka sidebar (Ctrl+B)")
                .on_click(click(entity, |shell, cx| {
                    shell.sidebar_open = true;
                    cx.notify();
                })),
        );
    }
    for (index, doc) in shell.store.documents.documents().iter().enumerate() {
        let active = shell.store.documents.active_index() == Some(index);
        tabs = tabs.child(
            Tab::new(format!("tab-{index}"), doc.title().to_string())
                .glyph(doc.request.method.to_string())
                .glyph_color(method_color(&theme, doc.request.method))
                .dirty(doc.dirty)
                .selected(active)
                .on_click(click(entity, move |shell, cx| {
                    shell.apply_editor_to_document();
                    let _ = shell.store.documents.activate(index);
                    shell.sync_editor_from_document();
                    cx.notify();
                }))
                .on_close(click(entity, move |shell, cx| {
                    let _ = shell.store.documents.close(index);
                    shell.sync_editor_from_document();
                    cx.notify();
                })),
        );
    }
    tabs = tabs.child(
        IconButton::new("tab-new", "+")
            .tooltip("Tab baru (Ctrl+T)")
            .on_click(click(entity, super::shell::Shell::new_tab)),
    );

    let Some(request) = shell.active_request().cloned() else {
        return div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(c.panel_bg)
            .child(tabs)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(EmptyState::new(
                        "wb-empty",
                        "Tidak ada request terbuka",
                        "Pilih request dari koleksi, atau buat tab baru dengan Ctrl+T.",
                    )),
            )
            .into_any_element();
    };

    let env_label = shell
        .store
        .collections
        .active_environment_name()
        .unwrap_or("Tanpa env")
        .to_string();
    let url_bar = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(theme.spacing.md))
        .px(px(theme.spacing.xl))
        .py(px(theme.spacing.md))
        .child(
            Button::new("method", format!("{} ▾", request.method))
                .variant(ButtonVariant::Secondary)
                .tooltip("Pilih metode HTTP")
                .on_click(click(entity, |shell, cx| {
                    shell.overlay = Overlay::MethodMenu;
                    cx.notify();
                })),
        )
        .child(
            div().flex_1().min_w_0().child(
                TextField::new("url", shell.url.clone())
                    .placeholder("https://api.contoh.com/endpoint")
                    .mono(true)
                    .known_variables(shell.known_variables())
                    .focused(shell.focus == FocusField::Url)
                    .on_click(click(entity, |shell, cx| {
                        shell.focus = FocusField::Url;
                        cx.notify();
                    })),
            ),
        )
        .child(
            Chip::new("env-chip", format!("⬢ {env_label}"))
                .tooltip("Pilih environment")
                .on_click(click(entity, |shell, cx| {
                    shell.overlay = Overlay::EnvMenu;
                    cx.notify();
                })),
        )
        .child(
            Button::new("save", "Simpan")
                .variant(ButtonVariant::Ghost)
                .tooltip("Simpan request (Ctrl+S)")
                .on_click(click(entity, super::shell::Shell::save_active)),
        )
        .child(
            Button::new(
                "send",
                if shell.sending {
                    "Mengirim…"
                } else {
                    "Kirim"
                },
            )
            .variant(ButtonVariant::Primary)
            .glyph("➤")
            .loading(shell.sending)
            .tooltip("Kirim request (Ctrl+Enter)")
            .on_click(click(entity, super::shell::Shell::send)),
        );

    let mut sub_tabs = div()
        .flex()
        .flex_row()
        .gap(px(theme.spacing.sm))
        .px(px(theme.spacing.xl))
        .pb(px(theme.spacing.md));
    for (tab, label) in [
        (EditorTab::Params, "Params"),
        (EditorTab::Headers, "Headers"),
        (EditorTab::Body, "Body"),
        (EditorTab::Auth, "Auth"),
        (EditorTab::Docs, "Docs"),
    ] {
        sub_tabs = sub_tabs.child(
            Chip::new(format!("sub-{label}"), label)
                .selected(shell.editor_tab == tab)
                .on_click(click(entity, move |shell, cx| {
                    shell.editor_tab = tab;
                    cx.notify();
                })),
        );
    }

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .bg(c.panel_bg)
        .child(tabs)
        .child(url_bar)
        .child(sub_tabs)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("editor-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .px(px(theme.spacing.xl))
                        .child(editor_body(shell, entity, &request)),
                )
                .child(response_panel(shell, entity)),
        )
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn editor_body(
    shell: &Shell,
    entity: &Entity<Shell>,
    request: &domain::models::ApiRequest,
) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    match shell.editor_tab {
        EditorTab::Params => kv_editor(
            shell,
            entity,
            request
                .query_params
                .iter()
                .map(|kv| (kv.key.clone(), kv.value.clone(), kv.enabled))
                .collect::<Vec<_>>()
            .as_slice(),
            "param",
        ),
        EditorTab::Headers => kv_editor(
            shell,
            entity,
            request
                .headers
                .iter()
                .map(|h| (h.name.clone(), h.value.clone(), true))
                .collect::<Vec<_>>()
            .as_slice(),
            "header",
        ),
        EditorTab::Body => div()
            .flex()
            .flex_col()
            .gap(px(theme.spacing.md))
            .child(
                div()
                    .text_size(px(theme.type_scale.small))
                    .text_color(c.text_muted)
                    .child("Body JSON / teks — variabel {{nama}} disorot. Klik lalu ketik; Enter baris baru."),
            )
            .child(
                TextField::new("body", shell.body.clone())
                    .placeholder("{\"nama\": \"{{nama}}\"}")
                    .mono(true)
                    .known_variables(shell.known_variables())
                    .focused(shell.focus == FocusField::Body)
                    .on_click(click(entity, |shell, cx| {
                        shell.focus = FocusField::Body;
                        cx.notify();
                    })),
            )
            .into_any_element(),
        EditorTab::Auth => {
            let label = match &request.auth {
                domain::models::Auth::None => "Tanpa auth".to_string(),
                domain::models::Auth::Inherit => "Ikut koleksi/folder".to_string(),
                domain::models::Auth::Bearer { .. } => "Bearer token".to_string(),
                domain::models::Auth::Basic { username, .. } => {
                    format!("Basic · {username}")
                }
                domain::models::Auth::ApiKey { key, .. } => format!("API key · {key}"),
                _ => "Auth lanjutan (dari import)".to_string(),
            };
            div()
                .flex()
                .flex_col()
                .gap(px(theme.spacing.md))
                .child(Badge::new("auth-badge", label).tone(Tone::Accent))
                .child(
                    div()
                        .text_size(px(theme.type_scale.small))
                        .text_color(c.text_secondary)
                        .child("Auth dari import dipertahankan apa adanya saat kirim. Penyunting auth lengkap masuk ronde berikutnya."),
                )
                .into_any_element()
        }
        EditorTab::Docs => div()
            .text_size(px(theme.type_scale.body))
            .text_color(c.text_secondary)
            .child(if request.docs.is_empty() {
                "Belum ada dokumentasi untuk request ini.".to_string()
            } else {
                request.docs.clone()
            })
            .into_any_element(),
    }
}

#[allow(clippy::too_many_lines)]
fn kv_editor(
    shell: &Shell,
    entity: &Entity<Shell>,
    rows: &[(String, String, bool)],
    kind: &'static str,
) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    let mut column = div().flex().flex_col().gap(px(theme.spacing.xs));
    if rows.is_empty() {
        column = column.child(
            div()
                .py(px(theme.spacing.lg))
                .text_size(px(theme.type_scale.small))
                .text_color(c.text_muted)
                .child(format!("Belum ada {kind}. Tambah baris di bawah.")),
        );
    }
    for (index, (key, value, enabled)) in rows.iter().enumerate() {
        let selected = shell.kv_index == Some(index);
        column = column.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.md))
                .h(px(32.0))
                .px(px(theme.spacing.md))
                .rounded(px(theme.radius.md))
                .bg(if selected { c.selected_bg } else { c.surface })
                .border_1()
                .border_color(c.border_subtle)
                .child(
                    div()
                        .w(px(220.0))
                        .truncate()
                        .text_size(px(theme.type_scale.small))
                        .text_color(if *enabled { c.text } else { c.text_muted })
                        .child(key.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_size(px(theme.type_scale.small))
                        .text_color(c.text_secondary)
                        .child(value.clone()),
                )
                .child(
                    IconButton::new(format!("kv-edit-{kind}-{index}"), "✎")
                        .tooltip("Sunting baris")
                        .on_click(click(entity, move |shell, cx| {
                            shell.kv_index = Some(index);
                            if let Some(request) = shell.active_request().cloned() {
                                let (k, v) = if kind == "param" {
                                    request
                                        .query_params
                                        .get(index)
                                        .map_or_default(|kv| (kv.key.clone(), kv.value.clone()))
                                } else {
                                    request
                                        .headers
                                        .get(index)
                                        .map_or_default(|h| (h.name.clone(), h.value.clone()))
                                };
                                shell.kv_key.set_value(k);
                                shell.kv_value.set_value(v);
                            }
                            shell.focus = FocusField::KvKey;
                            cx.notify();
                        })),
                )
                .child(
                    IconButton::new(format!("kv-del-{kind}-{index}"), "×")
                        .tooltip("Hapus baris")
                        .danger(true)
                        .on_click(click(entity, move |shell, cx| {
                            shell.delete_kv(kind, index);
                            cx.notify();
                        })),
                ),
        );
    }
    column
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(theme.spacing.md))
                .pt(px(theme.spacing.md))
                .child(
                    div().w(px(220.0)).child(
                        TextField::new(format!("kv-key-{kind}"), shell.kv_key.clone())
                            .placeholder("Kunci")
                            .mono(true)
                            .highlight_variables(false)
                            .focused(shell.focus == FocusField::KvKey)
                            .on_click(click(entity, |shell, cx| {
                                shell.focus = FocusField::KvKey;
                                cx.notify();
                            })),
                    ),
                )
                .child(
                    div().flex_1().child(
                        TextField::new(format!("kv-value-{kind}"), shell.kv_value.clone())
                            .placeholder("Nilai — boleh {{variabel}}")
                            .mono(true)
                            .known_variables(shell.known_variables())
                            .focused(shell.focus == FocusField::KvValue)
                            .on_click(click(entity, |shell, cx| {
                                shell.focus = FocusField::KvValue;
                                cx.notify();
                            })),
                    ),
                )
                .child(
                    Button::new(format!("kv-add-{kind}"), "Tambah / Simpan baris").on_click(click(
                        entity,
                        move |shell, cx| {
                            shell.upsert_kv(kind);
                            cx.notify();
                        },
                    )),
                ),
        )
        .into_any_element()
}

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn upsert_kv(&mut self, kind: &str) {
        let key = self.kv_key.value().trim().to_string();
        let value = self.kv_value.value().to_string();
        if key.is_empty() {
            self.status = "Kunci tidak boleh kosong".to_string();
            return;
        }
        let Some(index) = self.store.documents.active_index() else {
            return;
        };
        let Some(doc) = self.store.documents.get(index).cloned() else {
            return;
        };
        let mut request = doc.request;
        if kind == "param" {
            if let Some(i) = self.kv_index {
                if let Some(kv) = request.query_params.get_mut(i) {
                    kv.key = key;
                    kv.value = value;
                }
            } else {
                request
                    .query_params
                    .push(domain::models::KeyValue::new(key, value));
            }
        } else if let Some(i) = self.kv_index {
            if let Some(header) = request.headers.get_mut(i) {
                header.name = key;
                header.value = value;
            }
        } else {
            request
                .headers
                .push(domain::models::Header::new(key, value));
        }
        let _ = self.store.documents.update_request(index, request);
        self.kv_key.set_value(String::new());
        self.kv_value.set_value(String::new());
        self.kv_index = None;
        self.status = "Baris disimpan ke dokumen (Ctrl+S untuk ke koleksi)".to_string();
    }

    #[allow(clippy::too_many_lines)]
    pub(crate) fn delete_kv(&mut self, kind: &str, row: usize) {
        let Some(index) = self.store.documents.active_index() else {
            return;
        };
        let Some(doc) = self.store.documents.get(index).cloned() else {
            return;
        };
        let mut request = doc.request;
        if kind == "param" {
            if row < request.query_params.len() {
                request.query_params.remove(row);
            }
        } else if row < request.headers.len() {
            request.headers.remove(row);
        }
        let _ = self.store.documents.update_request(index, request);
        self.kv_index = None;
    }
}

#[allow(clippy::too_many_lines)]
fn response_panel(shell: &Shell, _entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    let header: AnyElement = if let Some(error) = &shell.response_error {
        Badge::new("resp-error", format!("Gagal: {error}"))
            .tone(Tone::Danger)
            .into_any_element()
    } else if let Some(response) = &shell.response {
        div()
            .flex()
            .flex_row()
            .gap(px(theme.spacing.md))
            .items_center()
            .child(Badge::new("resp-status", response.status.to_string()).tone(
                if response.is_success() {
                    Tone::Success
                } else {
                    Tone::Danger
                },
            ))
            .child(
                div()
                    .text_size(px(theme.type_scale.small))
                    .text_color(c.text_muted)
                    .child(format!(
                        "{} ms · {} B · {} header",
                        response.duration_ms,
                        response.size_bytes,
                        response.headers.len()
                    )),
            )
            .into_any_element()
    } else {
        div()
            .text_size(px(theme.type_scale.small))
            .text_color(c.text_muted)
            .child("Response — kirim request untuk melihat hasil.")
            .into_any_element()
    };
    let body = shell.response.as_ref().map_or_default(|r| r.body.clone());
    div()
        .flex()
        .flex_col()
        .h(px(260.0))
        .flex_none()
        .border_t_1()
        .border_color(c.border_subtle)
        .bg(c.app_bg)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .h(px(34.0))
                .px(px(theme.spacing.xl))
                .child(header),
        )
        .child(
            div()
                .id("response-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(theme.spacing.xl))
                .pb(px(theme.spacing.xl))
                .child(
                    div()
                        .font_family(theme.mono_font.clone())
                        .text_size(px(theme.type_scale.small))
                        .text_color(c.text_secondary)
                        .child(body),
                ),
        )
        .into_any_element()
}
