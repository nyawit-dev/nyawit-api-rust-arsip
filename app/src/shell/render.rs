//! Render akar shell + overlay (menu/dialog/settings) + keyboard.
use super::*;
use crate::panels::sidebar;
use crate::workbench::workbench;

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme.clone();
        let c = theme.colors;
        let entity = cx.entity();
        let mut root = div()
            .id("shell-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|shell, event: &KeyDownEvent, _window, cx| {
                shell.on_key(event, cx);
            }))
            .flex()
            .flex_col()
            .size_full()
            .bg(c.app_bg)
            .font_family(theme.ui_font.clone())
            .text_color(c.text)
            .child(title_bar(self, &entity))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .when(self.sidebar_open, |el| el.child(sidebar(self, &entity, cx)))
                    .child(workbench(self, &entity, cx)),
            )
            .child(status_bar(self));
        if let Some(overlay) = overlay_element(self, &entity) {
            root = root.child(div().absolute().inset_0().child(overlay));
        }
        root
    }
}

#[allow(clippy::too_many_lines)]
fn title_bar(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(theme.spacing.md))
        .h(px(theme.metrics.title_bar_height))
        .flex_none()
        .px(px(theme.spacing.lg))
        .bg(c.app_bg)
        .border_b_1()
        .border_color(c.border_subtle)
        .child(
            div()
                .text_size(px(theme.type_scale.body))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(c.accent)
                .child("◈ Nyawit API"),
        )
        .child(Badge::new("ver", "2.0.0-alpha.1").tone(Tone::Accent))
        .child(
            div()
                .text_size(px(theme.type_scale.small))
                .text_color(c.text_muted)
                .child(format!(
                    "{} / {}",
                    shell.store.workspace.active_name(),
                    shell
                        .selected_collection
                        .clone()
                        .unwrap_or_else(|| "—".to_string())
                )),
        )
        .child(div().flex_1())
        .child(
            IconButton::new("sidebar-toggle", "☰")
                .tooltip("Sidebar (Ctrl+B)")
                .selected(shell.sidebar_open)
                .on_click(click(entity, |shell, cx| {
                    shell.sidebar_open = !shell.sidebar_open;
                    cx.notify();
                })),
        )
        .child(
            IconButton::new("settings-open", "⚙")
                .tooltip("Pengaturan")
                .on_click(click(entity, |shell, cx| {
                    shell.navigator.push(SettingsScreen::identity().route);
                    shell.overlay = Overlay::Settings;
                    cx.notify();
                })),
        )
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn status_bar(shell: &Shell) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(theme.spacing.lg))
        .h(px(theme.metrics.status_bar_height))
        .flex_none()
        .px(px(theme.spacing.lg))
        .bg(c.sidebar_bg)
        .border_t_1()
        .border_color(c.border_subtle)
        .text_size(px(theme.type_scale.micro))
        .text_color(c.text_muted)
        .child(shell.status.clone())
        .child(div().flex_1())
        .child(format!(
            "{} koleksi · {} dokumen · tema {}",
            shell.store.collections.collections().len(),
            shell.store.documents.len(),
            shell.theme.name
        ))
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn menu_overlay(shell: &Shell, entity: &Entity<Shell>, items: Vec<AnyElement>) -> AnyElement {
    let theme = shell.theme.clone();
    div()
        .id("menu-scrim")
        .size_full()
        .bg(theme.colors.overlay)
        .on_click(click(entity, |shell, cx| {
            shell.overlay = Overlay::None;
            cx.notify();
        }))
        .child(
            div()
                .absolute()
                .top(px(theme.metrics.title_bar_height + theme.spacing.md))
                .left(px(theme.spacing.lg))
                .child(Menu::new("menu").items(items)),
        )
        .into_any_element()
}

trait MenuItems {
    fn items(self, items: Vec<AnyElement>) -> Self;
}

impl MenuItems for Menu {
    fn items(mut self, items: Vec<AnyElement>) -> Self {
        for item in items {
            self = self.item(item);
        }
        self
    }
}

#[allow(clippy::too_many_lines)]
fn item(
    entity: &Entity<Shell>,
    id: String,
    label: String,
    danger: bool,
    action: impl Fn(&mut Shell, &mut Context<Shell>) + 'static,
) -> AnyElement {
    MenuItem::new(id, label)
        .danger(danger)
        .on_click(click(entity, action))
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn overlay_element(shell: &Shell, entity: &Entity<Shell>) -> Option<AnyElement> {
    match &shell.overlay {
        Overlay::None => None,
        Overlay::WorkspaceMenu => {
            let mut items: Vec<AnyElement> = Vec::new();
            for workspace in shell.store.workspace.list() {
                let name = workspace.name.clone();
                let active = shell.store.workspace.active_name() == name;
                items.push(
                    MenuItem::new(format!("ws-{name}"), format!("Buka {name}"))
                        .checked(active)
                        .on_click(click(entity, move |shell, cx| {
                            shell.switch_workspace(&name, cx);
                        }))
                        .into_any_element(),
                );
            }
            if !shell.store.workspace.recent().is_empty() {
                items.push(Divider::new().into_any_element());
                for name in shell.store.workspace.recent().to_vec() {
                    let recent = name.clone();
                    items.push(item(
                        entity,
                        format!("ws-recent-{name}"),
                        format!("Terakhir: {name}"),
                        false,
                        move |shell, cx| shell.switch_workspace(&recent, cx),
                    ));
                }
            }
            items.push(Divider::new().into_any_element());
            items.push(item(
                entity,
                "ws-create".into(),
                "＋ Workspace baru".into(),
                false,
                |shell, cx| {
                    shell.prompt(PromptKind::NewWorkspace, "", cx);
                },
            ));
            items.push(item(
                entity,
                "ws-import".into(),
                "⇩ Import workspace…".into(),
                false,
                |shell, cx| {
                    shell.prompt(PromptKind::ImportWorkspace, "", cx);
                },
            ));
            let active = shell.store.workspace.active_name().to_string();
            let rename = active.clone();
            items.push(item(
                entity,
                "ws-rename".into(),
                "✎ Ganti nama workspace aktif".into(),
                false,
                move |shell, cx| {
                    shell.prompt(PromptKind::RenameWorkspace(rename.clone()), &rename, cx);
                },
            ));
            items.push(item(
                entity,
                "ws-delete".into(),
                "🗑 Hapus workspace aktif".into(),
                true,
                move |shell, cx| {
                    shell.overlay = Overlay::Confirm(ConfirmKind::DeleteWorkspace(active.clone()));
                    cx.notify();
                },
            ));
            Some(menu_overlay(shell, entity, items))
        }
        Overlay::MethodMenu => {
            let items = Method::all()
                .into_iter()
                .map(|method| {
                    item(
                        entity,
                        format!("method-{method}"),
                        method.to_string(),
                        false,
                        move |shell, cx| {
                            if let Some(index) = shell.store.documents.active_index() {
                                if let Some(doc) = shell.store.documents.get(index).cloned() {
                                    let mut request = doc.request;
                                    request.method = method;
                                    let _ = shell.store.documents.update_request(index, request);
                                }
                            }
                            shell.overlay = Overlay::None;
                            cx.notify();
                        },
                    )
                })
                .collect();
            Some(menu_overlay(shell, entity, items))
        }
        Overlay::EnvMenu => {
            let mut items = vec![item(
                entity,
                "env-none".into(),
                "Tanpa environment".into(),
                false,
                |shell, cx| {
                    let _ = shell.store.collections.select_environment(None);
                    shell.persist_environments();
                    shell.overlay = Overlay::None;
                    cx.notify();
                },
            )];
            for env in shell.store.collections.environments() {
                let name = env.name.clone();
                items.push(item(
                    entity,
                    format!("env-pick-{name}"),
                    name.clone(),
                    false,
                    move |shell, cx| {
                        let _ = shell.store.collections.select_environment(Some(&name));
                        shell.persist_environments();
                        shell.overlay = Overlay::None;
                        cx.notify();
                    },
                ));
            }
            Some(menu_overlay(shell, entity, items))
        }
        Overlay::EntityMenu(entity_ref) => Some(menu_overlay(
            shell,
            entity,
            entity_menu_items(entity, entity_ref),
        )),
        Overlay::Prompt(kind) => Some(prompt_dialog(shell, entity, kind)),
        Overlay::Confirm(kind) => Some(confirm_dialog(shell, entity, kind)),
        Overlay::Settings => Some(settings_dialog(shell, entity)),
    }
}

#[allow(clippy::too_many_lines)]
fn entity_menu_items(entity: &Entity<Shell>, entity_ref: &EntityRef) -> Vec<AnyElement> {
    match entity_ref {
        EntityRef::Collection(name) => {
            let n = name.clone();
            let n2 = name.clone();
            let n3 = name.clone();
            let n4 = name.clone();
            let n5 = name.clone();
            vec![
                item(
                    entity,
                    "c-req".into(),
                    "＋ Request baru".into(),
                    false,
                    move |shell, cx| {
                        shell.prompt(PromptKind::NewRequest(n.clone(), None), "", cx);
                    },
                ),
                item(
                    entity,
                    "c-folder".into(),
                    "＋ Folder baru".into(),
                    false,
                    move |shell, cx| {
                        shell.prompt(PromptKind::NewFolder(n2.clone(), None), "", cx);
                    },
                ),
                item(
                    entity,
                    "c-rename".into(),
                    "✎ Ganti nama".into(),
                    false,
                    move |shell, cx| {
                        shell.prompt(PromptKind::RenameCollection(n3.clone()), &n3, cx);
                    },
                ),
                item(
                    entity,
                    "c-dup".into(),
                    "⧉ Duplikat koleksi".into(),
                    false,
                    move |shell, cx| {
                        match shell.store.collections.duplicate_collection(&n4, None) {
                            Ok(copy) => {
                                shell.persist_collection(&copy);
                                shell.status = format!("Koleksi {copy} dibuat");
                            }
                            Err(error) => shell.status = error.to_string(),
                        }
                        shell.overlay = Overlay::None;
                        cx.notify();
                    },
                ),
                item(
                    entity,
                    "c-export".into(),
                    "⇪ Export YAML".into(),
                    false,
                    move |shell, cx| {
                        shell.export_collection(&n5, cx);
                    },
                ),
                item(
                    entity,
                    "c-delete".into(),
                    "🗑 Hapus koleksi".into(),
                    true,
                    {
                        let name = name.clone();
                        move |shell, cx| {
                            shell.overlay =
                                Overlay::Confirm(ConfirmKind::DeleteCollection(name.clone()));
                            cx.notify();
                        }
                    },
                ),
            ]
        }
        EntityRef::Folder(collection, path) => {
            let (c1, p1) = (collection.clone(), path.clone());
            let (c2, p2) = (collection.clone(), path.clone());
            let (c3, p3) = (collection.clone(), path.clone());
            let (c4, p4) = (collection.clone(), path.clone());
            vec![
                item(
                    entity,
                    "f-req".into(),
                    "＋ Request baru".into(),
                    false,
                    move |shell, cx| {
                        shell.prompt(PromptKind::NewRequest(c1.clone(), Some(p1.clone())), "", cx);
                    },
                ),
                item(
                    entity,
                    "f-sub".into(),
                    "＋ Subfolder baru".into(),
                    false,
                    move |shell, cx| {
                        shell.prompt(PromptKind::NewFolder(c2.clone(), Some(p2.clone())), "", cx);
                    },
                ),
                item(
                    entity,
                    "f-rename".into(),
                    "✎ Ganti nama folder".into(),
                    false,
                    move |shell, cx| {
                        let leaf = p3.rsplit('/').next().unwrap_or(&p3).to_string();
                        shell.prompt(PromptKind::RenameFolder(c3.clone(), p3.clone()), &leaf, cx);
                    },
                ),
                item(
                    entity,
                    "f-move".into(),
                    "⇥ Pindah folder…".into(),
                    false,
                    move |shell, cx| {
                        shell.prompt(PromptKind::MoveFolder(c4.clone(), p4.clone()), "", cx);
                    },
                ),
                item(
                    entity,
                    "f-delete".into(),
                    "🗑 Hapus folder".into(),
                    true,
                    {
                        let (collection, path) = (collection.clone(), path.clone());
                        move |shell, cx| {
                            shell.overlay = Overlay::Confirm(ConfirmKind::DeleteFolder(
                                collection.clone(),
                                path.clone(),
                            ));
                            cx.notify();
                        }
                    },
                ),
            ]
        }
        EntityRef::Request(collection, folder, name) => {
            let (c1, f1, n1) = (collection.clone(), folder.clone(), name.clone());
            let (c2, f2, n2) = (collection.clone(), folder.clone(), name.clone());
            let (c3, f3, n3) = (collection.clone(), folder.clone(), name.clone());
            let (c4, f4, n4) = (collection.clone(), folder.clone(), name.clone());
            vec![
                item(
                    entity,
                    "r-open".into(),
                    "↗ Buka".into(),
                    false,
                    move |shell, cx| {
                        shell.overlay = Overlay::None;
                        shell.open_request(&c1, f1.as_deref(), &n1, cx);
                    },
                ),
                item(
                    entity,
                    "r-rename".into(),
                    "✎ Ganti nama".into(),
                    false,
                    move |shell, cx| {
                        shell.prompt(
                            PromptKind::RenameRequest(c2.clone(), f2.clone(), n2.clone()),
                            &n2,
                            cx,
                        );
                    },
                ),
                item(
                    entity,
                    "r-dup".into(),
                    "⧉ Duplikat".into(),
                    false,
                    move |shell, cx| {
                        match shell.store.collections.duplicate_request(
                            &c3,
                            f3.as_deref(),
                            &n3,
                            None,
                        ) {
                            Ok(copy) => {
                                shell.persist_collection(&c3);
                                shell.status = format!("Request {copy} dibuat");
                            }
                            Err(error) => shell.status = error.to_string(),
                        }
                        shell.overlay = Overlay::None;
                        cx.notify();
                    },
                ),
                item(
                    entity,
                    "r-move".into(),
                    "⇥ Pindah ke folder…".into(),
                    false,
                    move |shell, cx| {
                        shell.prompt(
                            PromptKind::MoveRequest(c4.clone(), f4.clone(), n4.clone()),
                            "",
                            cx,
                        );
                    },
                ),
                item(
                    entity,
                    "r-delete".into(),
                    "🗑 Hapus request".into(),
                    true,
                    {
                        let (collection, folder, name) =
                            (collection.clone(), folder.clone(), name.clone());
                        move |shell, cx| {
                            shell.overlay = Overlay::Confirm(ConfirmKind::DeleteRequest(
                                collection.clone(),
                                folder.clone(),
                                name.clone(),
                            ));
                            cx.notify();
                        }
                    },
                ),
            ]
        }
        EntityRef::Environment(name) => {
            let n1 = name.clone();
            let n2 = name.clone();
            vec![
                item(
                    entity,
                    "e-activate".into(),
                    "✓ Jadikan aktif".into(),
                    false,
                    move |shell, cx| {
                        let _ = shell.store.collections.select_environment(Some(&n1));
                        shell.persist_environments();
                        shell.overlay = Overlay::None;
                        cx.notify();
                    },
                ),
                item(
                    entity,
                    "e-rename".into(),
                    "✎ Ganti nama".into(),
                    false,
                    move |shell, cx| {
                        shell.prompt(PromptKind::RenameEnvironment(n2.clone()), &n2, cx);
                    },
                ),
                item(
                    entity,
                    "e-delete".into(),
                    "🗑 Hapus environment".into(),
                    true,
                    {
                        let name = name.clone();
                        move |shell, cx| {
                            shell.overlay =
                                Overlay::Confirm(ConfirmKind::DeleteEnvironment(name.clone()));
                            cx.notify();
                        }
                    },
                ),
            ]
        }
    }
}

#[allow(clippy::too_many_lines)]
fn prompt_dialog(shell: &Shell, entity: &Entity<Shell>, kind: &PromptKind) -> AnyElement {
    let (title, label, label2): (&str, &str, Option<&str>) = match kind {
        PromptKind::NewWorkspace => ("Workspace baru", "Nama workspace", None),
        PromptKind::ImportWorkspace => (
            "Import workspace",
            "Nama workspace",
            Some("Folder relatif (kosong = otomatis)"),
        ),
        PromptKind::RenameWorkspace(_) => ("Ganti nama workspace", "Nama baru", None),
        PromptKind::NewCollection => ("Koleksi baru", "Nama koleksi", None),
        PromptKind::ImportCollection => (
            "Import koleksi",
            "Path folder Bruno / file Postman/OpenAPI/YAML",
            None,
        ),
        PromptKind::RenameCollection(_) => ("Ganti nama koleksi", "Nama baru", None),
        PromptKind::NewFolder(..) => ("Folder baru", "Nama folder", None),
        PromptKind::RenameFolder(..) => ("Ganti nama folder", "Nama baru", None),
        PromptKind::MoveFolder(..) => (
            "Pindah folder",
            "Path folder induk tujuan (kosong = akar)",
            None,
        ),
        PromptKind::NewRequest(..) => ("Request baru", "Nama request", None),
        PromptKind::RenameRequest(..) => ("Ganti nama request", "Nama baru", None),
        PromptKind::MoveRequest(..) => {
            ("Pindah request", "Path folder tujuan (kosong = akar)", None)
        }
        PromptKind::NewEnvironment => ("Environment baru", "Nama environment", None),
        PromptKind::RenameEnvironment(_) => ("Ganti nama environment", "Nama baru", None),
        PromptKind::SaveAs => (
            "Simpan request",
            "Nama request",
            Some("Nama koleksi tujuan"),
        ),
    };
    let mut dialog = Dialog::new("prompt", title).child(
        TextField::new("prompt-input", shell.dialog_input.clone())
            .placeholder(label)
            .highlight_variables(false)
            .focused(shell.focus == FocusField::DialogInput)
            .on_click(click(entity, |shell, cx| {
                shell.focus = FocusField::DialogInput;
                cx.notify();
            })),
    );
    if let Some(label2) = label2 {
        dialog = dialog.child(
            TextField::new("prompt-input2", shell.dialog_input2.clone())
                .placeholder(label2)
                .highlight_variables(false)
                .focused(shell.focus == FocusField::DialogInput2)
                .on_click(click(entity, |shell, cx| {
                    shell.focus = FocusField::DialogInput2;
                    cx.notify();
                })),
        );
    }
    dialog
        .action(
            Button::new("prompt-cancel", "Batal")
                .variant(ButtonVariant::Ghost)
                .on_click(click(entity, |shell, cx| {
                    shell.overlay = Overlay::None;
                    cx.notify();
                })),
        )
        .action(
            Button::new("prompt-ok", "Simpan")
                .variant(ButtonVariant::Primary)
                .on_click(click(entity, super::Shell::submit_prompt)),
        )
        .on_backdrop(click(entity, |shell, cx| {
            shell.overlay = Overlay::None;
            cx.notify();
        }))
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn confirm_dialog(shell: &Shell, entity: &Entity<Shell>, kind: &ConfirmKind) -> AnyElement {
    let _ = shell;
    let message = match kind {
        ConfirmKind::DeleteWorkspace(name) => format!("Hapus workspace {name}?"),
        ConfirmKind::DeleteCollection(name) => {
            format!("Hapus koleksi {name} beserta semua request-nya?")
        }
        ConfirmKind::DeleteFolder(_, path) => {
            format!("Hapus folder {path}? Request di dalamnya naik ke akar.")
        }
        ConfirmKind::DeleteRequest(_, _, name) => format!("Hapus request {name}?"),
        ConfirmKind::DeleteEnvironment(name) => format!("Hapus environment {name}?"),
        ConfirmKind::ClearHistory => "Bersihkan semua riwayat?".to_string(),
    };
    Dialog::new("confirm", "Konfirmasi")
        .description(message)
        .action(
            Button::new("confirm-cancel", "Batal")
                .variant(ButtonVariant::Ghost)
                .on_click(click(entity, |shell, cx| {
                    shell.overlay = Overlay::None;
                    cx.notify();
                })),
        )
        .action(
            Button::new("confirm-ok", "Hapus")
                .variant(ButtonVariant::Danger)
                .on_click(click(entity, super::Shell::submit_confirm)),
        )
        .on_backdrop(click(entity, |shell, cx| {
            shell.overlay = Overlay::None;
            cx.notify();
        }))
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn settings_dialog(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut dialog = Dialog::new("settings", SettingsScreen::identity().title)
        .description("Satu tema: Hutan Malam. Pengaturan jaringan dasar.");
    for (section, label) in [("umum", "Umum"), ("jaringan", "Jaringan")] {
        dialog = dialog.child(
            Chip::new(format!("set-{section}"), label)
                .selected(shell.settings_model.section == section)
                .on_click(click(entity, move |shell, cx| {
                    shell
                        .settings_model
                        .update(SettingsIntent::OpenSection(section));
                    cx.notify();
                })),
        );
    }
    dialog = dialog
        .child(
            div()
                .text_size(px(theme.type_scale.body))
                .text_color(theme.colors.text_secondary)
                .child(format!(
                    "Timeout {} detik · Redirect {} · Verifikasi TLS {} · Cookie {}",
                    shell.settings.timeout_secs,
                    if shell.settings.follow_redirects {
                        "ikut"
                    } else {
                        "tidak"
                    },
                    if shell.settings.verify_tls {
                        "ya"
                    } else {
                        "tidak"
                    },
                    if shell.settings.cookies_enabled {
                        "ya"
                    } else {
                        "tidak"
                    },
                )),
        )
        .child(
            Button::new("toggle-tls", "Alihkan verifikasi TLS")
                .variant(ButtonVariant::Secondary)
                .on_click(click(entity, |shell, cx| {
                    shell.settings.verify_tls = !shell.settings.verify_tls;
                    let _ = shell.storage.save_settings(&shell.settings);
                    cx.notify();
                })),
        )
        .child(
            Button::new("toggle-redirect", "Alihkan ikuti redirect")
                .variant(ButtonVariant::Secondary)
                .on_click(click(entity, |shell, cx| {
                    shell.settings.follow_redirects = !shell.settings.follow_redirects;
                    let _ = shell.storage.save_settings(&shell.settings);
                    cx.notify();
                })),
        );
    dialog
        .action(
            Button::new("settings-close", "Tutup")
                .variant(ButtonVariant::Primary)
                .on_click(click(entity, |shell, cx| {
                    shell.navigator.pop();
                    shell.overlay = Overlay::None;
                    cx.notify();
                })),
        )
        .on_backdrop(click(entity, |shell, cx| {
            shell.navigator.pop();
            shell.overlay = Overlay::None;
            cx.notify();
        }))
        .into_any_element()
}

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.platform {
            match key {
                "k" => {
                    self.focus = FocusField::Search;
                    self.sidebar_open = true;
                }
                "b" => self.sidebar_open = !self.sidebar_open,
                "t" => self.new_tab(cx),
                "w" => {
                    let _ = self.store.documents.close_active();
                    self.sync_editor_from_document();
                }
                "s" => self.save_active(cx),
                "enter" => self.send(cx),
                "a" => {
                    if let Some(model) = self.focused_model() {
                        model.select_all();
                    }
                }
                _ => {}
            }
            cx.notify();
            return;
        }
        match key {
            "escape" => {
                self.overlay = Overlay::None;
                self.focus = FocusField::None;
            }
            "enter" => {
                if matches!(self.overlay, Overlay::Prompt(_)) {
                    if self.focus == FocusField::DialogInput
                        && matches!(
                            self.overlay,
                            Overlay::Prompt(PromptKind::ImportWorkspace | PromptKind::SaveAs)
                        )
                    {
                        self.focus = FocusField::DialogInput2;
                    } else {
                        self.submit_prompt(cx);
                    }
                } else if self.focus == FocusField::Body {
                    if let Some(model) = self.focused_model() {
                        model.insert("\n");
                    }
                } else if matches!(self.focus, FocusField::KvKey | FocusField::KvValue) {
                    let kind = if self.editor_tab == EditorTab::Params {
                        "param"
                    } else {
                        "header"
                    };
                    self.upsert_kv(kind);
                } else if self.focus == FocusField::Url {
                    self.send(cx);
                }
            }
            "backspace" => {
                if let Some(model) = self.focused_model() {
                    model.backspace();
                }
                self.after_edit();
            }
            "delete" => {
                if let Some(model) = self.focused_model() {
                    model.delete();
                }
                self.after_edit();
            }
            "left" => {
                if let Some(model) = self.focused_model() {
                    model.move_left(modifiers.shift);
                }
            }
            "right" => {
                if let Some(model) = self.focused_model() {
                    model.move_right(modifiers.shift);
                }
            }
            "home" => {
                if let Some(model) = self.focused_model() {
                    model.move_home(modifiers.shift);
                }
            }
            "end" => {
                if let Some(model) = self.focused_model() {
                    model.move_end(modifiers.shift);
                }
            }
            "tab" => {
                self.focus = match self.focus {
                    FocusField::DialogInput => FocusField::DialogInput2,
                    FocusField::KvKey => FocusField::KvValue,
                    FocusField::Url => FocusField::Body,
                    _ => FocusField::Url,
                };
            }
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    if !text.is_empty() && self.focus != FocusField::None {
                        if let Some(model) = self.focused_model() {
                            model.insert(text);
                        }
                        self.after_edit();
                    }
                }
            }
        }
        cx.notify();
    }

    fn focused_model(&mut self) -> Option<&mut TextFieldModel> {
        match self.focus {
            FocusField::None => None,
            FocusField::Search => Some(&mut self.search),
            FocusField::Url => Some(&mut self.url),
            FocusField::DialogInput => Some(&mut self.dialog_input),
            FocusField::DialogInput2 => Some(&mut self.dialog_input2),
            FocusField::Body => Some(&mut self.body),
            FocusField::KvKey => Some(&mut self.kv_key),
            FocusField::KvValue => Some(&mut self.kv_value),
        }
    }

    fn after_edit(&mut self) {
        if matches!(self.focus, FocusField::Url | FocusField::Body) {
            self.apply_editor_to_document();
        }
    }
}
