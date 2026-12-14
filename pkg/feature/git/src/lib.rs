//! feature-git: Git Studio dasar (batch 7).
//!
//! Status/stage/commit/branch/pull/push/stash/log/diff/konflik
//! lewat git CLI sistem yang dijalankan shell (core); feature
//! ini hanya state UI + event. Batas: tanpa merge interaktif /
//! penampil konflik 3-arah (daftar konflik + diff saja).

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::{apply_text_key, Icon, TextCursor, TextKeyOutcome, Theme};
use domain::git::{GitBranch, GitStatus};
use gpui::{
    div, prelude::*, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, SharedString,
    Window,
};

/// Perintah Git Studio yang dijalankan shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitCommand {
    Refresh,
    Init,
    StageAll,
    Stage(String),
    UnstageAll,
    Commit(String),
    SwitchBranch(String),
    CreateBranch(String),
    Pull,
    Push,
    Stash,
    StashPop,
    StashList,
    Log,
    Diff(Option<String>, bool),
    Clone(String),
}

pub enum GitEvent {
    /// Jalankan perintah di folder repo `dir`.
    Run { dir: String, command: GitCommand },
    /// Minta shell membuka dialog pemilih folder repo native.
    PickDir,
    /// Minta shell membuka folder repo di file explorer.
    OpenDir(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    None,
    Dir,
    Commit,
    Branch,
    CloneUrl,
}

pub struct GitView {
    theme: Theme,
    dir_text: String,
    commit_text: String,
    branch_text: String,
    clone_url_text: String,
    status: Option<GitStatus>,
    branches: Vec<GitBranch>,
    output: Vec<String>,
    active: Field,
    cursor: TextCursor,
    focus: FocusHandle,
}

impl GitView {
    pub fn new(theme: Theme, dir: String, cx: &mut Context<Self>) -> Self {
        Self {
            theme,
            dir_text: dir,
            commit_text: String::new(),
            branch_text: String::new(),
            clone_url_text: String::new(),
            status: None,
            branches: Vec::new(),
            output: vec![
                "Git Studio: tekan Refresh untuk status repo folder data (atau ganti folder)."
                    .to_string(),
                "Token push/pull: env NYAWIT_GIT_TOKEN (tidak masuk log).".to_string(),
            ],
            active: Field::None,
            cursor: TextCursor::default(),
            focus: cx.focus_handle(),
        }
    }

    pub fn set_dir(&mut self, dir: String, cx: &mut Context<Self>) {
        self.dir_text = dir;
        if self.active == Field::Dir {
            self.cursor = TextCursor::at_end(&self.dir_text);
        }
        cx.notify();
    }

    /// Hasil dari shell sesudah menjalankan perintah git.
    pub fn set_result(
        &mut self,
        status: Option<GitStatus>,
        branches: Vec<GitBranch>,
        output: &str,
        cx: &mut Context<Self>,
    ) {
        if status.is_some() {
            self.status = status;
        }
        if !branches.is_empty() {
            self.branches = branches;
        }
        self.output = output.lines().map(str::to_string).collect();
        if self.output.is_empty() {
            self.output.push("(selesai tanpa keluaran)".to_string());
        }
        cx.notify();
    }

    fn run(&self, command: GitCommand, cx: &mut Context<Self>) {
        cx.emit(GitEvent::Run {
            dir: self.dir_text.trim().to_string(),
            command,
        });
    }

    fn active_text_mut(&mut self) -> Option<&mut String> {
        match self.active {
            Field::Dir => Some(&mut self.dir_text),
            Field::Commit => Some(&mut self.commit_text),
            Field::Branch => Some(&mut self.branch_text),
            Field::CloneUrl => Some(&mut self.clone_url_text),
            Field::None => None,
        }
    }

    fn field_text(&self, field: Field) -> &str {
        match field {
            Field::Dir => &self.dir_text,
            Field::Commit => &self.commit_text,
            Field::Branch => &self.branch_text,
            Field::CloneUrl => &self.clone_url_text,
            Field::None => "",
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let mut cursor = self.cursor;
        let outcome = if let Some(text) = self.active_text_mut() {
            apply_text_key(text, &mut cursor, event, false, cx)
        } else {
            return;
        };
        self.cursor = cursor;
        if matches!(outcome, TextKeyOutcome::Escape | TextKeyOutcome::Submit) {
            self.active = Field::None;
        }
        cx.notify();
    }

    fn field(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: Field,
    ) -> gpui::Div {
        let theme = self.theme;
        let is_active = self.active == field;
        let display = if is_active {
            self.cursor.render_marked(value)
        } else {
            value.to_string()
        };
        let mut spec = TextField::new(label, &display, is_active);
        spec.leading = Some(Icon::Code);
        div().w_full().min_w_0().child(
            components::outlined_text_field(&theme, id, &spec).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.active = field;
                    this.cursor = TextCursor::at_end(this.field_text(field));
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
        )
    }

    fn button(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        icon: Icon,
        label: &'static str,
        command: GitCommand,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        components::button(&theme, id, ButtonVariant::Outlined, Some(icon), label).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| this.run(command.clone(), cx)),
        )
    }
}

impl EventEmitter<GitEvent> for GitView {}

impl Render for GitView {
    #[allow(clippy::too_many_lines)]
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
            .child(components::section_title(&theme, Icon::Code, "Git Studio"))
            .child(self.field(
                cx,
                "git-dir",
                "Folder repo (collection/workspace)",
                &self.dir_text.clone(),
                Field::Dir,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(
                        components::button(
                            &theme,
                            "git-pick-dir",
                            ButtonVariant::Outlined,
                            Some(Icon::FolderOpen),
                            "Pilih folder...",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_, _, _, cx| cx.emit(GitEvent::PickDir)),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "git-open-dir",
                            ButtonVariant::Text,
                            Some(Icon::FolderOpen),
                            "Buka folder",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                cx.emit(GitEvent::OpenDir(this.dir_text.trim().to_string()));
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(self.button(
                        cx,
                        "git-refresh",
                        Icon::Refresh,
                        "Status",
                        GitCommand::Refresh,
                    ))
                    .child(self.button(cx, "git-init", Icon::Plus, "Init", GitCommand::Init))
                    .child(self.button(
                        cx,
                        "git-stage-all",
                        Icon::Check,
                        "Stage semua",
                        GitCommand::StageAll,
                    ))
                    .child(self.button(
                        cx,
                        "git-unstage",
                        Icon::Close,
                        "Unstage semua",
                        GitCommand::UnstageAll,
                    ))
                    .child(self.button(cx, "git-pull", Icon::Download, "Pull", GitCommand::Pull))
                    .child(self.button(cx, "git-push", Icon::Send, "Push", GitCommand::Push))
                    .child(self.button(cx, "git-stash", Icon::Layers, "Stash", GitCommand::Stash))
                    .child(self.button(
                        cx,
                        "git-stash-pop",
                        Icon::Layers,
                        "Stash pop",
                        GitCommand::StashPop,
                    ))
                    .child(self.button(
                        cx,
                        "git-stash-list",
                        Icon::History,
                        "Daftar stash",
                        GitCommand::StashList,
                    ))
                    .child(self.button(cx, "git-log", Icon::History, "Log", GitCommand::Log))
                    .child(self.button(
                        cx,
                        "git-diff",
                        Icon::Code,
                        "Diff",
                        GitCommand::Diff(None, false),
                    ))
                    .child(self.button(
                        cx,
                        "git-diff-staged",
                        Icon::Code,
                        "Diff staged",
                        GitCommand::Diff(None, true),
                    )),
            );
        if self.status.is_none() && self.output.is_empty() {
            column = column.child(components::empty_state(
                &theme,
                Icon::Code,
                "Git Studio",
                "Tekan Status untuk memuat keadaan repo folder di atas.",
            ));
        }
        if let Some(status) = &self.status {
            column = column.child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(status.summary())),
            );
            if !status.conflicts().is_empty() {
                column = column.child(div().text_sm().text_color(theme.error).child(
                    SharedString::from(format!(
                        "Konflik (selesaikan di editor lalu stage): {}",
                        status
                            .conflicts()
                            .iter()
                            .map(|file| file.path.clone())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )),
                ));
            }
            for (index, file) in status.files.iter().take(30).enumerate() {
                let path = file.path.clone();
                let diff_path = file.path.clone();
                column = column.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .w_full()
                        .min_w_0()
                        .px_2()
                        .py_1()
                        .rounded(gpui::px(theme.tokens().radius_chip))
                        .hover(|style| style.bg(theme.surface_container_low))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .text_color(if file.conflicted {
                                    theme.error
                                } else {
                                    theme.text
                                })
                                .child(SharedString::from(file.label())),
                        )
                        .child(
                            components::button(
                                &theme,
                                format!("git-stage-{index}"),
                                ButtonVariant::Text,
                                Some(Icon::Check),
                                "Stage",
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.run(GitCommand::Stage(path.clone()), cx);
                                }),
                            ),
                        )
                        .child(
                            components::button(
                                &theme,
                                format!("git-diff-{index}"),
                                ButtonVariant::Text,
                                Some(Icon::Code),
                                "Diff",
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.run(GitCommand::Diff(Some(diff_path.clone()), false), cx);
                                }),
                            ),
                        ),
                );
            }
        }
        // Commit + branch.
        column = column
            .child(self.field(
                cx,
                "git-commit",
                "Pesan commit",
                &self.commit_text.clone(),
                Field::Commit,
            ))
            .child(
                components::button(
                    &theme,
                    "git-commit-btn",
                    ButtonVariant::Filled,
                    Some(Icon::Check),
                    "Commit staged",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        let message = this.commit_text.trim().to_string();
                        if !message.is_empty() {
                            this.run(GitCommand::Commit(message), cx);
                            this.commit_text.clear();
                        }
                    }),
                ),
            );
        if !self.branches.is_empty() {
            let mut row = div().flex().flex_wrap().gap_1().child(
                div()
                    .flex_shrink_0()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Branch:"),
            );
            for (index, branch) in self.branches.iter().enumerate() {
                let name = branch.name.clone();
                row = row.child(
                    components::filter_chip(
                        &theme,
                        format!("git-branch-{index}"),
                        format!("{}{}", if branch.current { "● " } else { "" }, branch.name),
                        branch.current,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.run(GitCommand::SwitchBranch(name.clone()), cx);
                        }),
                    ),
                );
            }
            column = column.child(row);
        }
        column = column
            .child(self.field(
                cx,
                "git-branch-new",
                "Nama branch baru",
                &self.branch_text.clone(),
                Field::Branch,
            ))
            .child(
                components::button(
                    &theme,
                    "git-branch-create",
                    ButtonVariant::Tonal,
                    Some(Icon::Plus),
                    "Buat + switch branch",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        let name = this.branch_text.trim().to_string();
                        if !name.is_empty() {
                            this.run(GitCommand::CreateBranch(name), cx);
                            this.branch_text.clear();
                        }
                    }),
                ),
            )
            .child(self.field(
                cx,
                "git-clone-url",
                "URL clone ke folder repo di atas",
                &self.clone_url_text.clone(),
                Field::CloneUrl,
            ))
            .child(
                components::button(
                    &theme,
                    "git-clone",
                    ButtonVariant::Outlined,
                    Some(Icon::Download),
                    "Clone",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        let url = this.clone_url_text.trim().to_string();
                        if !url.is_empty() {
                            this.run(GitCommand::Clone(url), cx);
                        }
                    }),
                ),
            )
            .child(components::section_title(
                &theme,
                Icon::Terminal,
                "Keluaran",
            ));
        if self.output.is_empty() {
            column = column.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("(belum ada keluaran)"),
            );
        } else {
            let mut output_column = div().flex().flex_col().gap_1().min_w_0();
            for line in self.output.iter().take(40) {
                output_column = output_column.child(
                    div()
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .font_family(::ui::theme::font::MONO)
                        .text_sm()
                        .text_color(theme.text)
                        .child(SharedString::from(line.clone())),
                );
            }
            column = column.child(
                components::panel(&theme)
                    .id("git-output")
                    .w_full()
                    .min_w_0()
                    .max_h(gpui::px(320.))
                    .overflow_scroll()
                    .child(output_column),
            );
        }
        components::scroll_area("git-scroll", 640., column)
    }
}

impl ::ui::ThemedView for GitView {
    fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }
}
