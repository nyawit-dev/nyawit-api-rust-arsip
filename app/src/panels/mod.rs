//! Panel sidebar: workspace switcher, drawer Koleksi/Env/Riwayat/
//! Cookie/Runner, pohon koleksi (urutan natural, cari folder juga).
use gpui::{div, prelude::*, px, AnyElement, Context, Entity};
use ui::{Badge, Button, ButtonVariant, Chip, EmptyState, IconButton, Switch, Tone, TreeRow};

use crate::shell::{
    click, click_at, click_trigger, dotenv_problems, entity_menu_anchor, mask_value, method_color,
    multiline_field, natural_cmp, status_tone, text_field, trigger_wrap, ConfirmKind, DrawerTab,
    EntityRef, FocusField, Overlay, PromptKind, Shell,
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
        .w(px(shell.sidebar_width))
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
                .child(trigger_wrap(
                    shell.workspace_trigger.clone(),
                    Button::new("ws-switch", format!("◈ {workspace_name} ▾"))
                        .variant(ButtonVariant::Ghost)
                        .tooltip("Ganti / kelola workspace")
                        .on_click(click_trigger(
                            entity,
                            shell.workspace_trigger.clone(),
                            false,
                            |shell, cx| {
                                shell.overlay = Overlay::WorkspaceMenu;
                                cx.notify();
                            },
                        )),
                ))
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
                .flex_wrap()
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
                .child(drawer_chip(shell, entity, DrawerTab::History, "Riwayat"))
                .child(drawer_chip(shell, entity, DrawerTab::Cookies, "Cookie"))
                .child(drawer_chip(shell, entity, DrawerTab::Runner, "Runner")),
        )
        .child(
            div()
                .px(px(theme.spacing.lg))
                .pb(px(theme.spacing.md))
                .child(
                    text_field(
                        shell,
                        entity,
                        "search",
                        shell.search.clone(),
                        FocusField::Search,
                        search_placeholder(shell.sidebar_width),
                        false,
                    )
                    .prefix_glyph("⌕")
                    .highlight_variables(false),
                ),
        );
    let body: AnyElement = match shell.drawer {
        DrawerTab::Collections => collections_panel(shell, entity),
        DrawerTab::Environments => environments_panel(shell, entity),
        DrawerTab::History => history_panel(shell, entity),
        DrawerTab::Cookies => cookies_panel(shell, entity),
        DrawerTab::Runner => runner_panel(shell, entity),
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

/// Placeholder pencarian sidebar menyesuaikan lebar sidebar:
/// petunjuk `Ctrl+F` (lalu daftar objeknya) dibuang bertahap saat
/// sidebar dipersempit splitter, agar teks tidak terpotong di tepi
/// kanan field (screenshot 11, sidebar ~245px).
fn search_placeholder(sidebar_width: f32) -> &'static str {
    if sidebar_width >= 340.0 {
        "Cari koleksi, folder, request…  Ctrl+F"
    } else if sidebar_width >= 280.0 {
        "Cari koleksi, folder, request…"
    } else {
        "Cari koleksi…"
    }
}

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

/// Apakah folder (atau turunan/request di dalamnya) cocok pencarian.
fn folder_matches(collection: &domain::models::Collection, path: &str, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    if path.to_lowercase().contains(query) {
        return true;
    }
    let prefix = format!("{path}/");
    collection.folders.iter().any(|folder| {
        folder.name.starts_with(&prefix) && folder.name.to_lowercase().contains(query)
    }) || collection.requests.iter().any(|request| {
        request
            .folder
            .as_deref()
            .is_some_and(|folder| folder == path || folder.starts_with(&prefix))
            && (request.name.to_lowercase().contains(query)
                || request.url.to_lowercase().contains(query))
    })
}

fn collection_matches(collection: &domain::models::Collection, query: &str) -> bool {
    query.is_empty()
        || collection.name.to_lowercase().contains(query)
        || collection
            .folders
            .iter()
            .any(|folder| folder.name.to_lowercase().contains(query))
        || collection.requests.iter().any(|request| {
            request.name.to_lowercase().contains(query)
                || request.url.to_lowercase().contains(query)
        })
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
                        .tooltip("Import Bruno/Postman/OpenAPI/YAML")
                        .on_click(click(entity, |shell, cx| {
                            shell.prompt(PromptKind::ImportCollection, "", cx);
                        })),
                ),
        );
    if shell.store.collections.collections().is_empty() {
        return column
            .child(EmptyState::message(
                "col-empty",
                "Belum ada koleksi",
                "Buat koleksi baru atau import project Bruno/Postman.",
            ))
            .into_any_element();
    }
    let mut any_visible = false;
    let mut collections: Vec<&domain::models::Collection> =
        shell.store.collections.collections().iter().collect();
    collections.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    for collection in collections {
        if !collection_matches(collection, &query) {
            continue;
        }
        any_visible = true;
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
                        .on_click(click_at(entity, move |shell, position, cx| {
                            shell.overlay_anchor = Some(entity_menu_anchor(position));
                            shell.overlay =
                                Overlay::EntityMenu(EntityRef::Collection(menu_name.clone()));
                            cx.notify();
                        })),
                ),
        );
        if !expanded {
            continue;
        }
        // Nama koleksi yang cocok menampilkan seluruh isinya.
        let inner_query: &str =
            if !query.is_empty() && collection.name.to_lowercase().contains(&query) {
                ""
            } else {
                &query
            };
        let mut top_folders: Vec<&str> = collection
            .folders
            .iter()
            .map(|folder| folder.name.as_str())
            .filter(|folder| !folder.contains('/'))
            .collect();
        top_folders.sort_by(|a, b| natural_cmp(a, b));
        for folder in top_folders {
            if folder_matches(collection, folder, inner_query) {
                column = column.child(folder_rows(
                    shell,
                    entity,
                    collection,
                    folder,
                    1,
                    inner_query,
                ));
            }
        }
        let mut root_requests: Vec<&domain::models::ApiRequest> = collection
            .requests
            .iter()
            .filter(|request| request.folder.is_none())
            .collect();
        root_requests.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        for request in root_requests {
            column = column.child(request_row(
                shell,
                entity,
                &collection.name,
                None,
                request,
                1,
                inner_query,
            ));
        }
    }
    if !any_visible {
        column = column.child(EmptyState::message(
            "col-search-empty",
            "Tidak ada hasil pencarian",
            "Tidak ada koleksi, folder, atau request yang cocok dengan kata kunci.",
        ));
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
    // Tanpa glyph chevron manual: TreeRow menggambar chevronnya
    // sendiri dari expandable/expanded (tidak lagi ganda).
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
                    .on_click(click_at(entity, move |shell, position, cx| {
                        shell.overlay_anchor = Some(entity_menu_anchor(position));
                        shell.overlay = Overlay::EntityMenu(menu_ref.clone());
                        cx.notify();
                    })),
            ),
    );
    if expanded {
        let prefix = format!("{path}/");
        let mut children: Vec<&str> = collection
            .folders
            .iter()
            .filter_map(|folder| folder.name.strip_prefix(&prefix))
            .filter(|rest| !rest.contains('/'))
            .map(|rest| {
                collection
                    .folders
                    .iter()
                    .find(|folder| folder.name == format!("{prefix}{rest}"))
                    .map_or("", |folder| folder.name.as_str())
            })
            .collect();
        children.sort_by(|a, b| natural_cmp(a, b));
        for child in children {
            if folder_matches(collection, child, query) {
                column = column.child(folder_rows(
                    shell,
                    entity,
                    collection,
                    child,
                    depth + 1,
                    query,
                ));
            }
        }
        let mut requests: Vec<&domain::models::ApiRequest> = collection
            .requests
            .iter()
            .filter(|request| request.folder.as_deref() == Some(path))
            .collect();
        requests.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        // Bila nama folder sendiri yang cocok, tampilkan semua isinya.
        let folder_itself_matches = !query.is_empty() && path.to_lowercase().contains(query);
        for request in requests {
            column = column.child(request_row(
                shell,
                entity,
                &collection.name,
                Some(path),
                request,
                depth + 1,
                if folder_itself_matches { "" } else { query },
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
                .method(request.method.to_string())
                .method_color(method_color(&theme, request.method))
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
            .on_click(click_at(entity, move |shell, position, cx| {
                shell.overlay_anchor = Some(entity_menu_anchor(position));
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
        )
        .child(env_file_section(shell, entity));
    if shell.store.collections.environments().is_empty() {
        return column
            .child(EmptyState::message(
                "env-empty",
                "Belum ada environment",
                "Buat environment untuk variabel {{baseUrl}} dan sejenisnya.",
            ))
            .into_any_element();
    }
    let mut envs: Vec<&domain::models::Environment> =
        shell.store.collections.environments().iter().collect();
    envs.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    for env in envs {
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
                        .on_click(click_at(entity, move |shell, position, cx| {
                            shell.overlay_anchor = Some(entity_menu_anchor(position));
                            shell.overlay =
                                Overlay::EntityMenu(EntityRef::Environment(menu_name.clone()));
                            cx.notify();
                        })),
                ),
        );
        if active {
            if env.variables.is_empty() {
                column = column.child(
                    div()
                        .px(px(theme.spacing.xxxl))
                        .py(px(theme.spacing.sm))
                        .text_size(px(theme.type_scale.small))
                        .text_color(theme.colors.text_muted)
                        .child("Belum ada variabel. Tambah di bawah."),
                );
            }
            for (key, value) in &env.variables {
                let secret = env.secrets.iter().any(|candidate| candidate == key);
                let revealed = shell.env_revealed.contains(key);
                let shown = if secret && !revealed {
                    mask_value(value)
                } else if value.is_empty() {
                    "(kosong)".to_string()
                } else {
                    value.clone()
                };
                let edit_key = key.clone();
                let edit_value = value.clone();
                let delete_key = key.clone();
                let secret_key = key.clone();
                let reveal_key = key.clone();
                column = column.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(theme.spacing.sm))
                        .px(px(theme.spacing.xl))
                        .py(px(theme.spacing.xs))
                        .child(
                            div()
                                .flex_none()
                                .w(px(110.0))
                                .truncate()
                                .font_family(theme.mono_font.clone())
                                .text_size(px(theme.type_scale.small))
                                .text_color(theme.colors.variable)
                                .child(key.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_family(theme.mono_font.clone())
                                .text_size(px(theme.type_scale.small))
                                .text_color(theme.colors.text_secondary)
                                .child(shown),
                        )
                        .when(secret, |el| {
                            el.child(
                                IconButton::new(format!("env-reveal-{key}"), "◉")
                                    .tooltip(if revealed {
                                        "Sembunyikan nilai secret"
                                    } else {
                                        "Tampilkan nilai secret"
                                    })
                                    .selected(revealed)
                                    .on_click(click(entity, move |shell, cx| {
                                        if !shell.env_revealed.remove(&reveal_key) {
                                            shell.env_revealed.insert(reveal_key.clone());
                                        }
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            IconButton::new(format!("env-secret-{key}"), "⚿")
                                .tooltip(if secret {
                                    "Secret (dimask) — klik untuk melepas"
                                } else {
                                    "Tandai sebagai secret"
                                })
                                .selected(secret)
                                .on_click(click(entity, move |shell, cx| {
                                    shell.toggle_env_secret(&secret_key, cx);
                                })),
                        )
                        .child(
                            IconButton::new(format!("env-edit-{key}"), "✎")
                                .tooltip("Sunting variabel")
                                .on_click(click(entity, move |shell, cx| {
                                    shell.env_key.set_value(edit_key.clone());
                                    shell.env_value.set_value(edit_value.clone());
                                    shell.env_edit_key = Some(edit_key.clone());
                                    shell.focus = FocusField::EnvValue;
                                    cx.notify();
                                })),
                        )
                        .child(
                            IconButton::new(format!("env-del-{key}"), "×")
                                .tooltip("Hapus variabel")
                                .danger(true)
                                .on_click(click(entity, move |shell, cx| {
                                    shell.delete_env_var(&delete_key, cx);
                                })),
                        ),
                );
            }
            column = column.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(theme.spacing.sm))
                    .px(px(theme.spacing.lg))
                    .pt(px(theme.spacing.md))
                    .child(text_field(
                        shell,
                        entity,
                        "env-key",
                        shell.env_key.clone(),
                        FocusField::EnvKey,
                        "nama_variabel",
                        true,
                    ))
                    .child(text_field(
                        shell,
                        entity,
                        "env-value",
                        shell.env_value.clone(),
                        FocusField::EnvValue,
                        "nilai (boleh kosong)",
                        true,
                    ))
                    .child(
                        div().flex().flex_row().child(
                            Button::new(
                                "env-save-var",
                                if shell.env_edit_key.is_some() {
                                    "Simpan variabel"
                                } else {
                                    "+ Tambah variabel"
                                },
                            )
                            .variant(ButtonVariant::Secondary)
                            .on_click(click(entity, |shell, cx| {
                                shell.upsert_env_var(cx);
                            })),
                        ),
                    ),
            );
        }
    }
    column.into_any_element()
}

/// Editor file `.env` mentah (folder workspace aktif), berdampingan
/// dengan CRUD environment YAML di bawahnya: buka, sunting
/// multi-baris persis apa adanya (komentar/urutan dipertahankan),
/// simpan, muat ulang dari disk, tutup. Indikator kotor +
/// peringatan validasi (duplikat/nama tidak valid) tampil live.
#[allow(clippy::too_many_lines)]
fn env_file_section(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(theme.spacing.sm))
        .px(px(theme.spacing.lg))
        .pb(px(theme.spacing.md));
    if !shell.env_file_open {
        return column
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(theme.spacing.sm))
                    .child(
                        Button::new("env-file-open", "Buka file .env")
                            .variant(ButtonVariant::Secondary)
                            .tooltip("Sunting .env mentah di folder workspace aktif")
                            .on_click(click(entity, |shell, cx| {
                                shell.open_env_file(cx);
                            })),
                    ),
            )
            .child(
                div()
                    .text_size(px(theme.type_scale.small))
                    .text_color(theme.colors.text_muted)
                    .child("File .env mentah di folder workspace, di samping environment YAML."),
            )
            .into_any_element();
    }
    let dirty = shell.env_file.value() != shell.env_file_saved;
    let path_label = shell
        .env_file_path
        .as_ref()
        .map_or_else(|| ".env".to_string(), |path| path.display().to_string());
    let problems = dotenv_problems(shell.env_file.value());
    let entries = domain::DotEnvDocument::parse(shell.env_file.value())
        .entries()
        .len();
    column = column
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.sm))
                .child(
                    div()
                        .flex_none()
                        .child(Badge::new("env-file-badge", ".env").tone(Tone::Accent)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(theme.mono_font.clone())
                        .text_size(px(theme.type_scale.small))
                        .text_color(theme.colors.text_secondary)
                        .child(path_label),
                )
                .child(
                    div().flex_none().child(
                        Badge::new(
                            "env-file-state",
                            if dirty { "belum disimpan" } else { "tersimpan" },
                        )
                        .tone(if dirty {
                            Tone::Warning
                        } else {
                            Tone::Success
                        }),
                    ),
                ),
        )
        .child(div().flex().flex_col().h(px(240.0)).child(multiline_field(
            shell,
            entity,
            "env-file-editor",
            shell.env_file.clone(),
            FocusField::EnvFile,
            "# komentar\nAPI_URL=http://localhost:3000\nTOKEN={{secret}}",
        )))
        .child(
            div()
                .text_size(px(theme.type_scale.small))
                .text_color(theme.colors.text_muted)
                .child(format!(
                    "{entries} variabel terbaca · format KUNCI=nilai, komentar # dipertahankan"
                )),
        );
    for problem in problems.iter().take(4) {
        column = column.child(
            div()
                .text_size(px(theme.type_scale.small))
                .text_color(theme.colors.warning)
                .child(format!("⚠ {problem}")),
        );
    }
    column
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(theme.spacing.sm))
                .child(
                    Button::new("env-file-save", "Simpan .env")
                        .variant(ButtonVariant::Primary)
                        .disabled(!dirty)
                        .on_click(click(entity, |shell, cx| {
                            shell.save_env_file(cx);
                        })),
                )
                .child(
                    Button::new("env-file-reload", "Muat ulang")
                        .variant(ButtonVariant::Secondary)
                        .tooltip("Buang suntingan, baca ulang dari disk")
                        .on_click(click(entity, |shell, cx| {
                            shell.reload_env_file(cx);
                        })),
                )
                .child(
                    Button::new("env-file-close", "Tutup")
                        .variant(ButtonVariant::Ghost)
                        .on_click(click(entity, |shell, cx| {
                            shell.close_env_file(cx);
                        })),
                ),
        )
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn history_panel(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let filter = shell.history_filter.value().trim().to_lowercase();
    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(theme.spacing.xs))
        .pb(px(theme.spacing.xl))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.sm))
                .px(px(theme.spacing.lg))
                .pb(px(theme.spacing.sm))
                .child(
                    Button::new("hist-clear", "Bersihkan riwayat")
                        .variant(ButtonVariant::Ghost)
                        .disabled(shell.history.is_empty())
                        .on_click(click(entity, |shell, cx| {
                            shell.overlay = Overlay::Confirm(ConfirmKind::ClearHistory);
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .px(px(theme.spacing.lg))
                .pb(px(theme.spacing.md))
                .child(
                    text_field(
                        shell,
                        entity,
                        "hist-filter",
                        shell.history_filter.clone(),
                        FocusField::HistoryFilter,
                        "Saring: nama, URL, metode, status…",
                        false,
                    )
                    .prefix_glyph("⌕")
                    .highlight_variables(false),
                ),
        );
    if shell.history.is_empty() {
        return column
            .child(EmptyState::message(
                "hist-empty",
                "Belum ada riwayat",
                "Request yang dikirim akan muncul di sini.",
            ))
            .into_any_element();
    }
    let mut any_visible = false;
    for (index, entry) in shell.history.iter().enumerate().rev().take(200) {
        if !filter.is_empty()
            && !entry.request.name.to_lowercase().contains(&filter)
            && !entry.request.url.to_lowercase().contains(&filter)
            && !entry
                .request
                .method
                .to_string()
                .to_lowercase()
                .contains(&filter)
            && !entry.status.to_string().contains(&filter)
        {
            continue;
        }
        any_visible = true;
        let entry_clone = entry.clone();
        column = column.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.sm))
                .px(px(theme.spacing.lg))
                .child(
                    div().flex_none().child(
                        Badge::new(format!("hist-status-{index}"), entry.status.to_string())
                            .tone(status_tone(entry.status)),
                    ),
                )
                .child(
                    div().flex_1().min_w_0().child(
                        TreeRow::new(
                            format!("hist-{index}"),
                            format!("{} {}", entry.request.method, entry.request.name),
                        )
                        .trailing(format!("{} ms", entry.duration_ms))
                        .tooltip(format!(
                            "{} · {} — klik untuk membuka request + response tersimpan{}",
                            entry.at,
                            entry.request.url,
                            if entry.response_body_truncated {
                                " (body dipotong di riwayat)"
                            } else if entry.response.is_none() {
                                " (riwayat lama: ringkasan saja)"
                            } else {
                                ""
                            }
                        ))
                        .on_click(click(entity, move |shell, cx| {
                            shell.apply_editor_to_document();
                            shell
                                .store
                                .documents
                                .open_untitled(entry_clone.request.clone());
                            shell.sync_editor_from_document();
                            // Pulihkan response penuh tersimpan
                            // (status/headers/body/timing); entri lama
                            // tanpa response jatuh ke ringkasan.
                            let has_full_response = entry_clone.response.is_some();
                            shell.response = Some(entry_clone.restored_response());
                            shell.response_error = None;
                            shell.response_tests.clear();
                            shell.response_logs.clear();
                            shell.response_started_at = Some(entry_clone.at.clone());
                            shell.sync_response_model();
                            shell.status = format!(
                                "Riwayat {} dibuka ({} · {} ms{})",
                                entry_clone.request.name,
                                entry_clone.status,
                                entry_clone.duration_ms,
                                if entry_clone.response_body_truncated {
                                    ", body response dipotong di riwayat"
                                } else if has_full_response {
                                    ", response tersimpan dimuat"
                                } else {
                                    ", riwayat lama tanpa response penuh"
                                }
                            );
                            cx.notify();
                        })),
                    ),
                ),
        );
    }
    if !any_visible {
        column = column.child(EmptyState::message(
            "hist-filter-empty",
            "Tidak ada riwayat yang cocok",
            "Ubah kata saringan riwayat.",
        ));
    }
    column.into_any_element()
}

#[allow(clippy::too_many_lines)]
fn cookies_panel(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(theme.spacing.xs))
        .pb(px(theme.spacing.xl))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.sm))
                .px(px(theme.spacing.lg))
                .pb(px(theme.spacing.sm))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(theme.type_scale.small))
                        .text_color(theme.colors.text_muted)
                        .child(format!(
                            "Cookie jar {} · {} cookie",
                            if shell.settings.cookies_enabled {
                                "aktif"
                            } else {
                                "nonaktif (Pengaturan > Jaringan)"
                            },
                            shell.cookies.cookies.len()
                        )),
                )
                .child(
                    Button::new("cookie-clear", "Bersihkan")
                        .variant(ButtonVariant::Ghost)
                        .disabled(shell.cookies.cookies.is_empty())
                        .on_click(click(entity, |shell, cx| {
                            shell.overlay = Overlay::Confirm(ConfirmKind::ClearCookies);
                            cx.notify();
                        })),
                ),
        );
    if shell.cookies.cookies.is_empty() {
        column = column.child(EmptyState::message(
            "cookie-empty",
            "Belum ada cookie",
            "Cookie dari Set-Cookie response tersimpan di sini, atau tambah manual di bawah.",
        ));
    }
    for cookie in &shell.cookies.cookies {
        let (domain, name, path) = (
            cookie.domain.clone(),
            cookie.name.clone(),
            cookie.path.clone(),
        );
        let flags = format!(
            "{}{}{}",
            if cookie.secure { " · Secure" } else { "" },
            if cookie.http_only { " · HttpOnly" } else { "" },
            cookie
                .expires_unix
                .map_or_else(|| " · sesi".to_string(), |exp| format!(" · exp {exp}"))
        );
        column = column.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.sm))
                .px(px(theme.spacing.lg))
                .py(px(theme.spacing.xs))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .truncate()
                                .font_family(theme.mono_font.clone())
                                .text_size(px(theme.type_scale.small))
                                .text_color(theme.colors.text)
                                .child(format!("{} = {}", cookie.name, mask_value(&cookie.value))),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(theme.type_scale.micro))
                                .text_color(theme.colors.text_muted)
                                .child(format!("{}{}{}", cookie.domain, cookie.path, flags)),
                        ),
                )
                .child(
                    IconButton::new(format!("cookie-del-{}-{}", cookie.domain, cookie.name), "×")
                        .tooltip("Hapus cookie")
                        .danger(true)
                        .on_click(click(entity, move |shell, cx| {
                            shell.cookies.delete(&domain, &name, &path);
                            shell.persist_cookies();
                            shell.status = format!("Cookie {name} dihapus");
                            cx.notify();
                        })),
                ),
        );
    }
    column
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(theme.spacing.sm))
                .px(px(theme.spacing.lg))
                .pt(px(theme.spacing.md))
                .child(text_field(
                    shell,
                    entity,
                    "cookie-name",
                    shell.cookie_name.clone(),
                    FocusField::CookieName,
                    "nama cookie",
                    true,
                ))
                .child(text_field(
                    shell,
                    entity,
                    "cookie-value",
                    shell.cookie_value.clone(),
                    FocusField::CookieValue,
                    "nilai cookie",
                    true,
                ))
                .child(text_field(
                    shell,
                    entity,
                    "cookie-domain",
                    shell.cookie_domain.clone(),
                    FocusField::CookieDomain,
                    "domain, mis. api.contoh.com",
                    true,
                ))
                .child(
                    div().flex().flex_row().child(
                        Button::new("cookie-add", "+ Tambah cookie")
                            .variant(ButtonVariant::Secondary)
                            .on_click(click(entity, |shell, cx| {
                                shell.upsert_cookie(cx);
                            })),
                    ),
                ),
        )
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn runner_panel(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(theme.spacing.md))
        .px(px(theme.spacing.lg))
        .pb(px(theme.spacing.xl))
        .child(
            div()
                .text_size(px(theme.type_scale.small))
                .text_color(theme.colors.text_muted)
                .child("Jalankan satu koleksi berurutan (script + tests ikut)."),
        );
    if shell.store.collections.collections().is_empty() {
        return column
            .child(EmptyState::message(
                "runner-empty",
                "Belum ada koleksi",
                "Buat atau import koleksi dulu untuk menjalankan runner.",
            ))
            .into_any_element();
    }
    let mut chips = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(theme.spacing.sm));
    for collection in shell.store.collections.collections() {
        let name = collection.name.clone();
        let selected = shell
            .runner_collection
            .as_deref()
            .or(shell.selected_collection.as_deref())
            == Some(name.as_str());
        chips = chips.child(
            Chip::new(format!("runner-col-{name}"), name.clone())
                .selected(selected)
                .on_click(click(entity, move |shell, cx| {
                    shell.runner_collection = Some(name.clone());
                    shell.selected_collection = Some(name.clone());
                    cx.notify();
                })),
        );
    }
    column = column
        .child(chips)
        .child(text_field(
            shell,
            entity,
            "runner-folder",
            shell.runner_folder.clone(),
            FocusField::RunnerFolder,
            "folder (kosong = semua)",
            false,
        ))
        .child(text_field(
            shell,
            entity,
            "runner-tags",
            shell.runner_tags.clone(),
            FocusField::RunnerTags,
            "tag include, pisah koma",
            false,
        ))
        .child(text_field(
            shell,
            entity,
            "runner-delay",
            shell.runner_delay.clone(),
            FocusField::RunnerDelay,
            "jeda antar request (ms)",
            true,
        ))
        .child(text_field(
            shell,
            entity,
            "runner-data",
            shell.runner_data.clone(),
            FocusField::RunnerData,
            "data file CSV/JSON (opsional)",
            true,
        ))
        .child(
            Switch::new("runner-bail")
                .label("Berhenti saat gagal (bail)")
                .checked(shell.runner_bail)
                .on_click(click(entity, |shell, cx| {
                    shell.runner_bail = !shell.runner_bail;
                    cx.notify();
                })),
        )
        .child(
            Switch::new("runner-tests-only")
                .label("Hanya yang punya tests")
                .checked(shell.runner_tests_only)
                .on_click(click(entity, |shell, cx| {
                    shell.runner_tests_only = !shell.runner_tests_only;
                    cx.notify();
                })),
        )
        .child({
            let stopping = shell
                .runner_cancel
                .as_ref()
                .is_some_and(domain::CancellationToken::is_cancelled);
            let mut row = div().flex().flex_row().gap(px(theme.spacing.sm)).child(
                Button::new(
                    "runner-run",
                    if shell.runner_running {
                        "Menjalankan…"
                    } else {
                        "▶ Jalankan koleksi"
                    },
                )
                .variant(ButtonVariant::Primary)
                .loading(shell.runner_running)
                .disabled(shell.runner_running)
                .on_click(click(entity, |shell, cx| {
                    shell.run_collection(cx);
                })),
            );
            if shell.runner_running {
                row = row.child(
                    Button::new(
                        "runner-stop",
                        if stopping {
                            "Menghentikan…"
                        } else {
                            "■ Hentikan"
                        },
                    )
                    .variant(ButtonVariant::Danger)
                    .disabled(stopping)
                    .tooltip(
                        "Hentikan runner: request berjalan diselesaikan, \
                         sisanya dibatalkan, hasil parsial tetap tampil",
                    )
                    .on_click(click(entity, |shell, cx| {
                        shell.stop_collection_run(cx);
                    })),
                );
            }
            row
        });
    if !shell.runner_results.is_empty() {
        let mut results = div()
            .flex()
            .flex_col()
            .gap(px(theme.spacing.xs))
            .pt(px(theme.spacing.md));
        for line in &shell.runner_results {
            results = results.child(
                div()
                    .font_family(theme.mono_font.clone())
                    .text_size(px(theme.type_scale.small))
                    .text_color(theme.colors.text_secondary)
                    .child(line.clone()),
            );
        }
        column = column.child(results);
    }
    column.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::search_placeholder;

    #[test]
    fn placeholder_pencarian_menyesuaikan_lebar_sidebar() {
        assert_eq!(
            search_placeholder(480.0),
            "Cari koleksi, folder, request…  Ctrl+F"
        );
        assert_eq!(
            search_placeholder(340.0),
            "Cari koleksi, folder, request…  Ctrl+F"
        );
        // Lebar screenshot 11 (~245px): tanpa petunjuk Ctrl+F yang
        // sebelumnya terpotong menjadi "… Ctrl".
        assert_eq!(search_placeholder(245.0), "Cari koleksi…");
        assert_eq!(search_placeholder(200.0), "Cari koleksi…");
        assert_eq!(search_placeholder(300.0), "Cari koleksi, folder, request…");
    }
}
