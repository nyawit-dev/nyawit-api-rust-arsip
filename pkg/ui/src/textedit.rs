//! Model edit teks murni (putaran poles A): kursor + seleksi di
//! atas `String`, dipakai editor agar panah/Home/End/Delete/
//! Ctrl+A/C/X/V bekerja, bukan hanya append/backspace.
//! Posisi adalah indeks byte yang selalu di batas char.
//!
//! Seleksi ala Bruno: highlight sungguhan (bukan penanda kurung)
//! digambar renderer dari `selection()`/`caret`, mouse
//! klik/seret/klik-ganda memetakan titik ke offset lewat
//! [`offset_at_point`]. Hit-testing mouse adalah aproksimasi
//! metrik mono: lebar char tetap [`MONO_ADVANCE_EM`] em
//! (advance `JetBrains Mono`; font fallback lain bisa meleset
//! beberapa px, dan char lebar/emoji dihitung satu sel).

use std::ops::Range;

/// Advance font mono dalam em (`JetBrains Mono` = 0.6em persis).
pub const MONO_ADVANCE_EM: f32 = 0.6;

/// Lebar satu sel char mono pada ukuran font `font_size` px.
#[must_use]
pub fn mono_char_width(font_size: f32) -> f32 {
    font_size * MONO_ADVANCE_EM
}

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

    /// Klik mouse: kursor pindah ke `pos`, seleksi dibuang.
    pub fn place_caret(&mut self, text: &str, pos: usize) {
        self.caret = clamp_boundary(text, pos);
        self.anchor = None;
    }

    /// Mulai seret mouse di `pos`: jangkar seleksi di titik awal
    /// (atau, dengan Shift, jangkar lama dipertahankan dan
    /// seleksi diperluas ke `pos` ala Bruno/VS Code).
    pub fn begin_drag(&mut self, text: &str, pos: usize, extend: bool) {
        self.clamp(text);
        let pos = clamp_boundary(text, pos);
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.caret);
            }
        } else {
            self.anchor = Some(pos);
        }
        self.caret = pos;
    }

    /// Seret mouse berlanjut: jangkar tetap, kursor mengikuti
    /// titik (boleh mundur melewati jangkar = seleksi terbalik).
    pub fn drag_to(&mut self, text: &str, pos: usize) {
        self.clamp(text);
        if self.anchor.is_none() {
            self.anchor = Some(self.caret);
        }
        self.caret = clamp_boundary(text, pos);
    }

    /// Klik ganda: seleksi kata (atau run spasi/tanda baca) di
    /// `pos`. Mengembalikan rentang terseleksi untuk seret
    /// lanjutan per kata ([`TextCursor::extend_word_selection`]).
    pub fn select_word_at(&mut self, text: &str, pos: usize) -> Range<usize> {
        let range = word_range_at(text, pos);
        self.anchor = Some(range.start);
        self.caret = range.end;
        range
    }

    /// Klik tiga kali: seleksi baris di `pos` (tanpa `\n` akhir).
    pub fn select_line_at(&mut self, text: &str, pos: usize) -> Range<usize> {
        let pos = clamp_boundary(text, pos);
        let start = text[..pos].rfind('\n').map_or(0, |index| index + 1);
        let end = text[pos..]
            .find('\n')
            .map_or(text.len(), |index| pos + index);
        self.anchor = Some(start);
        self.caret = end;
        start..end
    }

    /// Seret sesudah klik ganda: seleksi selalu mencakup kata
    /// awal utuh, diperluas ke titik seret di sisi mana pun.
    pub fn extend_word_selection(&mut self, text: &str, word: &Range<usize>, pos: usize) {
        let pos = clamp_boundary(text, pos);
        if pos < word.start {
            self.anchor = Some(word.end);
            self.caret = pos;
        } else if pos > word.end {
            self.anchor = Some(word.start);
            self.caret = pos;
        } else {
            self.anchor = Some(word.start);
            self.caret = word.end;
        }
    }

    /// Teks tampil dengan penanda kursor/seleksi untuk field
    /// sederhana GPUI (tanpa shaping kustom): seleksi dibungkus
    /// `⟦...⟧`, kursor `▏`. Permukaan yang sudah punya highlight
    /// sungguhan (editor/response) tidak memakai ini lagi.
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum CharClass {
    Word,
    Space,
    Punct,
}

fn char_class(ch: char) -> CharClass {
    if ch.is_alphanumeric() || ch == '_' {
        CharClass::Word
    } else if ch.is_whitespace() {
        CharClass::Space
    } else {
        CharClass::Punct
    }
}

/// Rentang "kata" di `pos` untuk klik ganda: run char sekelas
/// (kata = alfanumerik + `_`, spasi, tanda baca) yang memuat
/// char di `pos`; di akhir teks memakai char sebelumnya.
/// Baris kosong / teks kosong = rentang kosong di `pos`.
#[must_use]
pub fn word_range_at(text: &str, pos: usize) -> Range<usize> {
    let pos = clamp_boundary(text, pos);
    let probe = if pos < text.len() {
        pos
    } else {
        match prev_boundary(text, pos) {
            Some(prev) => prev,
            None => return pos..pos,
        }
    };
    let Some(ch) = text[probe..].chars().next() else {
        return pos..pos;
    };
    if ch == '\n' {
        return probe..probe;
    }
    let class = char_class(ch);
    let mut start = probe;
    while let Some(prev) = prev_boundary(text, start) {
        let prev_ch = text[prev..].chars().next().expect("batas char");
        if prev_ch == '\n' || char_class(prev_ch) != class {
            break;
        }
        start = prev;
    }
    let mut end = probe + ch.len_utf8();
    while end < text.len() {
        let next_ch = text[end..].chars().next().expect("batas char");
        if next_ch == '\n' || char_class(next_ch) != class {
            break;
        }
        end += next_ch.len_utf8();
    }
    start..end
}

/// Baris (0-based) + kolom char dari offset byte `pos`.
#[must_use]
pub fn line_col(text: &str, pos: usize) -> (usize, usize) {
    let pos = clamp_boundary(text, pos);
    let before = &text[..pos];
    let line = before.matches('\n').count();
    let line_start = before.rfind('\n').map_or(0, |index| index + 1);
    (line, text[line_start..pos].chars().count())
}

/// Offset byte dari titik mouse relatif terhadap asal area teks
/// (`x`/`y` px, boleh negatif = dijepit ke awal). Kolom =
/// pembulatan `x / char_width` (klik di paruh kanan sel =
/// sesudah char), baris = `y / line_height` untuk multibaris.
/// Aproksimasi metrik mono tetap; lihat catatan modul.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn offset_at_point(
    text: &str,
    x: f32,
    y: f32,
    char_width: f32,
    line_height: f32,
    multiline: bool,
) -> usize {
    let column = if char_width > 0. {
        (x.max(0.) / char_width).round() as usize
    } else {
        0
    };
    let target_line = if multiline && line_height > 0. {
        (y.max(0.) / line_height).floor() as usize
    } else {
        0
    };
    let mut line_start = 0;
    for _ in 0..target_line {
        match text[line_start..].find('\n') {
            Some(index) => line_start += index + 1,
            None => break,
        }
    }
    let line_end = text[line_start..]
        .find('\n')
        .map_or(text.len(), |index| line_start + index);
    let mut offset = line_end;
    for (count, (index, _)) in text[line_start..line_end].char_indices().enumerate() {
        if count == column {
            offset = line_start + index;
            break;
        }
    }
    offset
}

/// Segmen seleksi per baris untuk highlight multibaris:
/// `(indeks baris, rentang byte relatif terhadap awal baris)`.
/// Rentang boleh berakhir di `panjang_baris + 1` bila seleksi
/// mencakup `\n` akhir baris (renderer menjepit ke teks tampil;
/// baris kosong tampil sebagai satu spasi sehingga segmen
/// `0..1` tetap terlihat). Baris tanpa irisan dilewati.
#[must_use]
pub fn line_selection_segments(text: &str, selection: &Range<usize>) -> Vec<(usize, Range<usize>)> {
    let start = clamp_boundary(text, selection.start.min(selection.end));
    let end = clamp_boundary(text, selection.end.max(selection.start));
    if start >= end {
        return Vec::new();
    }
    let mut segments = Vec::new();
    let mut line_start = 0;
    for (line_index, line) in text.split('\n').enumerate() {
        // Akhir baris termasuk `\n` pemisah (kecuali baris akhir).
        let line_span_end =
            line_start + line.len() + usize::from(line_start + line.len() < text.len());
        let seg_start = start.max(line_start);
        let seg_end = end.min(line_span_end);
        if seg_start < seg_end {
            segments.push((line_index, seg_start - line_start..seg_end - line_start));
        }
        line_start = line_span_end;
    }
    segments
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

/// Keyboard permukaan read-only (body response): Ctrl/Cmd+A
/// seleksi semua, Ctrl/Cmd+C salin seleksi, Shift+panah/
/// Home/End memperluas seleksi, panah/Home/End memindah
/// kursor, Escape membuang seleksi. Teks tidak pernah berubah.
/// Mengembalikan true bila event ditangani.
pub fn apply_selection_key(
    text: &str,
    cursor: &mut TextCursor,
    event: &gpui::KeyDownEvent,
    cx: &mut gpui::App,
) -> bool {
    let key = event.keystroke.key.as_str();
    let modifiers = event.keystroke.modifiers;
    cursor.clamp(text);
    if (modifiers.control || modifiers.platform) && !modifiers.alt {
        match key {
            "a" => {
                cursor.select_all(text);
                return true;
            }
            "c" => {
                if let Some(selected) = cursor.selected_text(text) {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(selected.to_string()));
                }
                return true;
            }
            _ => return false,
        }
    }
    if modifiers.alt || modifiers.control || modifiers.platform {
        return false;
    }
    let shift = modifiers.shift;
    match key {
        "left" => cursor.move_left(text, shift),
        "right" => cursor.move_right(text, shift),
        "up" => {
            if !cursor.move_line(text, false, shift) {
                cursor.move_home(text, shift);
            }
        }
        "down" => {
            if !cursor.move_line(text, true, shift) {
                cursor.move_end(text, shift);
            }
        }
        "home" => cursor.move_home(text, shift),
        "end" => cursor.move_end(text, shift),
        "escape" => cursor.anchor = None,
        _ => return false,
    }
    true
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
    fn klik_ganda_pilih_kata() {
        let text = "https://api.contoh.com/{{baseUrl}}/x_1 y";
        // Di tengah kata, di tanda baca, di spasi, di akhir teks.
        assert_eq!(word_range_at(text, 10), 8..11); // api
        assert_eq!(word_range_at(text, 5), 5..8); // ://
        assert_eq!(word_range_at(text, 38), 38..39); // spasi
        assert_eq!(word_range_at(text, text.len()), 39..40); // y
        assert_eq!(word_range_at("", 0), 0..0);
        assert_eq!(word_range_at("a\n\nb", 2), 2..2); // baris kosong
        let mut cursor = TextCursor::default();
        let word = cursor.select_word_at(text, 36);
        assert_eq!(&text[word], "x_1");
        assert_eq!(cursor.selected_text(text), Some("x_1"));
        // Unicode: kata beraksen utuh, offset byte benar.
        let uni = "héllo wörld";
        assert_eq!(&uni[word_range_at(uni, 3)], "héllo");
    }

    #[test]
    fn seret_mouse_jangkar_dan_kursor() {
        let text = "satu dua tiga";
        let mut cursor = TextCursor::default();
        cursor.begin_drag(text, 5, false);
        cursor.drag_to(text, 8);
        assert_eq!(cursor.selected_text(text), Some("dua"));
        // Seret mundur melewati jangkar: seleksi terbalik.
        cursor.drag_to(text, 0);
        assert_eq!(cursor.selected_text(text), Some("satu "));
        assert_eq!(cursor.caret, 0);
        assert_eq!(cursor.anchor, Some(5));
        // Shift+klik memperluas dari jangkar lama.
        cursor.begin_drag(text, 13, true);
        assert_eq!(cursor.selected_text(text), Some("dua tiga"));
        // Klik biasa membuang seleksi.
        cursor.place_caret(text, 4);
        assert_eq!(cursor.selection(), None);
        assert_eq!(cursor.caret, 4);
        // Seret sesudah klik ganda: kata awal selalu utuh.
        let word = cursor.select_word_at(text, 6); // dua
        cursor.extend_word_selection(text, &word, 13);
        assert_eq!(cursor.selected_text(text), Some("dua tiga"));
        cursor.extend_word_selection(text, &word, 0);
        assert_eq!(cursor.selected_text(text), Some("satu dua"));
        cursor.extend_word_selection(text, &word, 7);
        assert_eq!(cursor.selected_text(text), Some("dua"));
    }

    #[test]
    fn offset_titik_mouse() {
        // char_width 10, line_height 20.
        let text = "abcd\nef\nghij";
        assert_eq!(offset_at_point(text, 0., 0., 10., 20., true), 0);
        assert_eq!(offset_at_point(text, 14., 0., 10., 20., true), 1);
        assert_eq!(offset_at_point(text, 15., 0., 10., 20., true), 2); // paruh kanan sel
        assert_eq!(offset_at_point(text, 999., 0., 10., 20., true), 4); // jepit akhir baris
        assert_eq!(offset_at_point(text, 10., 25., 10., 20., true), 6); // baris 2 kolom 1
        assert_eq!(offset_at_point(text, 0., 999., 10., 20., true), 8); // baris terakhir
        assert_eq!(offset_at_point(text, -5., -5., 10., 20., true), 0);
        // Satu baris: y diabaikan.
        assert_eq!(offset_at_point("abcd", 20., 999., 10., 20., false), 2);
        // Unicode: kolom menghitung char, bukan byte.
        let uni = "a🌴b";
        assert_eq!(offset_at_point(uni, 20., 0., 10., 20., false), 5);
        assert_eq!(line_col("ab\nc🌴d", 8), (1, 2));
    }

    #[test]
    fn segmen_seleksi_multibaris() {
        let text = "ab\n\ncd";
        // Seleksi "b\n\nc": baris 0 segmen 1..3 (termasuk \n),
        // baris kosong 0..1, baris 2 0..1.
        assert_eq!(
            line_selection_segments(text, &(1..5)),
            vec![(0, 1..3), (1, 0..1), (2, 0..1)]
        );
        assert_eq!(
            line_selection_segments(text, &(0..6)),
            vec![(0, 0..3), (1, 0..1), (2, 0..2)]
        );
        assert_eq!(line_selection_segments(text, &(4..6)), vec![(2, 0..2)]);
        assert_eq!(line_selection_segments(text, &(2..2)), Vec::new());
        // Seleksi terbalik dinormalisasi.
        assert_eq!(
            line_selection_segments(text, &std::ops::Range { start: 5, end: 1 }).len(),
            3
        );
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
