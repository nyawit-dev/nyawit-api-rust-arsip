//! Modul: `actions_render` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl CollectionsView {
    pub(crate) fn small_button(
        &self,
        id: String,
        icon_kind: Icon,
        label: impl Into<SharedString>,
    ) -> gpui::Stateful<gpui::Div> {
        let label: SharedString = label.into();
        if label.as_ref() == "Hapus" {
            components::menu_item_danger(&self.theme, id, Some(icon_kind), label)
        } else {
            components::menu_item(&self.theme, id, Some(icon_kind), label, false)
        }
    }
    /// Menu aksi node (tombol …/klik kanan pada barisnya):
    /// panel overlay, bukan deretan tombol di bawah pohon.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_actions(&self, cx: &mut Context<Self>, selected: Node) -> gpui::Div {
        let theme = self.theme;
        let mut row = components::menu_panel(&theme);
        match selected {
            Node::Collection(index) => {
                row = row
                    .child(
                        self.small_button(
                            format!("act-folder-{index}"),
                            Icon::Folder,
                            "Folder baru",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    if let Ok(path) = collection.create_folder(None, "Folder baru")
                                    {
                                        this.selected = Some(Node::Folder(index, path));
                                    }
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(format!("act-req-{index}"), Icon::Plus, "Request baru")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(collection) = this.collections.get_mut(index) {
                                        let request =
                                            collection.create_request(None, "Request baru");
                                        this.selected = Some(Node::Request(index, request));
                                        this.emit_changed(index, None, cx);
                                    }
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        self.small_button(
                            format!("act-settings-{index}"),
                            Icon::Settings,
                            "Pengaturan",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.open_settings(index, None, cx);
                                window.focus(&this.focus, cx);
                            }),
                        ),
                    )
                    .child(
                        self.small_button(format!("act-export-{index}"), Icon::Export, "Ekspor")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(collection) = this.collections.get(index) {
                                        cx.emit(CollectionsEvent::ExportCollection(
                                            collection.name.clone(),
                                        ));
                                    }
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        self.small_button(format!("act-clone-{index}"), Icon::Copy, "Duplikat")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Ok(name) =
                                        tree::clone_collection(&mut this.collections, index)
                                    {
                                        let cloned = this.collections.len() - 1;
                                        this.status = format!("collection {name} dibuat");
                                        this.emit_changed(cloned, None, cx);
                                    }
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        self.small_button(format!("act-rename-{index}"), Icon::Edit, "Ubah nama")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| this.start_rename(window, cx)),
                            ),
                    )
                    .child(
                        self.small_button(format!("act-delete-{index}"), Icon::Trash, "Hapus")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Ok(deleted) =
                                        tree::delete_collection(&mut this.collections, index)
                                    {
                                        this.selected = None;
                                        this.status =
                                            format!("collection {} dihapus", deleted.name);
                                        cx.emit(CollectionsEvent::DeletedCollection(deleted.name));
                                    }
                                    cx.notify();
                                }),
                            ),
                    );
                if self.clipboard.is_some() {
                    row = row.child(
                        self.small_button(format!("act-paste-{index}"), Icon::Copy, "Tempel")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let (Some(clipboard), Some(collection)) =
                                        (this.clipboard.clone(), this.collections.get_mut(index))
                                    {
                                        let _ = collection.paste(&clipboard, None);
                                        this.emit_changed(index, None, cx);
                                    }
                                    cx.notify();
                                }),
                            ),
                    );
                }
            }
            Node::Folder(index, path) => {
                let path_add = path.clone();
                let path_req = path.clone();
                let path_settings = path.clone();
                let path_clone = path.clone();
                let path_copy = path.clone();
                let path_delete = path.clone();
                let path_up = path.clone();
                let path_down = path.clone();
                let path_paste = path.clone();
                row = row
                    .child(
                        self.small_button(
                            format!("act-sub-{index}-{path}"),
                            Icon::Folder,
                            "Subfolder baru",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    if let Ok(created) =
                                        collection.create_folder(Some(&path_add), "Folder baru")
                                    {
                                        this.expanded.insert(format!("{index}:{path_add}"));
                                        this.selected = Some(Node::Folder(index, created));
                                    }
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-freq-{index}-{path}"),
                            Icon::Plus,
                            "Request baru",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    let request =
                                        collection.create_request(Some(&path_req), "Request baru");
                                    this.expanded.insert(format!("{index}:{path_req}"));
                                    this.selected = Some(Node::Request(index, request));
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-fsettings-{index}-{path}"),
                            Icon::Settings,
                            "Pengaturan",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.open_settings(index, Some(&path_settings), cx);
                                window.focus(&this.focus, cx);
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-fclone-{index}-{path}"),
                            Icon::Copy,
                            "Duplikat",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    let _ = collection.clone_folder(&path_clone);
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(format!("act-fcopy-{index}-{path}"), Icon::Copy, "Salin")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(collection) = this.collections.get(index) {
                                        this.clipboard = collection.copy_folder(&path_copy).ok();
                                        this.status = "folder disalin".to_string();
                                    }
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        self.small_button(
                            format!("act-fup-{index}-{path}"),
                            Icon::ChevronUp,
                            "Naik",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    collection.move_folder(&path_up, -1);
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-fdown-{index}-{path}"),
                            Icon::ChevronDown,
                            "Turun",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    collection.move_folder(&path_down, 1);
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-frename-{index}-{path}"),
                            Icon::Edit,
                            "Ubah nama",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| this.start_rename(window, cx)),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-fdelete-{index}-{path}"),
                            Icon::Trash,
                            "Hapus",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    let (folders, moved) = collection.delete_folder(&path_delete);
                                    this.status = format!(
                                        "{folders} folder dihapus, {moved} request pindah ke induk"
                                    );
                                    this.selected = Some(Node::Collection(index));
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    );
                if self.clipboard.is_some() {
                    row = row.child(
                        self.small_button(
                            format!("act-fpaste-{index}-{path}"),
                            Icon::Copy,
                            "Tempel",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let (Some(clipboard), Some(collection)) =
                                    (this.clipboard.clone(), this.collections.get_mut(index))
                                {
                                    let _ = collection.paste(&clipboard, Some(&path_paste));
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    );
                }
            }
            Node::Request(index, request) => {
                row = row
                    .child(
                        self.small_button(
                            format!("act-rclone-{index}-{request}"),
                            Icon::Copy,
                            "Duplikat",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    let _ = collection.clone_request(request);
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-rcopy-{index}-{request}"),
                            Icon::Copy,
                            "Salin",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get(index) {
                                    this.clipboard = collection.copy_request(request).ok();
                                    this.status = "request disalin".to_string();
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-rup-{index}-{request}"),
                            Icon::ChevronUp,
                            "Naik",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    collection.move_request(request, -1);
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-rdown-{index}-{request}"),
                            Icon::ChevronDown,
                            "Turun",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    collection.move_request(request, 1);
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-rrename-{index}-{request}"),
                            Icon::Edit,
                            "Ubah nama",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| this.start_rename(window, cx)),
                        ),
                    )
                    .child(
                        self.small_button(
                            format!("act-rdelete-{index}-{request}"),
                            Icon::Trash,
                            "Hapus",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(collection) = this.collections.get_mut(index) {
                                    let _ = collection.delete_request(request);
                                    this.selected = Some(Node::Collection(index));
                                    this.emit_changed(index, None, cx);
                                }
                                cx.notify();
                            }),
                        ),
                    );
                // Menu pindah folder: chip akar + semua folder.
                if let Some(collection) = self.collections.get(index) {
                    let mut move_row = div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .w_full()
                        .min_w_0()
                        .px_2()
                        .py_1()
                        .child(
                            div()
                                .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                                .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                                .text_color(theme.text_muted)
                                .child("Pindah ke:"),
                        );
                    let mut targets: Vec<Option<String>> = vec![None];
                    targets.extend(collection.folder_paths_sorted().into_iter().map(Some));
                    for (target_index, target) in targets.into_iter().enumerate() {
                        let label = target.clone().unwrap_or_else(|| "(akar)".to_string());
                        move_row = move_row.child(
                            components::filter_chip(
                                &theme,
                                format!("move-{index}-{request}-{target_index}"),
                                label,
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if let Some(collection) = this.collections.get_mut(index) {
                                        let _ = collection
                                            .move_request_to_folder(request, target.as_deref());
                                        this.selected = Some(Node::Collection(index));
                                        this.emit_changed(index, None, cx);
                                    }
                                    cx.notify();
                                },
                            )),
                        );
                    }
                    row = row.child(move_row);
                }
            }
        }
        row.on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.menu_for = None;
                cx.notify();
            }),
        )
    }

    /// Tombol … pada baris pohon: tampil saat hover baris,
    /// terpilih, atau menu terbuka; klik membuka menu aksi
    /// node ini, klik lagi menutup.
    pub(crate) fn row_menu_button(
        &self,
        cx: &mut Context<Self>,
        node: Node,
        group: &str,
        visible: bool,
    ) -> gpui::Stateful<gpui::Div> {
        let group = group.to_string();
        let node_id = match &node {
            Node::Collection(index) => format!("menu-collection-{index}"),
            Node::Folder(index, path) => format!("menu-folder-{index}-{path}"),
            Node::Request(index, request) => format!("menu-request-{index}-{request}"),
        };
        components::icon_button_tooltip(&self.theme, node_id, Icon::More, "Aksi")
            .opacity(if visible { 1. } else { 0. })
            .group_hover(group, |style| style.opacity(1.))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.menu_for.as_ref() == Some(&node) {
                    this.menu_for = None;
                } else {
                    this.selected = Some(node.clone());
                    this.menu_for = Some(node.clone());
                }
                cx.notify();
            }))
    }

    /// Overlay menu aksi bila terbuka untuk node ini; dipasang
    /// sebagai anak pembungkus relatif baris pohon.
    pub(crate) fn row_menu_overlay(
        &self,
        cx: &mut Context<Self>,
        node: &Node,
    ) -> Option<gpui::Deferred> {
        if self.menu_for.as_ref() != Some(node) {
            return None;
        }
        Some(components::overlay_in_place(
            Anchor::TopLeft,
            point(px(0.), px(30.)),
            self.render_actions(cx, node.clone()),
        ))
    }

    /// Editor ubah nama inline pada baris node terpilih
    /// (Enter simpan, Esc batal) + pesan galat bila gagal.
    pub(crate) fn render_rename_row(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let shown = self.display_value(ActiveField::Rename, &self.rename_text);
        let mut column = div().flex().flex_col().gap_1().flex_1().min_w_0().child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(components::outlined_text_field(&theme, "rename-field", &{
                            let mut spec = TextField::new("Nama baru", &shown, true);
                            spec.leading = Some(Icon::Edit);
                            spec.compact = true;
                            spec
                        })),
                )
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "rename-save",
                        Icon::Check,
                        "Simpan nama (Enter)",
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.apply_rename(cx))),
                )
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        "rename-cancel",
                        Icon::Close,
                        "Batal (Esc)",
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.renaming = false;
                        this.active = ActiveField::None;
                        cx.notify();
                    })),
                ),
        );
        if !self.status.is_empty() {
            column = column.child(
                div()
                    .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                    .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                    .text_color(theme.error)
                    .child(SharedString::from(self.status.clone())),
            );
        }
        column
    }
}
