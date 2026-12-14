//! feature-environments: pilih environment aktif, buat/edit
//! variabel lewat editor terstruktur (nama + scope + baris
//! kunci/nilai/secret). Shell menyimpan lewat event `Save`.

use std::collections::BTreeMap;

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::{apply_text_key, Icon, TextCursor, TextKeyOutcome, Theme};
use domain::models::{EnvScope, Environment};
use gpui::{
    div, prelude::*, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, SharedString,
    Window,
};

mod ui;

pub enum EnvironmentsEvent {
    Activate(Option<String>),
    Save(Environment),
    Delete(String),
}

/// Field editor yang sedang aktif menerima ketikan.
#[derive(Clone, Copy, PartialEq)]
enum EditField {
    Name,
    VarKey(usize),
    VarValue(usize),
}

/// Satu baris variabel di editor: kunci, nilai, secret.
#[derive(Clone)]
struct VarRow {
    key: String,
    value: String,
    secret: bool,
}

pub struct EnvironmentsView {
    theme: Theme,
    environments: Vec<Environment>,
    active: Option<String>,
    editing: bool,
    edit_name: String,
    edit_scope: EnvScope,
    edit_vars: Vec<VarRow>,
    edit_field: EditField,
    edit_error: Option<String>,
    /// Nama environment yang menunggu konfirmasi hapus.
    confirm_delete: Option<String>,
    cursor: TextCursor,
    focus: FocusHandle,
}

impl EnvironmentsView {
    pub fn new(
        theme: Theme,
        environments: Vec<Environment>,
        active: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            theme,
            environments,
            active,
            editing: false,
            edit_name: String::new(),
            edit_scope: EnvScope::Workspace,
            edit_vars: Vec::new(),
            edit_field: EditField::Name,
            edit_error: None,
            confirm_delete: None,
            cursor: TextCursor::default(),
            focus: cx.focus_handle(),
        }
    }

    pub fn set_environments(
        &mut self,
        environments: Vec<Environment>,
        active: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.environments = environments;
        self.active = active;
        cx.notify();
    }

    #[allow(clippy::single_match_else)] // dua cabang inisialisasi editor
    fn start_edit(&mut self, env: Option<&Environment>) {
        self.editing = true;
        self.edit_error = None;
        self.confirm_delete = None;
        match env {
            Some(env) => {
                self.edit_name.clone_from(&env.name);
                self.edit_scope = env.scope;
                self.edit_vars = env
                    .variables
                    .iter()
                    .map(|(key, value)| VarRow {
                        key: key.clone(),
                        value: value.clone(),
                        secret: env.secrets.iter().any(|secret| secret == key),
                    })
                    .collect();
            }
            None => {
                self.edit_name = "baru".to_string();
                self.edit_scope = EnvScope::Workspace;
                self.edit_vars = vec![VarRow {
                    key: "baseUrl".to_string(),
                    value: "https://".to_string(),
                    secret: false,
                }];
            }
        }
        if self.edit_vars.is_empty() {
            self.edit_vars.push(VarRow {
                key: String::new(),
                value: String::new(),
                secret: false,
            });
        }
        self.edit_field = EditField::Name;
        self.cursor = TextCursor::at_end(&self.edit_name);
    }

    /// Validasi editor: nama wajib, kunci terisi wajib unik,
    /// baris kosong penuh diabaikan. Galat ditampilkan di
    /// panel (tidak lagi gagal diam-diam).
    fn build_environment(&self) -> Result<Environment, String> {
        build_environment(&self.edit_name, self.edit_scope, &self.edit_vars)
    }
}

/// Validasi murni editor terstruktur (nama + baris KV):
/// dipakai `save_edit`, dites langsung di bawah.
fn build_environment(
    edit_name: &str,
    edit_scope: EnvScope,
    edit_vars: &[VarRow],
) -> Result<Environment, String> {
    {
        let name = edit_name.trim().to_string();
        if name.is_empty() {
            return Err("Nama environment wajib diisi.".to_string());
        }
        let mut variables = BTreeMap::new();
        let mut secrets = Vec::new();
        for row in edit_vars {
            let key = row.key.trim();
            if key.is_empty() {
                if row.value.trim().is_empty() {
                    continue;
                }
                return Err("Ada nilai tanpa kunci; isi kuncinya atau kosongkan.".to_string());
            }
            if variables.contains_key(key) {
                return Err(format!("Kunci \"{key}\" dipakai lebih dari sekali."));
            }
            variables.insert(key.to_string(), row.value.trim().to_string());
            if row.secret {
                secrets.push(key.to_string());
            }
        }
        Ok(Environment {
            name,
            variables,
            secrets,
            scope: edit_scope,
        })
    }
}

impl EnvironmentsView {
    fn active_text_mut(&mut self) -> Option<&mut String> {
        match self.edit_field {
            EditField::Name => Some(&mut self.edit_name),
            EditField::VarKey(index) => self.edit_vars.get_mut(index).map(|row| &mut row.key),
            EditField::VarValue(index) => self.edit_vars.get_mut(index).map(|row| &mut row.value),
        }
    }

    fn display_value(&self, field: EditField, value: &str) -> String {
        if self.editing && self.edit_field == field {
            self.cursor.render_marked(value)
        } else {
            value.to_string()
        }
    }

    fn focus_field(&mut self, field: EditField, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_field = field;
        let text = self
            .active_text_mut()
            .map_or_else(String::new, |text| text.clone());
        self.cursor = TextCursor::at_end(&text);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.editing {
            if event.keystroke.key == "escape" && self.confirm_delete.is_some() {
                self.confirm_delete = None;
                cx.notify();
            }
            return;
        }
        let mut cursor = self.cursor;
        let outcome = {
            let Some(target) = self.active_text_mut() else {
                return;
            };
            apply_text_key(target, &mut cursor, event, false, cx)
        };
        self.cursor = cursor;
        self.edit_error = None;
        match outcome {
            TextKeyOutcome::Escape => self.editing = false,
            TextKeyOutcome::Submit => self.save_edit(cx),
            _ => {}
        }
        cx.notify();
    }

    fn save_edit(&mut self, cx: &mut Context<Self>) {
        match self.build_environment() {
            Ok(env) => {
                self.editing = false;
                self.edit_error = None;
                cx.emit(EnvironmentsEvent::Save(env));
            }
            Err(error) => self.edit_error = Some(error),
        }
        cx.notify();
    }
}

impl EventEmitter<EnvironmentsEvent> for EnvironmentsView {}

impl Render for EnvironmentsView {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        // Tanpa scroll bersarang: drawer yang scroll.
        let mut column = div()
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(ui::section_title(&theme, "Environment"))
                    .child(
                        components::button_sized(
                            &theme,
                            "env-new",
                            ButtonVariant::Tonal,
                            Some(Icon::Plus),
                            "Baru",
                            ::ui::ControlSize::Sm,
                            false,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.start_edit(None);
                            window.focus(&this.focus, cx);
                            cx.notify();
                        })),
                    ),
            )
            .child(
                ui::environment_row(
                    &theme,
                    "env-none",
                    "Tanpa environment".to_string(),
                    None,
                    None,
                    self.active.is_none(),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.active = None;
                        cx.emit(EnvironmentsEvent::Activate(None));
                        cx.notify();
                    }),
                ),
            );

        for (index, env) in self.environments.iter().enumerate() {
            let name = env.name.clone();
            let edit_name = env.name.clone();
            let delete_name = env.name.clone();
            let env_clone = env.clone();
            let is_active = self.active.as_deref() == Some(name.as_str());
            let group = format!("env-row-{index}");
            column = column.child(
                div()
                    .group(group.clone())
                    .flex()
                    .items_center()
                    .gap_1()
                    .w_full()
                    .min_w_0()
                    .child(
                        div().flex_1().min_w_0().child(
                            ui::environment_row(
                                &theme,
                                ("env", index),
                                name.clone(),
                                Some(env.scope.label()),
                                Some(env.variables.len()),
                                is_active,
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.active = Some(name.clone());
                                    cx.emit(EnvironmentsEvent::Activate(Some(name.clone())));
                                    cx.notify();
                                }),
                            ),
                        ),
                    )
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            ("env-edit", index),
                            Icon::Edit,
                            format!("Edit {edit_name}"),
                        )
                        .opacity(0.)
                        .group_hover(group.clone(), |style| style.opacity(1.))
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.start_edit(Some(&env_clone));
                                window.focus(&this.focus, cx);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            ("env-delete", index),
                            Icon::Trash,
                            format!("Hapus {delete_name}"),
                        )
                        .opacity(0.)
                        .group_hover(group, |style| style.opacity(1.))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.confirm_delete = Some(delete_name.clone());
                            cx.notify();
                        })),
                    ),
            );
            if self.confirm_delete.as_deref() == Some(env.name.as_str()) {
                let confirm_name = env.name.clone();
                column = column.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .px_2()
                        .child(
                            div()
                                .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                                .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                                .text_color(theme.error)
                                .child(SharedString::from(format!(
                                    "Hapus environment \"{}\"?",
                                    env.name
                                ))),
                        )
                        .child(
                            components::button_sized(
                                &theme,
                                ("env-delete-confirm", index),
                                ButtonVariant::Filled,
                                Some(Icon::Trash),
                                "Hapus",
                                ::ui::ControlSize::Sm,
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.confirm_delete = None;
                                    cx.emit(EnvironmentsEvent::Delete(confirm_name.clone()));
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            components::button_sized(
                                &theme,
                                ("env-delete-cancel", index),
                                ButtonVariant::Text,
                                Some(Icon::Close),
                                "Batal",
                                ::ui::ControlSize::Sm,
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.confirm_delete = None;
                                cx.notify();
                            })),
                        ),
                );
            }
        }

        if self.environments.is_empty() && !self.editing {
            column = column.child(components::empty_state_compact(
                &theme,
                Icon::Globe,
                "Belum ada environment",
                "Buat environment untuk variabel {{baseUrl}} dan secret.",
            ));
        }
        if self.editing {
            column = column.child(self.render_edit_panel(cx));
        }
        column
    }
}

impl EnvironmentsView {
    #[allow(clippy::too_many_lines)]
    fn render_edit_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let shown_name = self.display_value(EditField::Name, &self.edit_name);
        let mut panel = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .child(
                components::outlined_text_field(&theme, "env-edit-name", &{
                    let mut spec = TextField::new(
                        "Nama environment",
                        &shown_name,
                        self.edit_field == EditField::Name,
                    );
                    spec.leading = Some(Icon::Globe);
                    spec.compact = true;
                    spec.error = self.edit_error.is_some();
                    spec
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.focus_field(EditField::Name, window, cx);
                    }),
                ),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(
                        components::filter_chip(
                            &theme,
                            "env-scope-workspace",
                            "Workspace",
                            self.edit_scope == EnvScope::Workspace,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.edit_scope = EnvScope::Workspace;
                            cx.notify();
                        })),
                    )
                    .child(
                        components::filter_chip(
                            &theme,
                            "env-scope-global",
                            "Global",
                            self.edit_scope == EnvScope::Global,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.edit_scope = EnvScope::Global;
                            cx.notify();
                        })),
                    ),
            );
        for (index, row) in self.edit_vars.iter().enumerate() {
            let shown_key = self.display_value(EditField::VarKey(index), &row.key);
            let shown_value = self.display_value(EditField::VarValue(index), &row.value);
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .w_full()
                    .min_w_0()
                    .child(
                        div().flex_1().min_w_0().child(
                            components::outlined_text_field(
                                &theme,
                                format!("env-var-key-{index}"),
                                &{
                                    let mut spec = TextField::new(
                                        "Kunci",
                                        &shown_key,
                                        self.edit_field == EditField::VarKey(index),
                                    );
                                    spec.compact = true;
                                    spec
                                },
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    this.focus_field(EditField::VarKey(index), window, cx);
                                }),
                            ),
                        ),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            components::outlined_text_field(
                                &theme,
                                format!("env-var-value-{index}"),
                                &{
                                    let mut spec = TextField::new(
                                        "Nilai",
                                        &shown_value,
                                        self.edit_field == EditField::VarValue(index),
                                    );
                                    spec.compact = true;
                                    spec
                                },
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    this.focus_field(EditField::VarValue(index), window, cx);
                                }),
                            ),
                        ),
                    )
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            format!("env-var-secret-{index}"),
                            if row.secret { Icon::Lock } else { Icon::Eye },
                            if row.secret {
                                "Secret (dimask di log/UI); klik untuk melepas"
                            } else {
                                "Tandai sebagai secret"
                            },
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(row) = this.edit_vars.get_mut(index) {
                                row.secret = !row.secret;
                            }
                            cx.notify();
                        })),
                    )
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            format!("env-var-delete-{index}"),
                            Icon::Trash,
                            "Hapus variabel",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if index < this.edit_vars.len() {
                                this.edit_vars.remove(index);
                            }
                            if this.edit_vars.is_empty() {
                                this.edit_vars.push(VarRow {
                                    key: String::new(),
                                    value: String::new(),
                                    secret: false,
                                });
                            }
                            this.edit_field = EditField::Name;
                            cx.notify();
                        })),
                    ),
            );
        }
        panel = panel.child(
            components::button_sized(
                &theme,
                "env-var-add",
                ButtonVariant::Text,
                Some(Icon::Plus),
                "Tambah variabel",
                ::ui::ControlSize::Sm,
                false,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.edit_vars.push(VarRow {
                    key: String::new(),
                    value: String::new(),
                    secret: false,
                });
                let index = this.edit_vars.len() - 1;
                this.focus_field(EditField::VarKey(index), window, cx);
            })),
        );
        if let Some(error) = &self.edit_error {
            panel = panel.child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                    .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                    .text_color(theme.error)
                    .child(SharedString::from(error.clone())),
            );
        }
        panel.child(
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .child(
                    components::button_sized(
                        &theme,
                        "env-save",
                        ButtonVariant::Filled,
                        Some(Icon::Save),
                        "Simpan",
                        ::ui::ControlSize::Sm,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.save_edit(cx))),
                )
                .child(
                    components::button_sized(
                        &theme,
                        "env-cancel",
                        ButtonVariant::Text,
                        Some(Icon::Close),
                        "Batal (Esc)",
                        ::ui::ControlSize::Sm,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.editing = false;
                        this.edit_error = None;
                        cx.notify();
                    })),
                ),
        )
    }
}

impl ::ui::ThemedView for EnvironmentsView {
    fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }
}

#[cfg(test)]
mod tests {
    use super::{build_environment, VarRow};
    use domain::models::EnvScope;

    fn row(key: &str, value: &str, secret: bool) -> VarRow {
        VarRow {
            key: key.to_string(),
            value: value.to_string(),
            secret,
        }
    }

    #[test]
    fn editor_terstruktur_membangun_environment_dan_secret() {
        let env = build_environment(
            "  dev ",
            EnvScope::Workspace,
            &[
                row("baseUrl", "https://x", false),
                row("token", "abc", true),
                row("", "", false),
            ],
        )
        .expect("valid");
        assert_eq!(env.name, "dev");
        assert_eq!(env.variables.len(), 2);
        assert_eq!(env.secrets, vec!["token".to_string()]);
    }

    #[test]
    fn editor_invalid_menampilkan_galat() {
        assert!(build_environment(" ", EnvScope::Global, &[]).is_err());
        assert!(build_environment("dev", EnvScope::Global, &[row("", "nilai", false)]).is_err());
        assert!(build_environment(
            "dev",
            EnvScope::Global,
            &[row("a", "1", false), row("a", "2", false)]
        )
        .is_err());
    }
}
