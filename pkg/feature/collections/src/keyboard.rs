//! Modul: `keyboard` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl CollectionsView {
    pub(crate) fn display_value(&self, field: ActiveField, value: &str) -> String {
        if self.active == field {
            self.cursor.render_marked(value)
        } else {
            value.to_string()
        }
    }

    pub(crate) fn is_multiline_field(field: ActiveField) -> bool {
        !matches!(
            field,
            ActiveField::None | ActiveField::Search | ActiveField::Import | ActiveField::Rename
        )
    }

    pub(crate) fn on_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        // Panah atas/bawah di mode daftar/search: navigasi request.
        if matches!(key, "up" | "down")
            && matches!(self.active, ActiveField::None | ActiveField::Search)
        {
            let nodes: Vec<Node> = self
                .collections
                .iter()
                .enumerate()
                .flat_map(|(index, collection)| {
                    (0..collection.requests.len()).map(move |request| Node::Request(index, request))
                })
                .collect();
            if !nodes.is_empty() {
                let current = self
                    .selected
                    .as_ref()
                    .and_then(|selected| nodes.iter().position(|node| node == selected));
                let next = match (key, current) {
                    ("down", Some(index)) => (index + 1).min(nodes.len() - 1),
                    ("down", None) => 0,
                    (_, Some(index)) => index.saturating_sub(1),
                    (_, None) => nodes.len() - 1,
                };
                self.selected = Some(nodes[next].clone());
            }
            cx.notify();
            return;
        }
        if key == "enter" && self.active == ActiveField::None {
            if let Some(Node::Request(index, request_index)) = self.selected.clone() {
                if let Some(collection) = self.collections.get(index).cloned() {
                    if let Some(request) = collection.requests.get(request_index).cloned() {
                        cx.emit(CollectionsEvent::Selected(
                            Box::new(request),
                            Box::new(collection),
                        ));
                    }
                }
            }
            cx.notify();
            return;
        }
        let multiline = Self::is_multiline_field(self.active);
        let mut cursor = self.cursor;
        let outcome = {
            let Some(target) = self.active_text_mut() else {
                if key == "escape" {
                    self.renaming = false;
                    self.menu_for = None;
                    cx.notify();
                }
                return;
            };
            apply_text_key(target, &mut cursor, event, multiline, cx)
        };
        self.cursor = cursor;
        match outcome {
            TextKeyOutcome::Ignored => return,
            TextKeyOutcome::CursorMoved | TextKeyOutcome::Changed => {}
            TextKeyOutcome::Escape => {
                self.active = ActiveField::None;
                self.renaming = false;
            }
            TextKeyOutcome::Submit => match self.active {
                ActiveField::Import => {
                    if !self.import_path.trim().is_empty() {
                        cx.emit(CollectionsEvent::ImportCollection(
                            self.import_path.trim().to_string(),
                        ));
                    }
                }
                ActiveField::Rename => self.apply_rename(cx),
                ActiveField::Search => {
                    if let Some(Node::Request(index, request_index)) = self.selected.clone() {
                        if let Some(collection) = self.collections.get(index).cloned() {
                            if let Some(request) = collection.requests.get(request_index).cloned() {
                                cx.emit(CollectionsEvent::Selected(
                                    Box::new(request),
                                    Box::new(collection),
                                ));
                            }
                        }
                    }
                }
                _ => {}
            },
        }
        cx.notify();
    }
    pub(crate) fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rename_text = match &self.selected {
            Some(Node::Collection(index)) => self
                .collections
                .get(*index)
                .map_or_default(|c| c.name.clone()),
            Some(Node::Folder(_, path)) => folder_leaf(path).to_string(),
            Some(Node::Request(index, request)) => self
                .collections
                .get(*index)
                .and_then(|c| c.requests.get(*request))
                .map_or_default(|r| r.name.clone()),
            None => String::new(),
        };
        self.renaming = true;
        self.menu_for = None;
        self.status.clear();
        self.active = ActiveField::Rename;
        self.cursor = TextCursor::at_end(&self.rename_text);
        window.focus(&self.focus, cx);
        cx.notify();
    }
    pub(crate) fn apply_rename(&mut self, cx: &mut Context<Self>) {
        let name = self.rename_text.clone();
        let mut failed = false;
        match self.selected.clone() {
            Some(Node::Collection(index)) => {
                let previous = self.collections.get(index).map(|c| c.name.clone());
                match tree::rename_collection(&mut self.collections, index, &name) {
                    Ok(new_name) => {
                        self.status = format!("collection menjadi {new_name}");
                        self.emit_changed(index, previous, cx);
                    }
                    Err(error) => {
                        self.status = error;
                        failed = true;
                    }
                }
            }
            Some(Node::Folder(index, path)) => {
                if let Some(collection) = self.collections.get_mut(index) {
                    match collection.rename_folder(&path, &name) {
                        Ok(new_path) => {
                            self.selected = Some(Node::Folder(index, new_path));
                            self.emit_changed(index, None, cx);
                        }
                        Err(error) => {
                            self.status = error;
                            failed = true;
                        }
                    }
                }
            }
            Some(Node::Request(index, request)) => {
                if let Some(collection) = self.collections.get_mut(index) {
                    match collection.rename_request(request, &name) {
                        Ok(_) => self.emit_changed(index, None, cx),
                        Err(error) => {
                            self.status = error;
                            failed = true;
                        }
                    }
                }
            }
            None => {}
        }
        if !failed {
            self.renaming = false;
            self.active = ActiveField::None;
            self.status.clear();
        }
        cx.notify();
    }
}
