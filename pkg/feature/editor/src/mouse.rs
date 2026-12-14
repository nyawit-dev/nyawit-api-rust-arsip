//! Seleksi teks mouse ala Bruno di semua field editor: klik
//! menempatkan kursor, seret memperluas seleksi, klik ganda
//! memilih kata (seret lanjutannya per kata), klik tiga kali
//! memilih baris, Shift+klik memperluas seleksi. Titik mouse
//! dipetakan ke offset char dari bounds area teks yang dicatat
//! renderer pkg/ui + aproksimasi metrik mono tetap
//! (`ui::offset_at_point`); tanpa bounds (frame pertama) klik
//! jatuh ke perilaku lama: fokus + kursor di akhir teks.

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EditorView {
    /// Metrik teks field: (lebar char, tinggi baris, multibaris).
    /// Selaras renderer pkg/ui: multibaris + URL = `BODY_MEDIUM`,
    /// field satu baris lain (termasuk sel grid KV dan field
    /// Auth ringkas) = `BODY_SMALL`, semua mono.
    fn field_metrics(&self, field: Field) -> (f32, f32, bool) {
        let multiline = Self::is_multiline(field);
        let style = if multiline || field == Field::Url {
            ::ui::theme::typography::BODY_MEDIUM
        } else {
            ::ui::theme::typography::BODY_SMALL
        };
        (
            ::ui::mono_char_width(f32::from(style.size) * self.theme.scale),
            f32::from(style.line_height) * self.theme.scale,
            multiline,
        )
    }

    /// Offset char dari titik mouse di `field`, bila bounds
    /// area teksnya sudah tercatat frame sebelumnya.
    fn offset_for(&self, field: Field, position: gpui::Point<Pixels>) -> Option<usize> {
        let bounds = self.field_bounds[field.index()].get()?;
        let (char_width, line_height, multiline) = self.field_metrics(field);
        // Field URL + sel grid bergeser mengikuti kursor:
        // titik mouse dipetakan ke teks yang sudah ter-scroll.
        let scroll = match field {
            Field::Url => self.url_scroll.get(),
            Field::RowEdit => self.row_scroll.get(),
            _ => 0.,
        };
        Some(::ui::offset_at_point(
            self.field_text(field),
            f32::from(position.x - bounds.origin.x) + scroll,
            f32::from(position.y - bounds.origin.y),
            char_width,
            line_height,
            multiline,
        ))
    }

    /// Mouse down di field mana pun (URL/params/headers/vars/
    /// body/docs/dll): fokus + kursor/seleksi dari titik klik.
    pub(crate) fn on_field_mouse_down(
        &mut self,
        field: Field,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Klik field lain menyelesaikan edit sel grid (baris
        // kosong baru ikut dibuang) dan memuat buffer Auth.
        if field != Field::RowEdit && self.row_edit_target.is_some() {
            self.finish_row_edit();
        }
        if let Field::AuthKey(index) = field {
            self.load_auth_buffer(index);
        }
        let was_active = self.active == field;
        self.active = field;
        let text = self.field_text(field).to_string();
        let mut cursor = self.cursor;
        let mut word = None;
        match self.offset_for(field, event.position) {
            Some(offset) if event.click_count >= 3 => {
                if Self::is_multiline(field) {
                    cursor.select_line_at(&text, offset);
                } else {
                    cursor.select_all(&text);
                }
            }
            Some(offset) if event.click_count == 2 => {
                word = Some(cursor.select_word_at(&text, offset));
            }
            Some(offset) => {
                cursor.begin_drag(&text, offset, event.modifiers.shift && was_active);
            }
            None => cursor = TextCursor::at_end(&text),
        }
        self.cursor = cursor;
        self.drag = Some(DragState { field, word });
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Seret mouse (handler di akar editor agar seret keluar
    /// field tetap memperluas seleksi, dijepit ke isi field).
    pub(crate) fn on_mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let Some(drag) = self.drag.clone() else {
            return;
        };
        let Some(offset) = self.offset_for(drag.field, event.position) else {
            return;
        };
        let mut cursor = self.cursor;
        match &drag.word {
            Some(word) => cursor.extend_word_selection(self.field_text(drag.field), word, offset),
            None => cursor.drag_to(self.field_text(drag.field), offset),
        }
        self.cursor = cursor;
        cx.notify();
    }

    pub(crate) fn on_mouse_up(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.notify();
        }
    }
}
