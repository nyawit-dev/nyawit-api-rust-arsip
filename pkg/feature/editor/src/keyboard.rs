//! Keyboard editor: urutan Tab antar-field (termasuk field
//! Auth berlabel dan sel grid KV), edit teks lewat
//! `ui::apply_text_key`, Enter/Escape kontekstual.

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EditorView {
    pub(crate) fn active_text_mut(&mut self) -> &mut String {
        match self.active {
            Field::Url => &mut self.url,
            Field::Params => &mut self.params_text,
            Field::Headers => &mut self.headers_text,
            Field::Vars => &mut self.vars_text,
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
            Field::AuthKey(_) => &mut self.auth_edit,
        }
    }

    pub(crate) fn is_multiline(field: Field) -> bool {
        !matches!(
            field,
            Field::Url
                | Field::GraphQlSearch
                | Field::Tags
                | Field::RowEdit
                | Field::RawContentType
                | Field::AuthKey(_)
        )
    }

    /// Tulis buffer field aktif (sel grid KV / field Auth)
    /// balik ke teks barisnya setelah perubahan teks.
    pub(crate) fn sync_active_buffer(&mut self) {
        match self.active {
            Field::RowEdit => self.sync_row_edit(),
            Field::AuthKey(_) => self.sync_auth_buffer(),
            _ => {}
        }
    }

    pub(crate) fn auto_body_kind_if_needed(&mut self) {
        if self.active == Field::Body
            && self.body_kind == BodyKind::None
            && !self.body_text.trim().is_empty()
        {
            let trimmed = self.body_text.trim_start();
            self.body_kind = if trimmed.starts_with('{') || trimmed.starts_with('[') {
                BodyKind::Json
            } else if trimmed.starts_with('<') {
                BodyKind::Xml
            } else {
                BodyKind::Raw
            };
        }
    }

    fn tab_for_field(field: Field) -> RequestTab {
        match field {
            Field::Params | Field::Url | Field::RowEdit => RequestTab::Params,
            Field::Headers => RequestTab::Headers,
            Field::Vars => RequestTab::Vars,
            Field::Auth | Field::AuthKey(_) => RequestTab::Auth,
            Field::Body | Field::RawContentType => RequestTab::Body,
            Field::PreScript | Field::PostScript => RequestTab::Script,
            Field::TestsScript => RequestTab::Tests,
            Field::Assertions => RequestTab::Assertions,
            Field::GraphQlSearch => RequestTab::GraphQl,
            Field::Docs => RequestTab::Docs,
            Field::Tags | Field::SettingsText => RequestTab::Settings,
        }
    }

    /// Urutan Tab hanya field yang benar-benar tampil: field
    /// Auth per kunci jenis aktif, Content-Type hanya mode
    /// Raw/Binary, pencarian GraphQL hanya jenis GraphQL.
    fn tab_order(&self) -> Vec<Field> {
        let mut order = vec![Field::Url, Field::Params, Field::Headers, Field::Vars];
        let keys = auth_keys(self.auth_kind);
        if keys.is_empty() {
            order.push(Field::Auth);
        } else {
            order.extend((0..keys.len()).map(Field::AuthKey));
        }
        order.push(Field::Body);
        if matches!(self.body_kind, BodyKind::Raw | BodyKind::Binary) {
            order.push(Field::RawContentType);
        }
        order.extend([
            Field::PreScript,
            Field::PostScript,
            Field::TestsScript,
            Field::Assertions,
        ]);
        if self.kind == RequestKind::GraphQl {
            order.push(Field::GraphQlSearch);
        }
        order.extend([Field::Docs, Field::Tags, Field::SettingsText]);
        order
    }

    /// Aktifkan field (Tab/Enter): muat buffer Auth bila
    /// perlu, pindah tab, kursor di akhir teks field.
    fn activate_field(&mut self, field: Field) {
        if let Field::AuthKey(index) = field {
            self.load_auth_buffer(index);
        }
        self.active = field;
        self.tab = Self::tab_for_field(field);
        let text = self.field_text(field).to_string();
        self.cursor = TextCursor::at_end(&text);
    }

    fn advance_field(&mut self, forward: bool) {
        let order = self.tab_order();
        let index = order
            .iter()
            .position(|field| *field == self.active)
            .or_else(|| {
                // Field Auth generik saat jenis berfield: anggap
                // posisi field Auth pertama.
                if self.active == Field::Auth {
                    order
                        .iter()
                        .position(|field| matches!(field, Field::AuthKey(_)))
                } else {
                    None
                }
            })
            .unwrap_or(0);
        let next = if forward {
            (index + 1) % order.len()
        } else {
            (index + order.len() - 1) % order.len()
        };
        self.activate_field(order[next]);
    }

    /// Tab di dalam grid KV: kunci -> nilai -> kunci baris
    /// berikutnya (Shift+Tab mundur); di ujung grid selesai.
    fn advance_row_edit(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((kind, index)) = self.row_edit_target else {
            self.advance_field(forward);
            return;
        };
        let rows = self.kv_lines_mut(kind).len();
        let next = match (self.row_edit_cell, forward) {
            (KvCell::Key, true) => Some((index, KvCell::Value)),
            (KvCell::Value, true) if index + 1 < rows => Some((index + 1, KvCell::Key)),
            (KvCell::Value, false) => Some((index, KvCell::Key)),
            (KvCell::Key, false) if index > 0 => Some((index - 1, KvCell::Value)),
            _ => None,
        };
        match next {
            Some((next_index, cell)) => {
                self.activate_kv_cell(kind, next_index, cell, None, window, cx);
            }
            None => self.finish_row_edit(),
        }
    }

    pub(crate) fn on_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if key == "tab" && !modifiers.control && !modifiers.platform && !modifiers.alt {
            if self.active == Field::RowEdit {
                self.advance_row_edit(!modifiers.shift, window, cx);
            } else {
                self.advance_field(!modifiers.shift);
            }
            cx.notify();
            return;
        }

        let multiline = Self::is_multiline(self.active);
        let mut text = self.active_text_mut().clone();
        let mut cursor = self.cursor;
        let outcome = apply_text_key(&mut text, &mut cursor, event, multiline, cx);
        self.cursor = cursor;
        match outcome {
            TextKeyOutcome::Ignored => return,
            TextKeyOutcome::CursorMoved => {}
            TextKeyOutcome::Changed => {
                *self.active_text_mut() = text;
                self.sync_active_buffer();
                self.auto_body_kind_if_needed();
                self.dirty = true;
                cx.emit(EditorEvent::Changed);
            }
            TextKeyOutcome::Submit => match self.active {
                Field::Url => {
                    cx.emit(EditorEvent::Send(Box::new(self.build_request())));
                    return;
                }
                Field::RowEdit => self.finish_row_edit(),
                // Enter di field satu baris lain: lanjut field
                // berikutnya seperti Tab.
                Field::AuthKey(_) | Field::RawContentType | Field::Tags | Field::GraphQlSearch => {
                    self.advance_field(true);
                }
                _ => {}
            },
            TextKeyOutcome::Escape => {
                if self.open_menu.is_some() {
                    self.open_menu = None;
                } else if self.active == Field::RowEdit {
                    self.cancel_row_edit();
                }
            }
        }
        cx.notify();
    }
}
