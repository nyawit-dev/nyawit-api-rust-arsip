//! Render akar shell: titlebar custom (drag + kontrol jendela +
//! command palette), sidebar + splitter, overlay terjangkar,
//! dialog, dan keyboard (clipboard/undo/keybindings).
use super::*;
use crate::panels::sidebar;
use crate::workbench::workbench;

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme.clone();
        let c = theme.colors;
        let entity = cx.entity();
        let viewport = window.viewport_size();
        self.window_width = viewport.width.as_f32();
        self.window_height = viewport.height.as_f32();
        // Auto-collapse sidebar di jendela sempit, pulih saat lebar lagi.
        let narrow = self.window_width < 1024.0;
        if narrow && !self.was_narrow {
            self.sidebar_was_open_before_narrow = self.sidebar_open;
            self.sidebar_open = false;
        } else if !narrow && self.was_narrow {
            self.sidebar_open = self.sidebar_was_open_before_narrow;
        }
        self.was_narrow = narrow;
        // Tooltip tidak boleh melayang di atas overlay/menu/dialog.
        ui::set_tooltips_suppressed(!matches!(self.overlay, Overlay::None));

        let entity_move = entity.clone();
        let entity_up = entity.clone();
        let mut root = div()
            .id("shell-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|shell, event: &KeyDownEvent, _window, cx| {
                shell.on_key(event, cx);
            }))
            .on_mouse_move(move |event, _window, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let position = event.position;
                entity_move.update(cx, |shell, cx| match shell.dragging {
                    Some(Dragging::Sidebar {
                        start_x,
                        start_width,
                    }) => {
                        shell.sidebar_width =
                            (start_width + (position.x.as_f32() - start_x)).clamp(200.0, 480.0);
                        cx.notify();
                    }
                    Some(Dragging::Response {
                        start_y,
                        start_height,
                    }) => {
                        shell.response_height =
                            (start_height - (position.y.as_f32() - start_y)).clamp(120.0, 720.0);
                        cx.notify();
                    }
                    None => {}
                });
            })
            .on_mouse_up(MouseButton::Left, move |_event, _window, cx| {
                entity_up.update(cx, |shell, cx| {
                    if shell.dragging.is_some() {
                        shell.dragging = None;
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        {
                            shell.settings.sidebar_width = shell.sidebar_width as u16;
                            shell.settings.response_height = shell.response_height as u16;
                        }
                        shell.persist_settings();
                        cx.notify();
                    }
                });
            })
            .flex()
            .flex_col()
            .size_full()
            .bg(c.app_bg)
            .font_family(theme.ui_font.clone())
            .text_color(c.text)
            .child(title_bar(self, &entity, window))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .when(self.sidebar_open, |el| {
                        el.child(sidebar(self, &entity, cx))
                            .child(sidebar_splitter(self, &entity))
                    })
                    .child(workbench(self, &entity, cx)),
            )
            .child(status_bar(self));
        if let Some(overlay) = overlay_element(self, &entity) {
            root = root.child(div().absolute().inset_0().child(overlay));
        }
        root
    }
}

fn sidebar_splitter(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let entity_down = entity.clone();
    div()
        .id("sidebar-splitter")
        .flex_none()
        .w(px(6.0))
        .h_full()
        .bg(theme.colors.border_subtle)
        .hover(|style| style.bg(theme.colors.accent))
        .cursor(gpui::CursorStyle::ResizeLeftRight)
        .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
            let start_x = event.position.x.as_f32();
            entity_down.update(cx, |shell, cx| {
                shell.dragging = Some(Dragging::Sidebar {
                    start_x,
                    start_width: shell.sidebar_width,
                });
                cx.notify();
            });
        })
        .into_any_element()
}

/// Titlebar custom: area drag jendela, pemicu command palette di
/// tengah, dan tombol minimize/maximize/close. Di macOS tombol
/// traffic-light native tetap dipakai (titlebar transparan), jadi
/// kontrol custom hanya di Windows/Linux.
#[allow(clippy::too_many_lines)]
fn title_bar(shell: &Shell, entity: &Entity<Shell>, window: &Window) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    let is_maximized = window.is_maximized();
    let mut bar = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(theme.spacing.md))
        .h(px(theme.metrics.title_bar_height))
        .flex_none()
        .pl(px(theme.spacing.lg))
        .bg(c.app_bg)
        .border_b_1()
        .border_color(c.border_subtle)
        .child(
            div()
                .flex_none()
                .window_control_area(gpui::WindowControlArea::Drag)
                .text_size(px(theme.type_scale.body))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(c.accent)
                .child("◈ Nyawit API"),
        )
        .child(
            div()
                .flex_none()
                .child(Badge::new("ver", "2.0.0-alpha.4").tone(Tone::Accent)),
        )
        .child(
            div()
                .flex_none()
                .max_w(px(220.0))
                .truncate()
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
        .child(
            div()
                .flex_1()
                .h_full()
                .window_control_area(gpui::WindowControlArea::Drag),
        )
        .child(
            div()
                .flex_none()
                .w(px(430.0))
                .max_w(px((shell.window_width * 0.4).max(180.0)))
                .child(
                    Button::new(
                        "palette-trigger",
                        "⌕  Cari aksi, request, koleksi…    Ctrl+K",
                    )
                    .variant(ButtonVariant::Secondary)
                    .tooltip("Command palette (Ctrl+K)")
                    .on_click(click(entity, |shell, cx| {
                        shell.open_palette(cx);
                    })),
                ),
        )
        .child(
            div()
                .flex_1()
                .h_full()
                .window_control_area(gpui::WindowControlArea::Drag),
        )
        .child(
            IconButton::new("sidebar-toggle", "☰")
                .tooltip("Sidebar (Ctrl+B)")
                .selected(shell.sidebar_open)
                .on_click(click(entity, |shell, cx| {
                    shell.sidebar_open = !shell.sidebar_open;
                    if shell.was_narrow {
                        shell.sidebar_was_open_before_narrow = shell.sidebar_open;
                    }
                    cx.notify();
                })),
        )
        .child(
            IconButton::new("settings-open", "⚙")
                .tooltip("Pengaturan (Ctrl+,)")
                .on_click(click(entity, |shell, cx| {
                    shell.open_settings("umum", cx);
                })),
        );
    if !cfg!(target_os = "macos") {
        bar = bar
            .child(window_control_button(
                "win-min",
                "─",
                "Minimize",
                gpui::WindowControlArea::Min,
                |window| window.minimize_window(),
            ))
            .child(window_control_button(
                "win-max",
                if is_maximized { "❐" } else { "□" },
                if is_maximized { "Restore" } else { "Maximize" },
                gpui::WindowControlArea::Max,
                |window| window.zoom_window(),
            ))
            .child(window_control_button(
                "win-close",
                "✕",
                "Tutup",
                gpui::WindowControlArea::Close,
                gpui::Window::remove_window,
            ));
    }
    bar.into_any_element()
}

fn window_control_button(
    id: &'static str,
    glyph: &'static str,
    tooltip: &'static str,
    area: gpui::WindowControlArea,
    action: impl Fn(&mut Window) + 'static,
) -> AnyElement {
    div()
        .window_control_area(area)
        .child(
            IconButton::new(id, glyph)
                .tooltip(tooltip)
                .danger(area == gpui::WindowControlArea::Close)
                .on_click(move |_event, window, _cx| action(window)),
        )
        .into_any_element()
}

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
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(shell.status.clone()),
        )
        .child(format!(
            "{} koleksi · {} dokumen · tema {}",
            shell.store.collections.collections().len(),
            shell.store.documents.len(),
            shell.theme.name
        ))
        .into_any_element()
}

/// Menu overlay terjangkar ke pemicu/posisi klik, dengan scrim
/// transparan untuk klik-di-luar. Tidak lagi di pojok kiri atas.
fn menu_overlay(shell: &Shell, entity: &Entity<Shell>, items: Vec<AnyElement>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut menu = Menu::new("menu").theme(theme.clone()).items(items);
    menu = match shell.overlay_anchor {
        Some(OverlayAnchor::Below(bounds)) => menu.anchored_below(bounds),
        Some(OverlayAnchor::BelowRight(bounds)) => menu.anchored_below_right(bounds),
        Some(OverlayAnchor::At(position)) => menu.anchored_at(position),
        None => menu.anchored_at(gpui::point(
            px(theme.spacing.lg),
            px(theme.metrics.title_bar_height + theme.spacing.md),
        )),
    };
    div()
        .id("menu-scrim")
        .size_full()
        .bg(theme.colors.overlay)
        .on_click(click(entity, |shell, cx| {
            shell.overlay = Overlay::None;
            shell.overlay_anchor = None;
            cx.notify();
        }))
        .child(
            div()
                .id("menu-wrap")
                .on_click(|_event, _window, cx| cx.stop_propagation())
                .child(menu),
        )
        .into_any_element()
}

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
        Overlay::Settings => Some(super::settings::settings_dialog(shell, entity)),
        Overlay::CommandPalette => Some(palette_overlay(shell, entity)),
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

/// Command palette Ctrl+K: pencarian fuzzy aksi/request/koleksi/env.
#[allow(clippy::too_many_lines)]
fn palette_overlay(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let results = shell.palette_results();
    let mut list = div()
        .id("palette-list")
        .flex()
        .flex_col()
        .gap(px(theme.spacing.xs))
        .max_h(px(380.0))
        .overflow_y_scroll();
    if results.is_empty() {
        list = list.child(ui::EmptyState::message(
            "palette-empty",
            "Tidak ada hasil",
            "Tidak ada aksi/request yang cocok dengan pencarian.",
        ));
    }
    for (index, result) in results.into_iter().enumerate() {
        let selected = index == shell.palette_index;
        list = list.child(
            MenuItem::new(
                format!("palette-{index}"),
                format!("{}  ·  {}", result.title, result.subtitle),
            )
            .glyph(result.category.clone())
            .selected(selected)
            .on_click(click(entity, move |shell, cx| {
                shell.execute_palette(result.clone(), cx);
            })),
        );
    }
    Dialog::new("palette", "Command Palette")
        .description("Ketik untuk mencari fuzzy; ↑↓ memilih, Enter menjalankan, Esc menutup.")
        .width(620.0)
        .child(text_field(
            shell,
            entity,
            "palette-input",
            shell.palette_query.clone(),
            FocusField::Palette,
            "Ketik aksi, nama request, koleksi, environment…",
            false,
        ))
        .child(list)
        .on_backdrop(click(entity, |shell, cx| {
            shell.overlay = Overlay::None;
            shell.focus = FocusField::None;
            cx.notify();
        }))
        .into_any_element()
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
        PromptKind::SaveExample => ("Simpan contoh response", "Nama contoh", None),
    };
    let theme = shell.theme.clone();
    let mut input_row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(theme.spacing.md))
        .child(
            div().flex_1().min_w_0().child(
                text_field(
                    shell,
                    entity,
                    "prompt-input",
                    shell.dialog_input.clone(),
                    FocusField::DialogInput,
                    label,
                    false,
                )
                .highlight_variables(false),
            ),
        );
    if matches!(kind, PromptKind::ImportCollection) {
        input_row = input_row.child(
            Button::new("prompt-browse", "Browse…")
                .variant(ButtonVariant::Secondary)
                .tooltip("Pilih file/folder lewat dialog OS")
                .on_click(click(entity, |shell, cx| {
                    shell.browse_import_path(FocusField::DialogInput, cx);
                })),
        );
    }
    let mut dialog = Dialog::new("prompt", title).child(input_row);
    if let Some(label2) = label2 {
        let mut row2 = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(theme.spacing.md))
            .child(
                div().flex_1().min_w_0().child(
                    text_field(
                        shell,
                        entity,
                        "prompt-input2",
                        shell.dialog_input2.clone(),
                        FocusField::DialogInput2,
                        label2,
                        false,
                    )
                    .highlight_variables(false),
                ),
            );
        if matches!(kind, PromptKind::ImportWorkspace) {
            row2 = row2.child(
                Button::new("prompt-browse2", "Browse…")
                    .variant(ButtonVariant::Secondary)
                    .tooltip("Pilih folder workspace lewat dialog OS")
                    .on_click(click(entity, |shell, cx| {
                        shell.browse_import_path(FocusField::DialogInput2, cx);
                    })),
            );
        }
        dialog = dialog.child(row2);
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

fn confirm_dialog(shell: &Shell, entity: &Entity<Shell>, kind: &ConfirmKind) -> AnyElement {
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
        ConfirmKind::ClearCookies => "Bersihkan semua cookie di jar?".to_string(),
        ConfirmKind::CloseDirtyTab(index) => {
            let title = shell
                .store
                .documents
                .get(*index)
                .map_or_else(|| "tab ini".to_string(), |doc| doc.title().to_string());
            format!("Tab {title} punya perubahan belum tersimpan. Tutup tanpa menyimpan?")
        }
        ConfirmKind::CloseOtherDirtyTabs(_) => {
            "Ada tab lain dengan perubahan belum tersimpan. Tutup semuanya tanpa menyimpan?"
                .to_string()
        }
    };
    let destructive = !matches!(
        kind,
        ConfirmKind::CloseDirtyTab(_) | ConfirmKind::CloseOtherDirtyTabs(_)
    );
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
            Button::new(
                "confirm-ok",
                if destructive {
                    "Hapus"
                } else {
                    "Tutup tanpa simpan"
                },
            )
            .variant(ButtonVariant::Danger)
            .on_click(click(entity, super::Shell::submit_confirm)),
        )
        .on_backdrop(click(entity, |shell, cx| {
            shell.overlay = Overlay::None;
            cx.notify();
        }))
        .into_any_element()
}

impl Shell {
    /// Keyboard global: keybindings efektif (bawaan + kustom dari
    /// settings) untuk aksi aplikasi, clipboard Ctrl+C/V/X,
    /// undo/redo Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y, navigasi caret
    /// (termasuk antarbaris), dan ketikan ke field fokus.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        let field = self.focus;

        // Palette: navigasi daftar dengan panah/Enter.
        if matches!(self.overlay, Overlay::CommandPalette) {
            match key {
                "escape" => {
                    self.overlay = Overlay::None;
                    self.focus = FocusField::None;
                    cx.notify();
                    return;
                }
                "down" | "up" => {
                    let len = self.palette_results().len();
                    if len > 0 {
                        self.palette_index = if key == "down" {
                            (self.palette_index + 1) % len
                        } else {
                            (self.palette_index + len - 1) % len
                        };
                    }
                    cx.notify();
                    return;
                }
                "enter" => {
                    let results = self.palette_results();
                    if let Some(item) = results
                        .get(self.palette_index.min(results.len().saturating_sub(1)))
                        .cloned()
                    {
                        self.execute_palette(item, cx);
                    }
                    return;
                }
                _ => {}
            }
        }

        if modifiers.control || modifiers.platform {
            match key {
                "c" => {
                    if let Some(model) = self.model_for(field) {
                        let text = model.copy();
                        if !text.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                            self.status = "Seleksi disalin".to_string();
                        }
                    }
                    cx.notify();
                    return;
                }
                "x" => {
                    if !field.is_readonly() {
                        self.push_undo(field, false);
                        if let Some(model) = self.model_for(field) {
                            let text = model.cut();
                            if !text.is_empty() {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                                self.status = "Seleksi dipotong".to_string();
                            }
                        }
                        self.after_edit();
                    }
                    cx.notify();
                    return;
                }
                "v" => {
                    if !field.is_readonly() && field != FocusField::None {
                        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                            let text = if field.is_multiline() {
                                text
                            } else {
                                text.replace(['\n', '\r'], " ")
                            };
                            self.push_undo(field, false);
                            if let Some(model) = self.model_for(field) {
                                model.insert(&text);
                            }
                            self.after_edit();
                            self.status = "Ditempel dari clipboard".to_string();
                        }
                    }
                    cx.notify();
                    return;
                }
                "z" => {
                    if modifiers.shift {
                        self.redo_field(field);
                    } else {
                        self.undo_field(field);
                    }
                    self.after_edit();
                    cx.notify();
                    return;
                }
                "y" => {
                    self.redo_field(field);
                    self.after_edit();
                    cx.notify();
                    return;
                }
                "a" => {
                    if let Some(model) = self.model_for(field) {
                        model.select_all();
                    }
                    cx.notify();
                    return;
                }
                _ => {}
            }
            // Aksi aplikasi dari keybindings efektif.
            if let Some(chord) = domain::actions::chord_from_parts(
                modifiers.control,
                modifiers.platform,
                modifiers.alt,
                modifiers.shift,
                key,
            ) {
                let bindings = domain::actions::effective_keybindings(&self.settings.keybindings);
                if let Some(action) = domain::actions::action_for_chord(&bindings, &chord) {
                    self.execute_app_action(action, cx);
                    return;
                }
            }
            cx.notify();
            return;
        }
        if modifiers.alt && modifiers.shift && key == "f" {
            self.prettify_body(cx);
            return;
        }

        match key {
            "escape" => {
                self.overlay = Overlay::None;
                self.overlay_anchor = None;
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
                } else if field.is_multiline() && !field.is_readonly() {
                    self.push_undo(field, false);
                    if let Some(model) = self.model_for(field) {
                        model.insert("\n");
                    }
                    self.after_edit();
                } else if matches!(field, FocusField::KvKey | FocusField::KvValue) {
                    let kind = if self.editor_tab == EditorTab::Params {
                        "param"
                    } else {
                        "header"
                    };
                    self.upsert_kv(kind);
                } else if matches!(field, FocusField::EnvKey | FocusField::EnvValue) {
                    self.upsert_env_var(cx);
                } else if matches!(
                    field,
                    FocusField::CookieName | FocusField::CookieValue | FocusField::CookieDomain
                ) {
                    self.upsert_cookie(cx);
                } else if field == FocusField::WsDraft {
                    self.ws_intent(crate::workbench::streaming::WsIntent::SendMessage, cx);
                } else if field == FocusField::GrpcProtoPath {
                    self.grpc_intent(crate::workbench::streaming::GrpcIntent::LoadSchema, cx);
                } else if field == FocusField::Url {
                    self.send(cx);
                }
            }
            "backspace" | "delete" => {
                if !field.is_readonly() {
                    self.push_undo(field, true);
                    if let Some(model) = self.model_for(field) {
                        if key == "backspace" {
                            model.backspace();
                        } else {
                            model.delete();
                        }
                    }
                    self.after_edit();
                }
            }
            "left" => {
                if modifiers.alt {
                    self.move_word(field, false, modifiers.shift);
                } else if let Some(model) = self.model_for(field) {
                    model.move_left(modifiers.shift);
                }
            }
            "right" => {
                if modifiers.alt {
                    self.move_word(field, true, modifiers.shift);
                } else if let Some(model) = self.model_for(field) {
                    model.move_right(modifiers.shift);
                }
            }
            "up" => {
                if let Some(model) = self.model_for(field) {
                    model.move_up(modifiers.shift);
                }
            }
            "down" => {
                if let Some(model) = self.model_for(field) {
                    model.move_down(modifiers.shift);
                }
            }
            "home" => {
                if let Some(model) = self.model_for(field) {
                    if field.is_multiline() {
                        model.move_line_start(modifiers.shift);
                    } else {
                        model.move_home(modifiers.shift);
                    }
                }
            }
            "end" => {
                if let Some(model) = self.model_for(field) {
                    if field.is_multiline() {
                        model.move_line_end(modifiers.shift);
                    } else {
                        model.move_end(modifiers.shift);
                    }
                }
            }
            "tab" => {
                if field.is_multiline() && !field.is_readonly() {
                    self.push_undo(field, false);
                    if let Some(model) = self.model_for(field) {
                        model.insert("  ");
                    }
                    self.after_edit();
                } else {
                    self.focus = match field {
                        FocusField::DialogInput => FocusField::DialogInput2,
                        FocusField::KvKey => FocusField::KvValue,
                        FocusField::EnvKey => FocusField::EnvValue,
                        FocusField::CookieName => FocusField::CookieValue,
                        FocusField::CookieValue => FocusField::CookieDomain,
                        FocusField::Url => FocusField::Body,
                        _ => FocusField::Url,
                    };
                }
            }
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    if !text.is_empty() && field != FocusField::None && !field.is_readonly() {
                        self.push_undo(field, true);
                        if let Some(model) = self.model_for(field) {
                            model.insert(text);
                        }
                        self.after_edit();
                    }
                }
            }
        }
        self.ensure_focused_caret_visible();
        self.schedule_autosave(cx);
        cx.notify();
    }

    fn move_word(&mut self, field: FocusField, forward: bool, extend: bool) {
        let Some(model) = self.model_for(field) else {
            return;
        };
        let chars: Vec<char> = model.value().chars().collect();
        let mut at = model.selection().head;
        if forward {
            while at < chars.len() && !chars[at].is_alphanumeric() {
                at += 1;
            }
            while at < chars.len() && chars[at].is_alphanumeric() {
                at += 1;
            }
        } else {
            while at > 0 && !chars[at - 1].is_alphanumeric() {
                at -= 1;
            }
            while at > 0 && chars[at - 1].is_alphanumeric() {
                at -= 1;
            }
        }
        model.set_caret(at, extend);
    }

    fn ensure_focused_caret_visible(&mut self) {
        let field = self.focus;
        let viewport = match field {
            FocusField::Url => (self.window_width - self.sidebar_width - 420.0).max(160.0),
            FocusField::Search | FocusField::HistoryFilter => {
                (self.sidebar_width - 48.0).max(120.0)
            }
            _ => 520.0,
        };
        if let Some(model) = self.model_for(field) {
            model.ensure_caret_visible(viewport, 7.8, 10.0);
        }
    }

    fn after_edit(&mut self) {
        match self.focus {
            FocusField::Url
            | FocusField::Body
            | FocusField::BodyMeta
            | FocusField::AuthToken
            | FocusField::AuthUser
            | FocusField::AuthPass
            | FocusField::AuthKey
            | FocusField::AuthValue
            | FocusField::AuthDomain
            | FocusField::AuthConsumerKey
            | FocusField::AuthConsumerSecret
            | FocusField::AuthTokenSecret
            | FocusField::AuthTokenUrl
            | FocusField::AuthAuthUrl
            | FocusField::AuthClientId
            | FocusField::AuthClientSecret
            | FocusField::AuthScope
            | FocusField::AuthRedirectUri
            | FocusField::AuthAccessToken
            | FocusField::AuthRefreshToken
            | FocusField::AuthAuthorizationCode
            | FocusField::AuthAccessKey
            | FocusField::AuthSecretKey
            | FocusField::AuthRegion
            | FocusField::AuthService
            | FocusField::AuthSessionToken
            | FocusField::AuthClientToken
            | FocusField::AuthEdgeClientSecret
            | FocusField::AuthEdgeAccessToken
            | FocusField::Docs
            | FocusField::ScriptPre
            | FocusField::ScriptPost
            | FocusField::ScriptTests
            | FocusField::ReqTimeout
            | FocusField::ReqRedirects
            | FocusField::GrpcProtoPath => self.apply_editor_to_document(),
            // Draft pesan WS bukan bagian dokumen request, dan
            // editor .env baru ditulis saat tombol Simpan ditekan.
            FocusField::WsDraft | FocusField::EnvFile => {}
            FocusField::Palette => self.palette_index = 0,
            field => self.apply_settings_input(field),
        }
    }
}
