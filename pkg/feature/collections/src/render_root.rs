//! Modul: `render_root` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EventEmitter<CollectionsEvent> for CollectionsView {}

impl Render for CollectionsView {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let shown_search = self.display_value(ActiveField::Search, &self.search);
        let mut sidebar = div()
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
                    .child(ui::section_title(&theme, "Koleksi"))
                    .child(
                        components::button(
                            &theme,
                            "collection-new",
                            ButtonVariant::Tonal,
                            Some(Icon::Plus),
                            "Baru",
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let name =
                                tree::create_collection(&mut this.collections, "Collection baru");
                            let index = this.collections.len() - 1;
                            this.expanded.insert(format!("{index}:"));
                            this.selected = Some(Node::Collection(index));
                            this.status = format!("collection {name} dibuat");
                            this.emit_changed(index, None, cx);
                            cx.notify();
                        })),
                    ),
            )
            .child(
                components::outlined_text_field(&theme, "sidebar-search", &{
                    let mut spec = TextField::new(
                        "Cari request/tag/folder",
                        &shown_search,
                        self.active == ActiveField::Search,
                    );
                    spec.leading = Some(Icon::Search);
                    spec.compact = true;
                    spec
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.active = ActiveField::Search;
                        this.cursor = TextCursor::at_end(&this.search);
                        window.focus(&this.focus, cx);
                        cx.notify();
                    }),
                ),
            );
        // Filter tag: chip semua tag unik.
        let mut all_tags: Vec<String> = Vec::new();
        for collection in &self.collections {
            for tag in collection.all_tags() {
                if !all_tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                    all_tags.push(tag);
                }
            }
        }
        if !all_tags.is_empty() {
            let mut tag_row = div().flex().flex_wrap().gap_1().child(
                components::filter_chip(&theme, "tag-all", "Semua tag", self.tag_filter.is_none())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tag_filter = None;
                        cx.notify();
                    })),
            );
            let tag_cap = if self.tags_expanded {
                all_tags.len()
            } else {
                all_tags.len().min(8)
            };
            for (tag_index, tag) in all_tags.iter().take(tag_cap).enumerate() {
                let selected = self
                    .tag_filter
                    .as_deref()
                    .is_some_and(|filter| filter.eq_ignore_ascii_case(tag));
                let tag_value = tag.clone();
                tag_row = tag_row.child(
                    components::filter_chip(
                        &theme,
                        format!("tag-{tag_index}"),
                        format!("#{tag}"),
                        selected,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tag_filter = Some(tag_value.clone());
                        cx.notify();
                    })),
                );
            }
            if all_tags.len() > 8 {
                let hidden = all_tags.len() - 8;
                tag_row = tag_row.child(
                    components::filter_chip(
                        &theme,
                        "tag-more",
                        if self.tags_expanded {
                            "Tampilkan lebih sedikit".to_string()
                        } else {
                            format!("+{hidden} tag lain")
                        },
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tags_expanded = !this.tags_expanded;
                        cx.notify();
                    })),
                );
            }
            sidebar = sidebar.child(tag_row);
        }
        if self.collections.is_empty() {
            sidebar = sidebar.child(components::empty_state_compact(
                &theme,
                Icon::Folder,
                "Belum ada collection",
                "Buat collection baru atau import dari Postman/Bruno/OpenAPI.",
            ));
        }
        let filtering = self.filtering();
        if filtering
            && !self.collections.is_empty()
            && self.collections.iter().all(|collection| {
                !collection.requests.iter().any(|request| {
                    request_matches(request, &self.search, self.tag_filter.as_deref())
                })
            })
        {
            sidebar = sidebar
                .child(components::empty_state_compact(
                    &theme,
                    Icon::Search,
                    "Tidak ada hasil",
                    "Tidak ada request yang cocok dengan pencarian/filter tag ini.",
                ))
                .child(
                    components::button_sized(
                        &theme,
                        "search-clear",
                        ButtonVariant::Text,
                        Some(Icon::Close),
                        "Bersihkan pencarian dan filter",
                        ::ui::ControlSize::Sm,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.search.clear();
                        this.tag_filter = None;
                        if this.active == ActiveField::Search {
                            this.cursor = TextCursor::default();
                        }
                        cx.notify();
                    })),
                );
        }
        for index in 0..self.collections.len() {
            let collection = &self.collections[index];
            let key = format!("{index}:");
            if filtering
                && !collection.requests.iter().any(|request| {
                    request_matches(request, &self.search, self.tag_filter.as_deref())
                })
            {
                continue;
            }
            let expanded = filtering || self.expanded.contains(&key);
            let node = Node::Collection(index);
            let selected = self.selected == Some(node.clone());
            let group = format!("row-collection-{index}");
            let mut collection_row = div()
                .relative()
                .group(group.clone())
                .flex()
                .gap_1()
                .items_center()
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        format!("toggle-collection-{index}"),
                        if expanded {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronRight
                        },
                        "Buka/tutup",
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let key = format!("{index}:");
                        if !this.expanded.remove(&key) {
                            this.expanded.insert(key);
                        }
                        cx.notify();
                    })),
                );
            if self.renaming && selected {
                collection_row = collection_row.child(self.render_rename_row(cx));
            } else {
                let context_node = node.clone();
                collection_row = collection_row.child(
                    div().flex_1().min_w_0().child(
                        ui::tree_item(
                            &theme,
                            format!("collection-{index}"),
                            None,
                            collection.name.clone(),
                            None,
                            Some(collection.requests.len()),
                            selected,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.selected = Some(Node::Collection(index));
                                this.menu_for = None;
                                cx.notify();
                            }),
                        )
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, _, _, cx| {
                                this.selected = Some(context_node.clone());
                                this.menu_for = Some(context_node.clone());
                                cx.notify();
                            }),
                        ),
                    ),
                );
            }
            sidebar = sidebar.child(
                collection_row
                    .child(self.row_menu_button(
                        cx,
                        node.clone(),
                        &group,
                        selected || self.menu_for.as_ref() == Some(&node),
                    ))
                    .children(self.row_menu_overlay(cx, &node)),
            );
            if expanded {
                if filtering {
                    let matches: Vec<usize> = collection
                        .requests
                        .iter()
                        .enumerate()
                        .filter(|(_, request)| {
                            request_matches(request, &self.search, self.tag_filter.as_deref())
                        })
                        .map(|(request_index, _)| request_index)
                        .collect();
                    for request_index in matches {
                        sidebar =
                            sidebar.child(self.render_request_row(cx, index, request_index, 1));
                    }
                } else {
                    sidebar = sidebar.child(self.render_folder(cx, index, None, 1));
                    let roots: Vec<usize> = collection
                        .requests_in(None)
                        .iter()
                        .map(|(request_index, _)| *request_index)
                        .collect();
                    for request_index in roots {
                        sidebar =
                            sidebar.child(self.render_request_row(cx, index, request_index, 1));
                    }
                }
            }
        }
        if let Some(settings) = self.render_settings(cx) {
            sidebar = sidebar.child(settings);
        }
        // Import terlipat: satu tombol ringkas; field path +
        // aksi hanya tampil saat dibuka (Ctrl+O membuka juga).
        sidebar = sidebar.child(
            components::button(
                &theme,
                "import-toggle",
                ButtonVariant::Text,
                Some(Icon::Import),
                if self.import_open {
                    "Impor collection \u{25b2}"
                } else {
                    "Impor collection \u{25bc}"
                },
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.import_open = !this.import_open;
                if this.import_open {
                    this.active = ActiveField::Import;
                    this.cursor = TextCursor::at_end(&this.import_path);
                    window.focus(&this.focus, cx);
                }
                cx.notify();
            })),
        );
        if self.import_open {
            let shown_import = self.display_value(ActiveField::Import, &self.import_path);
            sidebar = sidebar
                .child(
                    components::outlined_text_field(&theme, "import-path", &{
                        let mut spec = TextField::new(
                            "Path Bruno/Postman/OpenAPI/YAML, Enter",
                            &shown_import,
                            self.active == ActiveField::Import,
                        );
                        spec.leading = Some(Icon::Import);
                        spec.compact = true;
                        spec
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.active = ActiveField::Import;
                            this.cursor = TextCursor::at_end(&this.import_path);
                            window.focus(&this.focus, cx);
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            components::button(
                                &theme,
                                "import-pick-file",
                                ButtonVariant::Outlined,
                                Some(Icon::FolderOpen),
                                "Pilih file",
                            )
                            .px_3()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|_, _, _, cx| {
                                    cx.emit(CollectionsEvent::PickImportFile);
                                }),
                            ),
                        )
                        .child(
                            components::button(
                                &theme,
                                "import-pick-folder",
                                ButtonVariant::Outlined,
                                Some(Icon::Folder),
                                "Pilih folder",
                            )
                            .px_3()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|_, _, _, cx| {
                                    cx.emit(CollectionsEvent::PickImportFolder);
                                }),
                            ),
                        )
                        .child(
                            components::button(
                                &theme,
                                "import-button",
                                ButtonVariant::Tonal,
                                Some(Icon::Import),
                                "Impor",
                            )
                            .px_3()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| {
                                    if this.import_path.trim().is_empty() {
                                        this.active = ActiveField::Import;
                                        window.focus(&this.focus, cx);
                                    } else {
                                        cx.emit(CollectionsEvent::ImportCollection(
                                            this.import_path.trim().to_string(),
                                        ));
                                    }
                                    cx.notify();
                                }),
                            ),
                        ),
                );
        }
        // Drawer yang scroll; tidak ada scroll bersarang ber-cap.
        sidebar.w_full().min_w_0()
    }
}
