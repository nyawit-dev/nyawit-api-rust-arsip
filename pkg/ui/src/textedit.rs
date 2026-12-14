//! Model edit teks murni (putaran poles A): kursor + seleksi di
//! atas `String`, dipakai editor agar panah/Home/End/Delete/
//! Ctrl+A/C/X/V bekerja, bukan hanya append/backspace.
//! Posisi adalah indeks byte yang selalu di batas char.

/// Keadaan kursor + jangkar seleksi untuk satu field teks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextCursor {
    /// Posisi kursor (byte).
    pub caret: usize,
    /// Jangkar seleksi; `None` = tidak ada seleksi.
    pub anchor: Option<usize>,
}

impl TextCursor {
    pub fn at_end(text: &str) -> Self {
        Self {
            caret: text.len(),
            anchor: None,
        }
    }

    /// Rentang seleksi terurut, bila ada dan tidak kosong.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        match anchor.cmp(&self.caret) {
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Less => Some((anchor, self.caret)),
            std::cmp::Ordering::Greater => Some((self.caret, anchor)),
        }
    }

    pub fn selected_text<'a>(&self, text: &'a str) -> Option<&'a str> {
        let (start, end) = self.selection()?;
        text.get(start..end)
    }

    /// Jepit posisi ke batas char yang sah di `text`.
    pub fn clamp(&mut self, text: &str) {
        self.caret = clamp_boundary(text, self.caret);
        if let Some(anchor) = self.anchor {
            self.anchor = Some(clamp_boundary(text, anchor));
        }
    }

    fn delete_selection(&mut self, text: &mut String) -> bool {
        let Some((start, end)) = self.selection() else {
            return false;
        };
        text.replace_range(start..end, "");
        self.caret = start;
        self.anchor = None;
        true
    }

    /// Sisipkan teks di kursor (mengganti seleksi).
    pub fn insert(&mut self, text: &mut String, insert: &str) {
        self.clamp(text);
        self.delete_selection(text);
        text.insert_str(self.caret, insert);
        self.caret += insert.len();
    }

    /// Backspace: hapus seleksi / satu char sebelum kursor.
    pub fn backspace(&mut self, text: &mut String) {
        self.clamp(text);
        if self.delete_selection(text) {
            return;
        }
        if let Some(prev) = prev_boundary(text, self.caret) {
            text.replace_range(prev..self.caret, "");
            self.caret = prev;
        }
    }

    /// Delete: hapus seleksi / satu char sesudah kursor.
    pub fn delete(&mut self, text: &mut String) {
        self.clamp(text);
        if self.delete_selection(text) {
            return;
        }
        if let Some(next) = next_boundary(text, self.caret) {
            text.replace_range(self.caret..next, "");
        }
    }

    /// Potong seleksi (atau seluruh teks bila tanpa seleksi tidak
    /// memotong apa pun). Mengembalikan teks terpotong.
    pub fn cut(&mut self, text: &mut String) -> Option<String> {
        self.clamp(text);
        let selected = self.selected_text(text)?.to_string();
        self.delete_selection(text);
        Some(selected)
    }

    pub fn select_all(&mut self, text: &str) {
        self.anchor = Some(0);
        self.caret = text.len();
    }

    /// Gerak kiri/kanan; `extend` = perluas seleksi (Shift).
    /// Tanpa extend dan ada seleksi: lompat ke ujung seleksi.
    pub fn move_left(&mut self, text: &str, extend: bool) {
        self.clamp(text);
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.caret);
            }
            if let Some(prev) = prev_boundary(text, self.caret) {
                self.caret = prev;
            }
        } else if let Some((start, _)) = self.selection() {
            self.caret = start;
            self.anchor = None;
        } else {
            self.anchor = None;
            if let Some(prev) = prev_boundary(text, self.caret) {
                self.caret = prev;
            }
        }
    }

    pub fn move_right(&mut self, text: &str, extend: bool) {
        self.clamp(text);
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.caret);
            }
            if let Some(next) = next_boundary(text, self.caret) {
                self.caret = next;
            }
        } else if let Some((_, end)) = self.selection() {
            self.caret = end;
            self.anchor = None;
        } else {
            self.anchor = None;
            if let Some(next) = next_boundary(text, self.caret) {
                self.caret = next;
            }
        }
    }

    /// Home: awal baris saat ini. End: akhir baris saat ini.
    pub fn move_home(&mut self, text: &str, extend: bool) {
        self.clamp(text);
        if extend && self.anchor.is_none() {
            self.anchor = Some(self.caret);
        }
        if !extend {
            self.anchor = None;
        }
        self.caret = text[..self.caret].rfind('\n').map_or(0, |index| index + 1);
    }

    pub fn move_end(&mut self, text: &str, extend: bool) {
        self.clamp(text);
        if extend && self.anchor.is_none() {
            self.anchor = Some(self.caret);
        }
        if !extend {
            self.anchor = None;
        }
        self.caret = text[self.caret..]
            .find('\n')
            .map_or(text.len(), |index| self.caret + index);
    }

    /// Panah atas/bawah antar baris (kolom dipertahankan sebisa
    /// mungkin). Mengembalikan false bila tidak ada baris tujuan.
    pub fn move_line(&mut self, text: &str, down: bool, extend: bool) -> bool {
        self.clamp(text);
        let line_start = text[..self.caret].rfind('\n').map_or(0, |i| i + 1);
        let column = text[line_start..self.caret].chars().count();
        let target_start = if down {
            match text[self.caret..].find('\n') {
                Some(index) => self.caret + index + 1,
                None => return false,
            }
        } else {
            if line_start == 0 {
                return false;
            }
            text[..line_start - 1].rfind('\n').map_or(0, |i| i + 1)
        };
        let target_line = &text[target_start..];
        let target_len = target_line.find('\n').unwrap_or(target_line.len());
        let mut offset = target_len;
        for (count, (index, _)) in target_line[..target_len].char_indices().enumerate() {
            if count == column {
                offset = index;
                break;
            }
        }
        if extend && self.anchor.is_none() {
            self.anchor = Some(self.caret);
        }
        if !extend {
            self.anchor = None;
        }
        self.caret = target_start + offset;
        true
    }

    /// Teks tampil dengan penanda kursor/seleksi untuk field
    /// sederhana GPUI (tanpa shaping kustom): seleksi dibungkus
    /// `⟦...⟧`, kursor `▏`.
    pub fn render_marked(&self, text: &str) -> String {
        let mut cursor = *self;
        cursor.clamp(text);
        match cursor.selection() {
            Some((start, end)) => {
                format!("{}⟦{}⟧{}", &text[..start], &text[start..end], &text[end..])
            }
            None => format!("{}▏{}", &text[..cursor.caret], &text[cursor.caret..]),
        }
    }
}

/// Hasil pemrosesan satu key event pada field teks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKeyOutcome {
    /// Tidak ditangani (biarkan naik ke handler global / shortcut).
    Ignored,
    /// Kursor atau seleksi bergerak tanpa mengubah teks.
    CursorMoved,
    /// Teks berubah.
    Changed,
    /// Enter pada field satu baris.
    Submit,
    /// Escape ditekan.
    Escape,
}

/// Terapkan event keyboard GPUI ke `(text, cursor)` lengkap dengan
/// panah, Home/End, Delete/Backspace, Ctrl+A/C/X/V, dan `AltGr` (`ctrl+alt`).
#[allow(clippy::too_many_lines)]
pub fn apply_text_key(
    text: &mut String,
    cursor: &mut TextCursor,
    event: &gpui::KeyDownEvent,
    multiline: bool,
    cx: &mut gpui::App,
) -> TextKeyOutcome {
    let key = event.keystroke.key.as_str();
    let modifiers = event.keystroke.modifiers;
    cursor.clamp(text);

    // Shortcut Ctrl/Cmd (bukan AltGr = ctrl+alt di Windows).
    if (modifiers.control || modifiers.platform) && !modifiers.alt {
        match key {
            "a" => {
                cursor.select_all(text);
                return TextKeyOutcome::CursorMoved;
            }
            "c" => {
                let copied = cursor
                    .selected_text(text)
                    .map_or_else(|| text.clone(), str::to_string);
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied));
                return TextKeyOutcome::CursorMoved;
            }
            "x" => {
                if let Some(cut) = cursor.cut(text) {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(cut));
                    return TextKeyOutcome::Changed;
                }
                return TextKeyOutcome::CursorMoved;
            }
            "v" => {
                if let Some(pasted) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let clean = if multiline {
                        pasted
                    } else {
                        pasted.replace(['\r', '\n'], " ")
                    };
                    cursor.insert(text, &clean);
                    return TextKeyOutcome::Changed;
                }
                return TextKeyOutcome::CursorMoved;
            }
            _ => return TextKeyOutcome::Ignored,
        }
    }

    if modifiers.alt && !modifiers.control && event.keystroke.key_char.is_none() {
        return TextKeyOutcome::Ignored;
    }

    let shift = modifiers.shift;
    match key {
        "backspace" => {
            cursor.backspace(text);
            TextKeyOutcome::Changed
        }
        "delete" => {
            cursor.delete(text);
            TextKeyOutcome::Changed
        }
        "left" => {
            cursor.move_left(text, shift);
            TextKeyOutcome::CursorMoved
        }
        "right" => {
            cursor.move_right(text, shift);
            TextKeyOutcome::CursorMoved
        }
        "up" => {
            if !cursor.move_line(text, false, shift) {
                cursor.move_home(text, shift);
            }
            TextKeyOutcome::CursorMoved
        }
        "down" => {
            if !cursor.move_line(text, true, shift) {
                cursor.move_end(text, shift);
            }
            TextKeyOutcome::CursorMoved
        }
        "home" => {
            cursor.move_home(text, shift);
            TextKeyOutcome::CursorMoved
        }
        "end" => {
            cursor.move_end(text, shift);
            TextKeyOutcome::CursorMoved
        }
        "enter" => {
            if multiline {
                cursor.insert(text, "\n");
                TextKeyOutcome::Changed
            } else {
                TextKeyOutcome::Submit
            }
        }
        "escape" => {
            cursor.anchor = None;
            TextKeyOutcome::Escape
        }
        _ => {
            if let Some(ch) = &event.keystroke.key_char {
                if !modifiers.control || modifiers.alt {
                    cursor.insert(text, ch);
                    return TextKeyOutcome::Changed;
                }
            }
            TextKeyOutcome::Ignored
        }
    }
}

fn clamp_boundary(text: &str, pos: usize) -> usize {
    let mut pos = pos.min(text.len());
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

fn prev_boundary(text: &str, pos: usize) -> Option<usize> {
    text[..pos].char_indices().last().map(|(index, _)| index)
}

fn next_boundary(text: &str, pos: usize) -> Option<usize> {
    text[pos..].chars().next().map(|ch| pos + ch.len_utf8())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_dengan_kursor_dan_seleksi() {
        let mut text = "halo dunia".to_string();
        let mut cursor = TextCursor::at_end(&text);
        cursor.move_left(&text, false);
        cursor.move_left(&text, true);
        cursor.move_left(&text, true);
        assert_eq!(cursor.selected_text(&text), Some("ni"));
        cursor.insert(&mut text, "mu");
        assert_eq!(text, "halo dumua");
        cursor.move_home(&text, false);
        assert_eq!(cursor.caret, 0);
        cursor.delete(&mut text);
        assert_eq!(text, "alo dumua");
        cursor.select_all(&text);
        assert_eq!(cursor.cut(&mut text).as_deref(), Some("alo dumua"));
        assert_eq!(text, "");
    }

    #[test]
    fn baris_home_end_dan_panah_vertikal() {
        let text = "satu\ndua tiga\nempat".to_string();
        let mut cursor = TextCursor {
            caret: 7,
            anchor: None,
        };
        cursor.move_home(&text, false);
        assert_eq!(cursor.caret, 5);
        cursor.move_end(&text, false);
        assert_eq!(cursor.caret, 13);
        assert!(cursor.move_line(&text, true, false));
        assert_eq!(&text[..cursor.caret], "satu\ndua tiga\nempat");
        assert!(cursor.move_line(&text, false, false));
        assert_eq!(cursor.caret, 10); // kolom 5 dipertahankan
    }

    #[test]
    fn unicode_aman() {
        let mut text = "a🌴b".to_string();
        let mut cursor = TextCursor::at_end(&text);
        cursor.backspace(&mut text);
        cursor.backspace(&mut text);
        assert_eq!(text, "a");
        assert_eq!(cursor.render_marked(&text), "a▏");
    }
}
