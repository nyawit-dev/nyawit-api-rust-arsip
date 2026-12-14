//! Modul: `keyboard` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EditorView {
    pub(crate) fn active_text_mut(&mut self) -> &mut String {
        match self.active {
            Field::Url => &mut self.url,
            Field::Params => &mut self.params_text,
            Field::Headers => &mut self.headers_text,
            Field::Auth => &mut self.auth_text,
            Field::Body => &mut self.body_text,
            Field::PreScript => &mut self.pre_script_text,
            Field::PostScript => &mut self.post_script_text,
            Field::TestsScript => &mut self.tests_script_text,
            Field::Assertions => &mut self.assertions_text,
            Field::GraphQlSearch => &mut self.gql_search,
            Field::Docs => &mut self.docs_text,
            Field::Tags => &mut self.tags_text,
            Field::SettingsText => &mut self.settings_text,
            Field::RowEdit => &mut self.row_edit_text,
            Field::RawContentType => &mut self.raw_content_type,
        }
    }
    #[allow(clippy::too_many_lines)] // peta tombol editor lengkap
    pub(crate) fn on_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        // Clipboard + seleksi semua ditangani editor; chord lain
        // (Ctrl+S/T/W/K...) milik shell agar tidak dobel.
        if modifiers.control || modifiers.platform {
            match key {
                "a" => {
                    let text = self.active_text_mut().clone();
                    self.cursor.select_all(&text);
                    cx.notify();
                }
                "c" => {
                    let text = self.active_text_mut().clone();
                    let copied = self
                        .cursor
                        .selected_text(&text)
                        .map_or_else(|| text.clone(), str::to_string);
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied));
                }
                "x" => {
                    let mut text = self.active_text_mut().clone();
                    if let Some(cut) = self.cursor.cut(&mut text) {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(cut));
                        *self.active_text_mut() = text;
                        self.dirty = true;
                        cx.emit(EditorEvent::Changed);
                    }
                    cx.notify();
                }
                "v" => {
                    if let Some(pasted) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        let mut text = self.active_text_mut().clone();
                        self.cursor.insert(&mut text, &pasted);
                        *self.active_text_mut() = text;
                        self.dirty = true;
                        cx.emit(EditorEvent::Changed);
                    }
                    cx.notify();
                }
                _ => {}
            }
            return;
        }
        if modifiers.alt {
            return;
        }
        let shift = modifiers.shift;
        match key {
            "backspace" => {
                let mut text = self.active_text_mut().clone();
                self.cursor.backspace(&mut text);
                *self.active_text_mut() = text;
                self.dirty = true;
            }
            "delete" => {
                let mut text = self.active_text_mut().clone();
                self.cursor.delete(&mut text);
                *self.active_text_mut() = text;
                self.dirty = true;
            }
            "left" => {
                let text = self.active_text_mut().clone();
                self.cursor.move_left(&text, shift);
            }
            "right" => {
                let text = self.active_text_mut().clone();
                self.cursor.move_right(&text, shift);
            }
            "up" => {
                let text = self.active_text_mut().clone();
                if !self.cursor.move_line(&text, false, shift) {
                    self.cursor.move_home(&text, shift);
                }
            }
            "down" => {
                let text = self.active_text_mut().clone();
                if !self.cursor.move_line(&text, true, shift) {
                    self.cursor.move_end(&text, shift);
                }
            }
            "home" => {
                let text = self.active_text_mut().clone();
                self.cursor.move_home(&text, shift);
            }
            "end" => {
                let text = self.active_text_mut().clone();
                self.cursor.move_end(&text, shift);
            }
            "enter" => {
                if self.active == Field::Url {
                    cx.emit(EditorEvent::Send(Box::new(self.build_request())));
                } else {
                    let mut text = self.active_text_mut().clone();
                    self.cursor.insert(&mut text, "\n");
                    *self.active_text_mut() = text;
                    self.dirty = true;
                }
            }
            "tab" => {
                // Urutan Tab lengkap semua field; Shift+Tab mundur.
                let order = [
                    Field::Url,
                    Field::Params,
                    Field::Headers,
                    Field::Auth,
                    Field::Body,
                    Field::RawContentType,
                    Field::PreScript,
                    Field::PostScript,
                    Field::TestsScript,
                    Field::Assertions,
                    Field::GraphQlSearch,
                    Field::Docs,
                    Field::Tags,
                    Field::SettingsText,
                ];
                let index = order
                    .iter()
                    .position(|field| *field == self.active)
                    .unwrap_or(0);
                let next = if shift {
                    (index + order.len() - 1) % order.len()
                } else {
                    (index + 1) % order.len()
                };
                self.active = order[next];
                self.tab = match self.active {
                    Field::Params | Field::Url | Field::RowEdit => RequestTab::Params,
                    Field::Headers => RequestTab::Headers,
                    Field::Auth => RequestTab::Auth,
                    Field::Body | Field::RawContentType => RequestTab::Body,
                    Field::PreScript | Field::PostScript => RequestTab::Script,
                    Field::TestsScript => RequestTab::Tests,
                    Field::Assertions => RequestTab::Assertions,
                    Field::GraphQlSearch => RequestTab::GraphQl,
                    Field::Docs => RequestTab::Docs,
                    Field::Tags | Field::SettingsText => RequestTab::Settings,
                };
                let text = self.active_text_mut().clone();
                self.cursor = TextCursor::at_end(&text);
            }
            "escape" => {
                self.open_menu = None;
                self.cursor.anchor = None;
            }
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    let mut current = self.active_text_mut().clone();
                    self.cursor.insert(&mut current, text);
                    *self.active_text_mut() = current;
                    self.dirty = true;
                }
            }
        }
        cx.emit(EditorEvent::Changed);
        cx.notify();
    }
}
