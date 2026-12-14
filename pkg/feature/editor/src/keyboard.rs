//! Modul: `keyboard` (pecahan lib.rs tahap 2, mekanis).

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
        )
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

    pub(crate) fn on_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if key == "tab" && !modifiers.control && !modifiers.platform && !modifiers.alt {
            // Urutan Tab lengkap semua field; Shift+Tab mundur.
            let order = [
                Field::Url,
                Field::Params,
                Field::Headers,
                Field::Vars,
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
            let next = if modifiers.shift {
                (index + order.len() - 1) % order.len()
            } else {
                (index + 1) % order.len()
            };
            self.active = order[next];
            self.tab = match self.active {
                Field::Params | Field::Url | Field::RowEdit => RequestTab::Params,
                Field::Headers => RequestTab::Headers,
                Field::Vars => RequestTab::Vars,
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
                self.auto_body_kind_if_needed();
                self.dirty = true;
                cx.emit(EditorEvent::Changed);
            }
            TextKeyOutcome::Submit => {
                if self.active == Field::Url {
                    cx.emit(EditorEvent::Send(Box::new(self.build_request())));
                    return;
                }
            }
            TextKeyOutcome::Escape => {
                self.open_menu = None;
            }
        }
        cx.notify();
    }
}
