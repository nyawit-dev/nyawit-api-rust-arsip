//! Panel sidebar: workspace switcher, drawer Koleksi/Env/Riwayat, pohon.
use gpui::{div, prelude::*, px, AnyElement, Context, Entity};
use ui::{Button, ButtonVariant, Chip, EmptyState, IconButton, TextField, TreeRow};

use crate::shell::{
    click, method_color, DrawerTab, EntityRef, FocusField, Overlay, PromptKind, Shell,
};

#[allow(clippy::too_many_lines)]
pub(crate) fn sidebar(
    shell: &Shell,
    entity: &Entity<Shell>,
    _cx: &mut Context<Shell>,
) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    let workspace_name = shell.store.workspace.active_name().to_string();
    let mut column = div()
        .flex()
        .flex_col()
        .w(px(272.0))
        .flex_none()
        .h_full()
        .bg(c.sidebar_bg)
        .border_r_1()
        .border_color(c.border_subtle)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.md))
                .h(px(theme.metrics.title_bar_height))
                .px(px(theme.spacing.lg))
                .child(
                    Button::new("ws-switch", format!("◈ {workspace_name} ▾"))
                        .variant(ButtonVariant::Ghost)
                        .tooltip("Ganti / kelola workspace")
                        .on_click(click(entity, |shell, cx| {
                            shell.overlay = Overlay::WorkspaceMenu;
                            cx.notify();
                        })),
                )
                .child(div().flex_1())
                .child(
                    IconButton::new("ws-new", "+")
                        .tooltip("Workspace baru")
                        .on_click(click(entity, |shell, cx| {
                            shell.prompt(PromptKind::NewWorkspace, "", cx);
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(theme.spacing.sm))
                .px(px(theme.spacing.lg))
                .pb(px(theme.spacing.md))
                .child(drawer_chip(
                    shell,
                    entity,
                    DrawerTab::Collections,
                    "Koleksi",
                ))
                .child(drawer_chip(shell, entity, DrawerTab::Environments, "Env"))
                .child(drawer_chip(shell, entity, DrawerTab::History, "Riwayat")),
        )
        .child(
            div()
                .px(px(theme.spacing.lg))
                .pb(px(theme.spacing.md))
                .child(
                    TextField::new("search", shell.search.clone())
                        .placeholder("Cari koleksi, folder, request…  Ctrl+K")
                        .prefix_glyph("⌕")
                        .highlight_variables(false)
                        .focused(shell.focus == FocusField::Search)
                        .on_click(click(entity, |shell, cx| {
                            shell.focus = FocusField::Search;
                            cx.notify();
                        })),
                ),
        );
    let body: AnyElement = match shell.drawer {
        DrawerTab::Collections => collections_panel(shell, entity),
        DrawerTab::Environments => environments_panel(shell, entity),
        DrawerTab::History => history_panel(shell, entity),
    };
    column = column.child(
        div()
            .id("drawer-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(body),
    );
    column.into_any_element()
}

#[allow(clippy::too_many_lines)]
fn drawer_chip(
    shell: &Shell,
    entity: &Entity<Shell>,
    tab: DrawerTab,
    label: &'static str,
) -> AnyElement {
    Chip::new(format!("drawer-{label}"), label)
        .selected(shell.drawer == tab)
        .on_click(click(entity, move |shell, cx| {
            shell.drawer = tab;
            cx.notify();
        }))
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn collections_panel(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let query = shell.search.value().trim().to_lowercase();
    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(theme.spacing.xs))
        .pb(px(theme.spacing.xl))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(theme.spacing.sm))
                .px(px(theme.spacing.lg))
                .pb(px(theme.spacing.sm))
                .child(
                    Button::new("col-new", "+ Koleksi")
                        .variant(ButtonVariant::Ghost)
                        .on_click(click(entity, |shell, cx| {
                            shell.prompt(PromptKind::NewCollection, "", cx);
                        })),
                )
                .child(
                    Button::new("col-import", "⇩ Import")
                        .variant(ButtonVariant::Ghost)
                        .tooltip("Import Bruno/Postman/OpenAPI/YAML dari path")
                        .on_click(click(entity, |shell, cx| {
                            shell.prompt(PromptKind::ImportCollection, "", cx);
                        })),
                ),
        );
    if shell.store.collections.collections().is_empty() {
        return column
            .child(EmptyState::new(
                "col-empty",
                "Belum ada koleksi",
                "Buat koleksi baru atau import project Bruno/Postman.",
            ))
            .into_any_element();
    }
    for collection in shell.store.collections.collections() {
        if !query.is_empty()
            && !collection.name.to_lowercase().contains(&query)
            && !collection.requests.iter().any(|r| {
                r.name.to_lowercase().contains(&query) || r.url.to_lowercase().contains(&query)
            })
        {
            continue;
        }
        let name = collection.name.clone();
        let expanded = shell.expanded.contains(&name) || !query.is_empty();
        let toggle_name = name.clone();
        let menu_name = name.clone();
        column = column.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .child(
                    div().flex_1().min_w_0().child(
                        TreeRow::new(format!("col-{name}"), name.clone())
                            .expandable(true)
                            .expanded(expanded)
                            .glyph("▦")
                            .trailing(format!("{}", collection.requests.len()))
                            .selected(shell.selected_collection.as_deref() == Some(name.as_str()))
                            .on_click(click(entity, move |shell, cx| {
                                shell.selected_collection = Some(toggle_name.clone());
                                if !shell.expanded.remove(&toggle_name) {
                                    shell.expanded.insert(toggle_name.clone());
                                }
                                cx.notify();
                            })),
                    ),
                )
                .child(
                    IconButton::new(format!("col-menu-{name}"), "⋯")
                        .tooltip("Aksi koleksi")
                        .on_click(click(entity, move |shell, cx| {
                            shell.overlay =
                                Overlay::EntityMenu(EntityRef::Collection(menu_name.clone()));
                            cx.notify();
                        })),
                ),
        );
        if !expanded {
            continue;
        }
        for folder in &collection.folders {
            if folder.name.contains('/') {
                continue;
            }
            column = column.child(folder_rows(
                shell,
                entity,
                collection,
                &folder.name,
                1,
                &query,
            ));
        }
        for request in collection.requests.iter().filter(|r| r.folder.is_none()) {
            column = column.child(request_row(
                shell,
                entity,
                &collection.name,
                None,
                request,
                1,
                &query,
            ));
        }
    }
    column.into_any_element()
}

#[allow(clippy::too_many_lines)]
fn folder_rows(
    shell: &Shell,
    entity: &Entity<Shell>,
    collection: &domain::models::Collection,
    path: &str,
    depth: usize,
    query: &str,
) -> AnyElement {
    let key = format!("{}\u{1f}{path}", collection.name);
    let expanded = shell.expanded.contains(&key) || !query.is_empty();
    let leaf = path.rsplit('/').next().unwrap_or(path).to_string();
    let toggle_key = key.clone();
    let menu_ref = EntityRef::Folder(collection.name.clone(), path.to_string());
    let mut column = div().flex().flex_col().child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .child(
                div().flex_1().min_w_0().child(
                    TreeRow::new(format!("folder-{key}"), leaf)
                        .depth(depth)
                        .expandable(true)
                        .expanded(expanded)
                        .glyph("▸")
                        .on_click(click(entity, move |shell, cx| {
                            if !shell.expanded.remove(&toggle_key) {
                                shell.expanded.insert(toggle_key.clone());
                            }
                            cx.notify();
                        })),
                ),
            )
            .child(
                IconButton::new(format!("folder-menu-{key}"), "⋯")
                    .tooltip("Aksi folder")
                    .on_click(click(entity, move |shell, cx| {
                        shell.overlay = Overlay::EntityMenu(menu_ref.clone());
                        cx.notify();
                    })),
            ),
    );
    if expanded {
        let prefix = format!("{path}/");
        for folder in &collection.folders {
            if let Some(rest) = folder.name.strip_prefix(&prefix) {
                if !rest.contains('/') {
                    column = column.child(folder_rows(
                        shell,
                        entity,
                        collection,
                        &folder.name,
                        depth + 1,
                        query,
                    ));
                }
            }
        }
        for request in collection
            .requests
            .iter()
            .filter(|r| r.folder.as_deref() == Some(path))
        {
            column = column.child(request_row(
                shell,
                entity,
                &collection.name,
                Some(path),
                request,
                depth + 1,
                query,
            ));
        }
    }
    column.into_any_element()
}

#[allow(clippy::too_many_lines)]
fn request_row(
    shell: &Shell,
    entity: &Entity<Shell>,
    collection: &str,
    folder: Option<&str>,
    request: &domain::models::ApiRequest,
    depth: usize,
    query: &str,
) -> AnyElement {
    if !query.is_empty()
        && !request.name.to_lowercase().contains(query)
        && !request.url.to_lowercase().contains(query)
    {
        return div().into_any_element();
    }
    let theme = shell.theme.clone();
    let collection_name = collection.to_string();
    let folder_name = folder.map(ToString::to_string);
    let request_name = request.name.clone();
    let open_collection = collection_name.clone();
    let open_folder = folder_name.clone();
    let open_name = request_name.clone();
    let menu_ref = EntityRef::Request(collection_name, folder_name, request_name.clone());
    div()
        .flex()
        .flex_row()
        .items_center()
        .child(
            div().flex_1().min_w_0().child(
                TreeRow::new(
                    format!("req-{collection}-{folder:?}-{request_name}"),
                    request_name.clone(),
                )
                .depth(depth)
                .glyph(request.method.to_string())
                .glyph_color(method_color(&theme, request.method))
                .on_click(click(entity, move |shell, cx| {
                    shell.open_request(&open_collection, open_folder.as_deref(), &open_name, cx);
                })),
            ),
        )
        .child(
            IconButton::new(
                format!("req-menu-{collection}-{folder:?}-{request_name}"),
                "⋯",
            )
            .tooltip("Aksi request")
            .on_click(click(entity, move |shell, cx| {
                shell.overlay = Overlay::EntityMenu(menu_ref.clone());
                cx.notify();
            })),
        )
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn environments_panel(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(theme.spacing.xs))
        .pb(px(theme.spacing.xl))
        .child(
            div()
                .px(px(theme.spacing.lg))
                .pb(px(theme.spacing.sm))
                .child(
                    Button::new("env-new", "+ Environment")
                        .variant(ButtonVariant::Ghost)
                        .on_click(click(entity, |shell, cx| {
                            shell.prompt(PromptKind::NewEnvironment, "", cx);
                        })),
                ),
        );
    if shell.store.collections.environments().is_empty() {
        return column
            .child(EmptyState::new(
                "env-empty",
                "Belum ada environment",
                "Buat environment untuk variabel {{baseUrl}} dan sejenisnya.",
            ))
            .into_any_element();
    }
    for env in shell.store.collections.environments() {
        let name = env.name.clone();
        let select_name = name.clone();
        let menu_name = name.clone();
        let active = shell.store.collections.active_environment_name() == Some(name.as_str());
        column = column.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .child(
                    div().flex_1().min_w_0().child(
                        TreeRow::new(format!("env-{name}"), name.clone())
                            .glyph("⬢")
                            .trailing(format!("{} var", env.variables.len()))
                            .selected(active)
                            .on_click(click(entity, move |shell, cx| {
                                let _ = shell
                                    .store
                                    .collections
                                    .select_environment(Some(&select_name));
                                shell.persist_environments();
                                shell.status = format!("Environment {select_name} aktif");
                                cx.notify();
                            })),
                    ),
                )
                .child(
                    IconButton::new(format!("env-menu-{name}"), "⋯")
                        .tooltip("Aksi environment")
                        .on_click(click(entity, move |shell, cx| {
                            shell.overlay =
                                Overlay::EntityMenu(EntityRef::Environment(menu_name.clone()));
                            cx.notify();
                        })),
                ),
        );
        if active {
            for (key, value) in &env.variables {
                column = column.child(
                    div()
                        .px(px(theme.spacing.xxxl))
                        .py(px(theme.spacing.xs))
                        .text_size(px(theme.type_scale.small))
                        .text_color(theme.colors.text_secondary)
                        .child(format!("{key} = {value}")),
                );
            }
        }
    }
    column.into_any_element()
}

#[allow(clippy::too_many_lines)]
fn history_panel(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(theme.spacing.xs))
        .pb(px(theme.spacing.xl))
        .child(
            div()
                .px(px(theme.spacing.lg))
                .pb(px(theme.spacing.sm))
                .child(
                    Button::new("hist-clear", "Bersihkan riwayat")
                        .variant(ButtonVariant::Ghost)
                        .disabled(shell.history.is_empty())
                        .on_click(click(entity, |shell, cx| {
                            shell.overlay =
                                Overlay::Confirm(crate::shell::ConfirmKind::ClearHistory);
                            cx.notify();
                        })),
                ),
        );
    if shell.history.is_empty() {
        return column
            .child(EmptyState::new(
                "hist-empty",
                "Belum ada riwayat",
                "Request yang dikirim akan muncul di sini.",
            ))
            .into_any_element();
    }
    for (index, entry) in shell.history.iter().enumerate().rev().take(100) {
        let request = entry.request.clone();
        column = column.child(
            TreeRow::new(
                format!("hist-{index}"),
                format!("{} {}", entry.request.method, entry.request.name),
            )
            .glyph(entry.status.to_string())
            .trailing(entry.at.clone())
            .on_click(click(entity, move |shell, cx| {
                shell.store.documents.open_untitled(request.clone());
                shell.sync_editor_from_document();
                cx.notify();
            })),
        );
    }
    let _ = theme;
    column.into_any_element()
}
