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
        components::button(&self.theme, id, ButtonVariant::Text, Some(icon_kind), label)
    }
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_actions(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let theme = self.theme;
        let selected = self.selected.clone()?;
        let mut row = div().flex().flex_wrap().gap_1().w_full().min_w_0();
        match selected {
            Node::Collection(index) => {
                row = row
                    .child(
                        self.small_button(format!("act-folder-{index}"), Icon::Folder, "+Folder")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(collection) = this.collections.get_mut(index) {
                                        if let Ok(path) =
                                            collection.create_folder(None, "Folder baru")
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
                        self.small_button(format!("act-req-{index}"), Icon::Plus, "+Request")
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
                            "Settings",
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
                        self.small_button(format!("act-export-{index}"), Icon::Export, "Export")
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
                        self.small_button(format!("act-clone-{index}"), Icon::Copy, "Clone")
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
                        self.small_button(format!("act-rename-{index}"), Icon::Edit, "Rename")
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
                        self.small_button(format!("act-paste-{index}"), Icon::Copy, "Paste")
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
                            "+Subfolder",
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
                            "+Request",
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
                            "Settings",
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
                            "Clone",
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
                        self.small_button(format!("act-fcopy-{index}-{path}"), Icon::Copy, "Copy")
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
                            Icon::ChevronDown,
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
                            "Rename",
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
                            "Paste",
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
                            "Clone",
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
                            "Copy",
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
                            Icon::ChevronDown,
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
                            "Rename",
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
                    let mut move_row = div().flex().flex_wrap().gap_1().w_full().min_w_0().child(
                        div()
                            .text_sm()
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
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(collection) = this.collections.get_mut(index) {
                                        let _ = collection
                                            .move_request_to_folder(request, target.as_deref());
                                        this.selected = Some(Node::Collection(index));
                                        this.emit_changed(index, None, cx);
                                    }
                                    cx.notify();
                                }),
                            ),
                        );
                    }
                    row = row.child(move_row);
                }
            }
        }
        Some(row)
    }
}
