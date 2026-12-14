//! Modul: `tree_render` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl CollectionsView {
    pub(crate) fn render_request_row(
        &self,
        cx: &mut Context<Self>,
        index: usize,
        request_index: usize,
        depth: usize,
    ) -> gpui::Div {
        let theme = self.theme;
        let Some(request) = self
            .collections
            .get(index)
            .and_then(|c| c.requests.get(request_index))
        else {
            return div();
        };
        let node = Node::Request(index, request_index);
        let selected = self.selected == Some(node.clone());
        let suffix = if request.tags.is_empty() {
            None
        } else {
            Some(
                request
                    .tags
                    .iter()
                    .map(|tag| format!("#{tag}"))
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        };
        let group = format!("row-request-{index}-{request_index}");
        let mut row = div()
            .relative()
            .group(group.clone())
            .w_full()
            .min_w_0()
            .pl(px(16.0
                * f32::from(
                    u16::try_from(depth.min(6)).unwrap_or(u16::MAX),
                )))
            .flex()
            .items_center()
            .gap_1();
        if self.renaming && selected {
            row = row.child(self.render_rename_row(cx));
        } else {
            let select_node = node.clone();
            let context_node = node.clone();
            row = row.child(
                div().flex_1().min_w_0().child(
                    ui::tree_item(
                        &theme,
                        format!("request-{index}-{request_index}"),
                        Some(&request.method.to_string()),
                        request.name.clone(),
                        suffix,
                        None,
                        selected,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.selected = Some(select_node.clone());
                            this.menu_for = None;
                            if let Some(collection) = this.collections.get(index).cloned() {
                                if let Some(request) =
                                    collection.requests.get(request_index).cloned()
                                {
                                    cx.emit(CollectionsEvent::Selected(
                                        Box::new(request),
                                        Box::new(collection),
                                    ));
                                }
                            }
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
        row.child(self.row_menu_button(
            cx,
            node.clone(),
            &group,
            selected || self.menu_for.as_ref() == Some(&node),
        ))
        .children(self.row_menu_overlay(cx, &node))
    }
    #[allow(clippy::too_many_lines)] // baris folder + rekursi anak
    pub(crate) fn render_folder(
        &self,
        cx: &mut Context<Self>,
        index: usize,
        parent: Option<&str>,
        depth: usize,
    ) -> gpui::Div {
        let theme = self.theme;
        let mut column = div().flex().flex_col().gap_1();
        let Some(collection) = self.collections.get(index) else {
            return column;
        };
        let folders: Vec<String> = collection
            .child_folders(parent)
            .iter()
            .map(|folder| folder.name.clone())
            .collect();
        for path in folders {
            let key = format!("{index}:{path}");
            let expanded = self.expanded.contains(&key);
            let node = Node::Folder(index, path.clone());
            let selected = self.selected == Some(node.clone());
            let count = collection
                .requests
                .iter()
                .filter(|request| {
                    request.folder.as_deref().is_some_and(|folder| {
                        folder == path
                            || folder
                                .strip_prefix(&path)
                                .is_some_and(|rest| rest.starts_with('/'))
                    })
                })
                .count();
            let toggle_path = path.clone();
            let select_path = path.clone();
            let context_node = node.clone();
            let group = format!("row-folder-{index}-{path}");
            let mut row = div()
                .relative()
                .group(group.clone())
                .w_full()
                .min_w_0()
                .pl(px(16.0
                    * f32::from(
                        u16::try_from(depth.min(6)).unwrap_or(u16::MAX),
                    )))
                .flex()
                .gap_1()
                .items_center()
                .child(
                    components::icon_button_tooltip(
                        &theme,
                        format!("toggle-{index}-{path}"),
                        if expanded {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronRight
                        },
                        "Buka/tutup",
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let key = format!("{index}:{toggle_path}");
                        if !this.expanded.remove(&key) {
                            this.expanded.insert(key);
                        }
                        cx.notify();
                    })),
                );
            if self.renaming && selected {
                row = row.child(self.render_rename_row(cx));
            } else {
                row = row.child(
                    div().flex_1().min_w_0().child(
                        components::with_tooltip(
                            ui::tree_item(
                                &theme,
                                format!("folder-{index}-{path}"),
                                None,
                                folder_leaf(&path).to_string(),
                                None,
                                Some(count),
                                selected,
                            ),
                            &theme,
                            path.clone(),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.selected = Some(Node::Folder(index, select_path.clone()));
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
            column = column.child(
                row.child(self.row_menu_button(
                    cx,
                    node.clone(),
                    &group,
                    selected || self.menu_for.as_ref() == Some(&node),
                ))
                .children(self.row_menu_overlay(cx, &node)),
            );
            if expanded {
                column = column.child(self.render_folder(cx, index, Some(&path), depth + 1));
                let requests: Vec<usize> = collection
                    .requests_in(Some(&path))
                    .iter()
                    .map(|(request_index, _)| *request_index)
                    .collect();
                for request_index in requests {
                    column =
                        column.child(self.render_request_row(cx, index, request_index, depth + 1));
                }
            }
        }
        column
    }
    pub(crate) fn settings_field(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: ActiveField,
        supporting: &'static str,
    ) -> gpui::Div {
        let theme = self.theme;
        let shown = self.display_value(field, value);
        let mut spec = TextField::new(label, &shown, self.active == field);
        spec.leading = Some(Icon::Settings);
        spec.supporting = Some(supporting);
        spec.multiline = true;
        div().w_full().min_w_0().child(
            components::outlined_text_field(&theme, id, &spec).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.active = field;
                    let text = this
                        .active_text_mut()
                        .as_deref()
                        .map_or_else(String::new, Clone::clone);
                    this.cursor = TextCursor::at_end(&text);
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
        )
    }
}
