//! feature-environments: pilih environment aktif, buat/edit variabel.
//!
//! Format edit: baris pertama `nama: <nama>`, lalu `kunci=nilai`
//! per baris. Shell menyimpan lewat event `Save`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::Icon;
use ::ui::Theme;
use domain::models::{EnvScope, Environment};
use gpui::{
    div, prelude::*, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, Window,
};

mod ui;

pub enum EnvironmentsEvent {
    Activate(Option<String>),
    Save(Environment),
    Delete(String),
}

pub struct EnvironmentsView {
    theme: Theme,
    environments: Vec<Environment>,
    active: Option<String>,
    edit_text: String,
    editing: bool,
    focus: FocusHandle,
}

impl EnvironmentsView {
    /// Ganti style tema live dari shell (Settings): tema baru
    /// membawa palet + kontrak komponen style terpilih.
    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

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
            edit_text: String::new(),
            editing: false,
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

    fn start_edit(&mut self, env: Option<&Environment>) {
        self.editing = true;
        self.edit_text = match env {
            Some(env) => {
                let mut text = format!("nama: {}\nscope: {}\n", env.name, env.scope.label());
                for (key, value) in &env.variables {
                    // Awalan `!` menandai variabel secret (dimask
                    // di log/UI); nilai asli hanya tampil di editor
                    // ini milik pengguna sendiri.
                    let marker = if env.secrets.iter().any(|secret| secret == key) {
                        "!"
                    } else {
                        ""
                    };
                    let _ = writeln!(text, "{marker}{key}={value}");
                }
                text.trim_end().to_string()
            }
            None => "nama: baru\nscope: workspace\nbaseUrl=https://".to_string(),
        };
    }

    fn parse_edit(&self) -> Option<Environment> {
        let mut name = String::new();
        let mut scope = EnvScope::Workspace;
        let mut variables = BTreeMap::new();
        let mut secrets = Vec::new();
        for line in self.edit_text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("nama:") {
                name = rest.trim().to_string();
            } else if let Some(rest) = line.strip_prefix("scope:") {
                scope = EnvScope::from_label(rest);
            } else if let Some((key, value)) = line.split_once('=') {
                let (secret, key) = match key.trim().strip_prefix('!') {
                    Some(stripped) => (true, stripped.trim()),
                    None => (false, key.trim()),
                };
                if !key.is_empty() {
                    variables.insert(key.to_string(), value.trim().to_string());
                    if secret {
                        secrets.push(key.to_string());
                    }
                }
            }
        }
        if name.is_empty() {
            None
        } else {
            Some(Environment {
                name,
                variables,
                secrets,
                scope,
            })
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.editing {
            return;
        }
        match event.keystroke.key.as_str() {
            "backspace" => {
                self.edit_text.pop();
            }
            "enter" => self.edit_text.push('\n'),
            "escape" => self.editing = false,
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    if !event.keystroke.modifiers.control && !event.keystroke.modifiers.platform {
                        self.edit_text.push_str(text);
                    }
                }
            }
        }
        cx.notify();
    }
}

impl EventEmitter<EnvironmentsEvent> for EnvironmentsView {}

impl Render for EnvironmentsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let mut column = div()
            .flex()
            .flex_col()
            .gap_2()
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
                    .child(ui::section_title(&theme, "Environments"))
                    .child(
                        components::button(
                            &theme,
                            "env-new",
                            ButtonVariant::Tonal,
                            Some(Icon::Plus),
                            "Baru",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.start_edit(None);
                                window.focus(&this.focus, cx);
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(
                ui::environment_row(
                    &theme,
                    "env-none",
                    "Tanpa environment".to_string(),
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
            let env_clone = env.clone();
            column = column.child(
                ui::environment_row(
                    &theme,
                    ("env", index),
                    format!("{} ({})", name, env.scope.label()),
                    self.active.as_deref() == Some(name.as_str()),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        if this.active.as_deref() == Some(name.as_str()) {
                            // Klik kedua pada yang aktif: edit variabelnya.
                            this.start_edit(Some(&env_clone));
                            window.focus(&this.focus, cx);
                        } else {
                            this.active = Some(name.clone());
                            cx.emit(EnvironmentsEvent::Activate(Some(name.clone())));
                        }
                        cx.notify();
                    }),
                ),
            );
        }

        if self.environments.is_empty() && !self.editing {
            column = column.child(components::empty_state(
                &theme,
                Icon::Globe,
                "Belum ada environment",
                "Buat environment untuk variabel {{baseUrl}} dan secret.",
            ));
        }
        if self.editing {
            column = column.child(self.render_edit_panel(cx));
        }
        components::scroll_area("env-scroll", 560., column)
    }
}

impl EnvironmentsView {
    fn render_edit_panel(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(components::filled_text_field(&theme, "env-edit", &{
                let mut spec = TextField::new("Edit environment", &self.edit_text, true);
                spec.leading = Some(Icon::Globe);
                spec.supporting = Some(
                    "nama: x, scope: workspace|global, lalu kunci=nilai (!kunci = secret); Esc batal",
                );
                spec
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        components::button(
                            &theme,
                            "env-save",
                            ButtonVariant::Filled,
                            Some(Icon::Save),
                            "Simpan",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                if let Some(env) = this.parse_edit() {
                                    this.editing = false;
                                    cx.emit(EnvironmentsEvent::Save(env));
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "env-delete",
                            ButtonVariant::Outlined,
                            Some(Icon::Trash),
                            "Hapus",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                if let Some(env) = this.parse_edit() {
                                    this.editing = false;
                                    cx.emit(EnvironmentsEvent::Delete(env.name));
                                }
                                cx.notify();
                            }),
                        ),
                    ),
            )
    }
}
