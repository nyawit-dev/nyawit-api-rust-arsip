//! Model murni tanpa GPUI: seleksi teks, penyuntingan field, dan
//! tokenizer sorotan variabel `{{var}}`. Semua bisa diuji tanpa jendela.

use std::collections::HashSet;
use std::ops::Range;

/// Seleksi teks berbasis indeks karakter (bukan byte), agar aman untuk
/// teks Unicode. `anchor` adalah titik awal, `head` adalah caret aktif.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    /// Titik jangkar seleksi (indeks karakter).
    pub anchor: usize,
    /// Titik caret aktif (indeks karakter).
    pub head: usize,
}

impl Selection {
    /// Seleksi kosong (caret saja) di posisi `at`.
    #[must_use]
    pub fn caret(at: usize) -> Self {
        Self {
            anchor: at,
            head: at,
        }
    }

    /// Seleksi dari `anchor` sampai `head`.
    #[must_use]
    pub fn new(anchor: usize, head: usize) -> Self {
        Self { anchor, head }
    }

    /// Rentang terurut `start..end` dari seleksi ini.
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    /// Benar bila tidak ada karakter terpilih.
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    /// Jumlah karakter terpilih.
    pub fn len(&self) -> usize {
        self.range().len()
    }

    /// Pindahkan caret ke `at`; bila `extend` benar, jangkar dipertahankan
    /// sehingga seleksi membesar/menyusut.
    pub fn move_to(&mut self, at: usize, extend: bool) {
        self.head = at;
        if !extend {
            self.anchor = at;
        }
    }

    /// Jepit kedua ujung seleksi ke `0..=max`.
    pub fn clamp(&mut self, max: usize) {
        self.anchor = self.anchor.min(max);
        self.head = self.head.min(max);
    }
}

/// Posisi caret terurai: indeks karakter global plus baris/kolom
/// (keduanya berbasis 0) untuk menggambar caret dan nomor baris.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaretPosition {
    /// Indeks karakter global di dalam nilai.
    pub index: usize,
    /// Baris berbasis 0.
    pub line: usize,
    /// Kolom berbasis 0 di dalam barisnya (dalam karakter).
    pub column: usize,
}

/// Potongan seleksi pada satu baris, siap digambar sebagai latar seleksi
/// tanpa host perlu memotong seleksi global per baris sendiri.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionSpan {
    /// Baris berbasis 0 yang memuat potongan ini.
    pub line: usize,
    /// Rentang indeks karakter global yang terpilih pada baris ini
    /// (tidak termasuk karakter newline di ujung baris).
    pub range: Range<usize>,
    /// Kolom awal berbasis 0.
    pub start_column: usize,
    /// Kolom akhir berbasis 0 (eksklusif).
    pub end_column: usize,
    /// Benar bila seleksi juga mencakup newline sesudah baris ini;
    /// renderer biasanya menggambar satu sel seleksi ekstra di ujung baris.
    pub includes_newline: bool,
}

/// Jepit offset scroll ke rentang sah `0..=content - viewport`.
/// Konten yang muat seluruhnya selalu menghasilkan 0.
#[must_use]
pub fn clamp_scroll_offset(offset: f32, content_size: f32, viewport_size: f32) -> f32 {
    let max = (content_size - viewport_size).max(0.0);
    if offset.is_nan() {
        0.0
    } else {
        offset.clamp(0.0, max)
    }
}

/// Offset scroll terkecil yang berubah dari `current` agar titik
/// `position` (mis. x caret) terlihat di dalam viewport selebar
/// `viewport_size` dengan bantalan `padding` di kedua tepi.
#[must_use]
pub fn scroll_offset_to_reveal(
    current: f32,
    position: f32,
    viewport_size: f32,
    padding: f32,
) -> f32 {
    if viewport_size <= 0.0 || position.is_nan() {
        return current.max(0.0);
    }
    let padding = padding.max(0.0).min(viewport_size / 2.0);
    if position < current + padding {
        (position - padding).max(0.0)
    } else if position > current + viewport_size - padding {
        position - viewport_size + padding
    } else {
        current.max(0.0)
    }
}

/// Model field teks satu atau banyak baris: nilai plus seleksi/caret
/// dan offset scroll horizontal. Komponen `TextField` hanya menggambar
/// model ini; penyuntingan (ketik, hapus, panah, Home/End, pilih semua,
/// klik/drag mouse, gerak antarbaris) hidup di sini agar bisa diuji
/// tanpa jendela. Semua indeks adalah indeks karakter, bukan byte.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextFieldModel {
    value: String,
    selection: Selection,
    horizontal_scroll_offset_px: i32,
}

impl TextFieldModel {
    /// Model kosong dengan caret di awal.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Model berisi `value` dengan caret di akhir.
    #[must_use]
    pub fn with_value(value: impl Into<String>) -> Self {
        let value = value.into();
        let end = value.chars().count();
        Self {
            value,
            selection: Selection::caret(end),
            horizontal_scroll_offset_px: 0,
        }
    }

    /// Nilai teks saat ini.
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Seleksi/caret saat ini.
    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Jumlah karakter nilai.
    pub fn char_len(&self) -> usize {
        self.value.chars().count()
    }

    /// Teks yang sedang terpilih, kosong bila hanya caret.
    pub fn selected_text(&self) -> String {
        let range = self.selection.range();
        self.value
            .chars()
            .skip(range.start)
            .take(range.len())
            .collect()
    }

    /// Ganti seluruh nilai; caret pindah ke akhir.
    pub fn set_value(&mut self, value: impl Into<String>) {
        *self = Self::with_value(value);
    }

    /// Sisipkan `text` menggantikan seleksi; caret berakhir sesudahnya.
    pub fn insert(&mut self, text: &str) {
        let range = self.selection.range();
        let mut chars: Vec<char> = self.value.chars().collect();
        let inserted: Vec<char> = text.chars().collect();
        let caret = range.start + inserted.len();
        chars.splice(range, inserted);
        self.value = chars.into_iter().collect();
        self.selection = Selection::caret(caret);
    }

    /// Hapus seleksi, atau satu karakter sebelum caret (Backspace).
    /// Mengembalikan benar bila ada yang terhapus.
    pub fn backspace(&mut self) -> bool {
        if !self.selection.is_empty() {
            self.insert("");
            return true;
        }
        if self.selection.head == 0 {
            return false;
        }
        self.selection = Selection::new(self.selection.head - 1, self.selection.head);
        self.insert("");
        true
    }

    /// Hapus seleksi, atau satu karakter sesudah caret (Delete).
    /// Mengembalikan benar bila ada yang terhapus.
    pub fn delete(&mut self) -> bool {
        if !self.selection.is_empty() {
            self.insert("");
            return true;
        }
        if self.selection.head >= self.char_len() {
            return false;
        }
        self.selection = Selection::new(self.selection.head, self.selection.head + 1);
        self.insert("");
        true
    }

    /// Geser caret satu karakter ke kiri. Tanpa `extend`, seleksi yang ada
    /// diciutkan ke ujung kirinya, meniru perilaku editor desktop.
    pub fn move_left(&mut self, extend: bool) {
        if !extend && !self.selection.is_empty() {
            let start = self.selection.range().start;
            self.selection = Selection::caret(start);
            return;
        }
        let at = self.selection.head.saturating_sub(1);
        self.selection.move_to(at, extend);
    }

    /// Geser caret satu karakter ke kanan; cerminan [`Self::move_left`].
    pub fn move_right(&mut self, extend: bool) {
        if !extend && !self.selection.is_empty() {
            let end = self.selection.range().end;
            self.selection = Selection::caret(end);
            return;
        }
        let at = (self.selection.head + 1).min(self.char_len());
        self.selection.move_to(at, extend);
    }

    /// Pindahkan caret ke awal teks.
    pub fn move_home(&mut self, extend: bool) {
        self.selection.move_to(0, extend);
    }

    /// Pindahkan caret ke akhir teks.
    pub fn move_end(&mut self, extend: bool) {
        let end = self.char_len();
        self.selection.move_to(end, extend);
    }

    /// Pilih seluruh teks.
    pub fn select_all(&mut self) {
        self.selection = Selection::new(0, self.char_len());
    }

    /// Letakkan caret di indeks karakter `at` (dijepit ke batas teks).
    pub fn set_caret(&mut self, at: usize, extend: bool) {
        let at = at.min(self.char_len());
        self.selection.move_to(at, extend);
    }

    /// Pasang seleksi dari luar (mis. hasil klik/drag yang dihitung
    /// komponen); kedua ujung dijepit ke batas teks.
    pub fn set_selection(&mut self, mut selection: Selection) {
        selection.clamp(self.char_len());
        self.selection = selection;
    }

    /// Teks terpilih untuk disalin ke clipboard host.
    pub fn copy(&self) -> String {
        self.selected_text()
    }

    /// Potong seleksi: kembalikan teksnya untuk clipboard lalu hapus.
    pub fn cut(&mut self) -> String {
        let text = self.selected_text();
        if !text.is_empty() {
            self.insert("");
        }
        text
    }

    /// Rentang karakter tiap baris, tanpa karakter newline-nya.
    /// `\r\n` dan `\r` tunggal dihitung satu pemisah baris. Nilai kosong
    /// menghasilkan satu baris kosong; nilai berakhiran newline
    /// menghasilkan baris kosong terakhir, seperti editor sungguhan.
    #[must_use]
    pub fn line_ranges(&self) -> Vec<Range<usize>> {
        let mut lines = Vec::new();
        let mut start = 0;
        let mut chars = self.value.chars().enumerate().peekable();
        let mut len = 0;
        while let Some((i, ch)) = chars.next() {
            len = i + 1;
            match ch {
                '\n' => {
                    lines.push(start..i);
                    start = i + 1;
                }
                '\r' => {
                    lines.push(start..i);
                    if matches!(chars.peek(), Some((_, '\n'))) {
                        let (j, _) = chars.next().expect("peeked newline");
                        len = j + 1;
                        start = j + 1;
                    } else {
                        start = i + 1;
                    }
                }
                _ => {}
            }
        }
        lines.push(start..len);
        lines
    }

    /// Jumlah baris nilai (minimal 1).
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.line_ranges().len()
    }

    /// Rentang karakter baris `line` tanpa newline, bila ada.
    #[must_use]
    pub fn line_range(&self, line: usize) -> Option<Range<usize>> {
        self.line_ranges().into_iter().nth(line)
    }

    /// Teks baris `line` tanpa newline, bila ada.
    #[must_use]
    pub fn line_text(&self, line: usize) -> Option<String> {
        let range = self.line_range(line)?;
        Some(
            self.value
                .chars()
                .skip(range.start)
                .take(range.len())
                .collect(),
        )
    }

    /// Uraikan indeks karakter global menjadi baris/kolom berbasis 0.
    /// Indeks tepat pada newline dihitung sebagai ujung barisnya;
    /// indeks sesudah newline adalah awal baris berikutnya.
    #[must_use]
    pub fn position_at(&self, index: usize) -> CaretPosition {
        let index = index.min(self.char_len());
        let lines = self.line_ranges();
        for (line, range) in lines.iter().enumerate() {
            let is_last = line + 1 == lines.len();
            if index <= range.end || is_last {
                return CaretPosition {
                    index,
                    line,
                    column: index.saturating_sub(range.start).min(range.len()),
                };
            }
        }
        CaretPosition {
            index,
            line: 0,
            column: index,
        }
    }

    /// Posisi caret aktif terurai baris/kolom.
    #[must_use]
    pub fn caret_position(&self) -> CaretPosition {
        self.position_at(self.selection.head)
    }

    /// Indeks karakter global untuk `line`/`column` berbasis 0;
    /// keduanya dijepit ke baris terakhir / ujung baris.
    #[must_use]
    pub fn index_at_line_column(&self, line: usize, column: usize) -> usize {
        let lines = self.line_ranges();
        let range = lines.get(line).or_else(|| lines.last());
        match range {
            Some(range) => range.start + column.min(range.len()),
            None => 0,
        }
    }

    /// Pindahkan caret satu baris ke atas, kolom dipertahankan sejauh
    /// baris tujuan cukup panjang. Di baris pertama caret ke awal baris.
    pub fn move_up(&mut self, extend: bool) {
        let pos = self.caret_position();
        let at = if pos.line == 0 {
            self.index_at_line_column(0, 0)
        } else {
            self.index_at_line_column(pos.line - 1, pos.column)
        };
        self.selection.move_to(at, extend);
    }

    /// Pindahkan caret satu baris ke bawah; cerminan [`Self::move_up`].
    pub fn move_down(&mut self, extend: bool) {
        let pos = self.caret_position();
        let at = self.index_at_line_column(pos.line + 1, pos.column);
        self.selection.move_to(at, extend);
    }

    /// Pindahkan caret ke awal barisnya (Home pada editor multi-baris).
    pub fn move_line_start(&mut self, extend: bool) {
        let pos = self.caret_position();
        let at = self.index_at_line_column(pos.line, 0);
        self.selection.move_to(at, extend);
    }

    /// Pindahkan caret ke ujung barisnya (End pada editor multi-baris).
    pub fn move_line_end(&mut self, extend: bool) {
        let pos = self.caret_position();
        let at = self
            .line_range(pos.line)
            .map_or(self.char_len(), |range| range.end);
        self.selection.move_to(at, extend);
    }

    /// Pilih kata di sekitar indeks `at` (klik ganda). Kata adalah
    /// rentetan alfanumerik/`_`; di luar kata, satu karakter non-spasi
    /// dipilih, dan di spasi kosong seleksi menjadi caret.
    pub fn select_word_at(&mut self, at: usize) {
        let chars: Vec<char> = self.value.chars().collect();
        if chars.is_empty() {
            self.selection = Selection::caret(0);
            return;
        }
        let at = at.min(chars.len() - 1);
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        if is_word(chars[at]) {
            let mut start = at;
            while start > 0 && is_word(chars[start - 1]) {
                start -= 1;
            }
            let mut end = at + 1;
            while end < chars.len() && is_word(chars[end]) {
                end += 1;
            }
            self.selection = Selection::new(start, end);
        } else if chars[at].is_whitespace() {
            self.selection = Selection::caret(at);
        } else {
            self.selection = Selection::new(at, at + 1);
        }
    }

    /// Pilih seluruh baris yang memuat indeks `at` (klik tiga kali),
    /// tanpa newline-nya.
    pub fn select_line_at(&mut self, at: usize) {
        let pos = self.position_at(at);
        if let Some(range) = self.line_range(pos.line) {
            self.selection = Selection::new(range.start, range.end);
        }
    }

    /// Potongan seleksi per baris untuk renderer. Seleksi kosong
    /// menghasilkan vec kosong (gambar caret dari [`Self::caret_position`]).
    #[must_use]
    pub fn selection_spans(&self) -> Vec<SelectionSpan> {
        let selection = self.selection.range();
        if selection.is_empty() {
            return Vec::new();
        }
        let mut spans = Vec::new();
        for (line, range) in self.line_ranges().iter().enumerate() {
            let start = selection.start.max(range.start);
            let end = selection.end.min(range.end);
            let includes_newline = selection.start <= range.end && selection.end > range.end;
            if start < end || includes_newline {
                spans.push(SelectionSpan {
                    line,
                    range: start..end,
                    start_column: start - range.start,
                    end_column: end - range.start,
                    includes_newline,
                });
            }
        }
        spans
    }

    /// Potongan seleksi pada satu baris saja, bila baris itu terpilih.
    #[must_use]
    pub fn line_selection_span(&self, line: usize) -> Option<SelectionSpan> {
        self.selection_spans()
            .into_iter()
            .find(|span| span.line == line)
    }

    /// Indeks karakter terdekat dari offset x `x_px` relatif terhadap
    /// tepi kiri area teks, untuk huruf selebar tetap `char_width`
    /// (monospace). `scroll_offset` adalah offset scroll horizontal
    /// yang sedang diterapkan renderer. Klik di tengah kanan sebuah
    /// karakter menempatkan caret sesudah karakter itu.
    #[must_use]
    pub fn index_at_x(&self, x_px: f32, char_width: f32, scroll_offset: f32) -> usize {
        if char_width <= 0.0 || x_px.is_nan() {
            return 0;
        }
        let column = ((x_px + scroll_offset.max(0.0)) / char_width).round();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let column = if column <= 0.0 { 0 } else { column as usize };
        column.min(self.char_len())
    }

    /// Seperti [`Self::index_at_x`] tetapi untuk huruf proporsional:
    /// `widths[i]` adalah lebar karakter ke-`i` pada baris yang diklik,
    /// dan caret jatuh di batas karakter terdekat.
    #[must_use]
    pub fn index_at_x_with_widths(&self, x_px: f32, widths: &[f32], scroll_offset: f32) -> usize {
        let target = x_px + scroll_offset.max(0.0);
        if target.is_nan() || target <= 0.0 {
            return 0;
        }
        let mut edge = 0.0;
        for (i, width) in widths.iter().enumerate() {
            let width = width.max(0.0);
            if target < edge + width / 2.0 {
                return i.min(self.char_len());
            }
            edge += width;
        }
        widths.len().min(self.char_len())
    }

    /// Offset x caret untuk indeks `index` pada huruf selebar tetap:
    /// kolom di dalam barisnya dikali `char_width`.
    #[must_use]
    pub fn x_for_index(&self, index: usize, char_width: f32) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let column = self.position_at(index).column as f32;
        column * char_width.max(0.0)
    }

    /// Indeks karakter dari titik klik `(x_px, y_px)` relatif terhadap
    /// tepi kiri-atas area teks (di luar gutter nomor baris), untuk
    /// editor multi-baris berhuruf selebar tetap.
    #[must_use]
    pub fn index_at_point(
        &self,
        x_px: f32,
        y_px: f32,
        char_width: f32,
        line_height: f32,
        scroll_x: f32,
        scroll_y: f32,
    ) -> usize {
        if char_width <= 0.0 || line_height <= 0.0 || x_px.is_nan() || y_px.is_nan() {
            return 0;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let line = (((y_px + scroll_y.max(0.0)) / line_height).floor().max(0.0)) as usize;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let column = (((x_px + scroll_x.max(0.0)) / char_width).round().max(0.0)) as usize;
        self.index_at_line_column(line, column)
    }

    /// Klik satu baris: letakkan caret di posisi x klik. `extend`
    /// (Shift+klik) mempertahankan jangkar seleksi. Mengembalikan
    /// seleksi baru agar host bisa menyimpannya.
    pub fn click_at_x(
        &mut self,
        x_px: f32,
        char_width: f32,
        scroll_offset: f32,
        extend: bool,
    ) -> Selection {
        let at = self.index_at_x(x_px, char_width, scroll_offset);
        self.set_caret(at, extend);
        self.selection
    }

    /// Seret mouse satu baris: perpanjang seleksi dari jangkar klik awal
    /// ke posisi x saat ini.
    pub fn drag_to_x(&mut self, x_px: f32, char_width: f32, scroll_offset: f32) -> Selection {
        self.click_at_x(x_px, char_width, scroll_offset, true)
    }

    /// Klik multi-baris: letakkan caret di titik klik.
    #[allow(clippy::too_many_arguments)]
    pub fn click_at_point(
        &mut self,
        x_px: f32,
        y_px: f32,
        char_width: f32,
        line_height: f32,
        scroll_x: f32,
        scroll_y: f32,
        extend: bool,
    ) -> Selection {
        let at = self.index_at_point(x_px, y_px, char_width, line_height, scroll_x, scroll_y);
        self.set_caret(at, extend);
        self.selection
    }

    /// Seret mouse multi-baris: perpanjang seleksi ke titik saat ini.
    #[allow(clippy::too_many_arguments)]
    pub fn drag_to_point(
        &mut self,
        x_px: f32,
        y_px: f32,
        char_width: f32,
        line_height: f32,
        scroll_x: f32,
        scroll_y: f32,
    ) -> Selection {
        self.click_at_point(
            x_px,
            y_px,
            char_width,
            line_height,
            scroll_x,
            scroll_y,
            true,
        )
    }

    /// Offset scroll horizontal saat ini dalam px (selalu >= 0).
    /// Renderer menggeser teks sejauh ini ke kiri; host memperbaruinya
    /// lewat [`Self::ensure_caret_visible`] sesudah caret bergerak.
    #[must_use]
    pub fn horizontal_scroll_offset(&self) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let offset = self.horizontal_scroll_offset_px as f32;
        offset.max(0.0)
    }

    /// Atur offset scroll horizontal (dibulatkan ke px, dijepit >= 0).
    pub fn set_horizontal_scroll_offset(&mut self, offset: f32) {
        #[allow(clippy::cast_possible_truncation)]
        let px = if offset.is_nan() {
            0
        } else {
            offset.round() as i32
        };
        self.horizontal_scroll_offset_px = px.max(0);
    }

    /// Lebar konten baris terpanjang pada huruf selebar tetap.
    #[must_use]
    pub fn content_width(&self, char_width: f32) -> f32 {
        let longest = self.line_ranges().iter().map(Range::len).max().unwrap_or(0);
        #[allow(clippy::cast_precision_loss)]
        let width = longest as f32 * char_width.max(0.0);
        width
    }

    /// Geser scroll horizontal sejauh `delta` px, dijepit agar konten
    /// tidak bergeser melewati tepi viewport.
    pub fn scroll_horizontally_by(&mut self, delta: f32, viewport_width: f32, char_width: f32) {
        let next = clamp_scroll_offset(
            self.horizontal_scroll_offset() + delta,
            self.content_width(char_width),
            viewport_width,
        );
        self.set_horizontal_scroll_offset(next);
    }

    /// Sesuaikan offset scroll horizontal seminimal mungkin agar caret
    /// terlihat di viewport selebar `viewport_width`. Mengembalikan
    /// offset baru; panggil sesudah ketik/panah/klik pada field panjang.
    pub fn ensure_caret_visible(
        &mut self,
        viewport_width: f32,
        char_width: f32,
        padding: f32,
    ) -> f32 {
        let caret_x = self.x_for_index(self.selection.head, char_width);
        let next = scroll_offset_to_reveal(
            self.horizontal_scroll_offset(),
            caret_x,
            viewport_width,
            padding,
        );
        let next = clamp_scroll_offset(
            next,
            self.content_width(char_width) + padding.max(0.0),
            viewport_width,
        );
        self.set_horizontal_scroll_offset(next);
        self.horizontal_scroll_offset()
    }
}

/// Satu potongan hasil tokenizer variabel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    /// Teks biasa di luar `{{...}}`.
    Plain(String),
    /// Variabel `{{nama}}` lengkap dengan teks mentahnya.
    Variable {
        /// Nama variabel tanpa kurung dan tanpa spasi tepi.
        name: String,
        /// Teks persis seperti tertulis, mis. `{{ baseUrl }}`.
        raw: String,
        /// Benar bila nama dikenal resolver (variabel ter-resolve).
        resolved: bool,
    },
}

impl Segment {
    /// Teks yang digambar untuk potongan ini.
    pub fn text(&self) -> &str {
        match self {
            Self::Plain(text) => text,
            Self::Variable { raw, .. } => raw,
        }
    }

    /// Benar bila potongan ini variabel.
    pub fn is_variable(&self) -> bool {
        matches!(self, Self::Variable { .. })
    }
}

/// Pecah `text` menjadi potongan teks biasa dan variabel `{{nama}}`.
///
/// Aturan: nama boleh diapit spasi (`{{ baseUrl }}`), nama kosong
/// (`{{}}`, `{{ }}`) dan kurung yang tidak tertutup dianggap teks biasa,
/// dan penutup pertama `}}` mengakhiri variabel. `is_resolved` menentukan
/// variabel mana yang dikenal (amber) dan mana yang tidak (merah muda).
pub fn tokenize_variables(text: &str, is_resolved: impl Fn(&str) -> bool) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find("{{") {
        let after_open = &rest[open + 2..];
        let Some(close) = after_open.find("}}") else {
            break;
        };
        let name = after_open[..close].trim();
        if name.is_empty() || name.contains("{{") {
            let cut = open + 2;
            push_plain(&mut segments, &rest[..cut]);
            rest = &rest[cut..];
            continue;
        }
        push_plain(&mut segments, &rest[..open]);
        let raw_end = open + 2 + close + 2;
        segments.push(Segment::Variable {
            name: name.to_string(),
            raw: rest[open..raw_end].to_string(),
            resolved: is_resolved(name),
        });
        rest = &rest[raw_end..];
    }
    push_plain(&mut segments, rest);
    segments
}

/// Bentuk praktis [`tokenize_variables`] dengan himpunan nama yang dikenal.
pub fn tokenize_with_known<S: std::hash::BuildHasher>(
    text: &str,
    known: &HashSet<String, S>,
) -> Vec<Segment> {
    tokenize_variables(text, |name| known.contains(name))
}

fn push_plain(segments: &mut Vec<Segment>, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(Segment::Plain(last)) = segments.last_mut() {
        last.push_str(text);
    } else {
        segments.push(Segment::Plain(text.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(names: &[&str]) -> HashSet<String> {
        names.iter().map(|n| (*n).to_string()).collect()
    }

    #[test]
    fn seleksi_rentang_terurut_dan_panjang() {
        let mundur = Selection::new(8, 3);
        assert_eq!(mundur.range(), 3..8);
        assert_eq!(mundur.len(), 5);
        assert!(!mundur.is_empty());
        assert!(Selection::caret(4).is_empty());
    }

    #[test]
    fn seleksi_extend_mempertahankan_jangkar() {
        let mut s = Selection::caret(2);
        s.move_to(6, true);
        assert_eq!(s, Selection::new(2, 6));
        s.move_to(1, false);
        assert_eq!(s, Selection::caret(1));
        s.clamp(0);
        assert_eq!(s, Selection::caret(0));
    }

    #[test]
    fn sisip_menggantikan_seleksi() {
        let mut m = TextFieldModel::with_value("halo dunia");
        m.set_caret(5, false);
        m.set_caret(10, true);
        assert_eq!(m.selected_text(), "dunia");
        m.insert("sawit");
        assert_eq!(m.value(), "halo sawit");
        assert_eq!(m.selection(), Selection::caret(10));
    }

    #[test]
    fn backspace_dan_delete_di_batas() {
        let mut m = TextFieldModel::with_value("ab");
        assert!(m.backspace());
        assert_eq!(m.value(), "a");
        m.move_home(false);
        assert!(!m.backspace());
        assert!(m.delete());
        assert_eq!(m.value(), "");
        assert!(!m.delete());
    }

    #[test]
    fn panah_menciutkan_seleksi_ke_ujung() {
        let mut m = TextFieldModel::with_value("abcdef");
        m.select_all();
        m.move_left(false);
        assert_eq!(m.selection(), Selection::caret(0));
        m.select_all();
        m.move_right(false);
        assert_eq!(m.selection(), Selection::caret(6));
    }

    #[test]
    fn panah_extend_dan_home_end() {
        let mut m = TextFieldModel::with_value("abcdef");
        m.move_home(false);
        m.move_right(true);
        m.move_right(true);
        assert_eq!(m.selected_text(), "ab");
        m.move_end(true);
        assert_eq!(m.selected_text(), "abcdef");
        m.move_home(false);
        assert_eq!(m.selection(), Selection::caret(0));
    }

    #[test]
    fn unicode_aman_per_karakter() {
        let mut m = TextFieldModel::with_value("a🌴b");
        assert_eq!(m.char_len(), 3);
        m.set_caret(2, false);
        assert!(m.backspace());
        assert_eq!(m.value(), "ab");
        m.insert("é");
        assert_eq!(m.value(), "aéb");
    }

    #[test]
    fn tokenizer_variabel_ter_resolve_dan_tidak() {
        let segs = tokenize_with_known(
            "{{baseUrl}}/users/{{id}}?token={{hilang}}",
            &known(&["baseUrl", "id"]),
        );
        assert_eq!(
            segs,
            vec![
                Segment::Variable {
                    name: "baseUrl".into(),
                    raw: "{{baseUrl}}".into(),
                    resolved: true,
                },
                Segment::Plain("/users/".into()),
                Segment::Variable {
                    name: "id".into(),
                    raw: "{{id}}".into(),
                    resolved: true,
                },
                Segment::Plain("?token=".into()),
                Segment::Variable {
                    name: "hilang".into(),
                    raw: "{{hilang}}".into(),
                    resolved: false,
                },
            ]
        );
    }

    #[test]
    fn tokenizer_spasi_tepi_dan_teks_biasa() {
        let segs = tokenize_with_known("Bearer {{ token }}", &known(&["token"]));
        assert_eq!(segs[0], Segment::Plain("Bearer ".into()));
        assert_eq!(
            segs[1],
            Segment::Variable {
                name: "token".into(),
                raw: "{{ token }}".into(),
                resolved: true,
            }
        );
        assert_eq!(
            tokenize_with_known("tanpa variabel", &known(&[])),
            vec![Segment::Plain("tanpa variabel".into())]
        );
        assert_eq!(tokenize_with_known("", &known(&[])), [] as [Segment; 0]);
    }

    #[test]
    fn tokenizer_kurung_rusak_jadi_teks_biasa() {
        for rusak in ["{{belum_tutup", "{{}}", "{{ }}", "}} saja {{"] {
            let segs = tokenize_with_known(rusak, &known(&["belum_tutup"]));
            assert_eq!(segs, vec![Segment::Plain(rusak.into())], "{rusak}");
        }
    }

    #[test]
    fn tokenizer_bersebelahan_dan_gabung_ulang() {
        let text = "{{a}}{{b}} ekor {{a}}";
        let segs = tokenize_with_known(text, &known(&["a"]));
        assert_eq!(segs.len(), 4);
        let gabung: String = segs.iter().map(Segment::text).collect();
        assert_eq!(gabung, text);
        assert!(segs[0].is_variable());
        assert!(!segs[2].is_variable());
    }

    #[test]
    fn baris_crlf_dan_baris_kosong_terakhir() {
        let m = TextFieldModel::with_value("satu\r\ndua\rtiga\n");
        assert_eq!(m.line_ranges(), vec![0..4, 6..9, 10..14, 15..15]);
        assert_eq!(m.line_count(), 4);
        assert_eq!(m.line_text(1).as_deref(), Some("dua"));
        assert_eq!(m.line_text(9), None);
        assert_eq!(TextFieldModel::new().line_ranges(), vec![0..0]);
    }

    #[test]
    fn posisi_caret_baris_kolom_dan_panah_vertikal() {
        let mut m = TextFieldModel::with_value("abcdef\ngh\nijkl");
        m.set_caret(4, false);
        assert_eq!(
            m.caret_position(),
            CaretPosition {
                index: 4,
                line: 0,
                column: 4
            }
        );
        m.move_down(false);
        assert_eq!(m.caret_position().line, 1);
        assert_eq!(m.caret_position().column, 2);
        m.move_down(false);
        assert_eq!(m.caret_position().column, 2);
        m.move_up(true);
        assert_eq!(m.selection().anchor, 12);
        m.move_line_end(false);
        assert_eq!(m.selected_text(), "");
        assert_eq!(m.caret_position().column, 2);
        m.move_line_start(false);
        assert_eq!(m.caret_position().index, 7);
    }

    #[test]
    fn klik_dan_drag_satu_baris() {
        let mut m = TextFieldModel::with_value("0123456789");
        // char_width 10: klik x=24 -> kolom 2, x=26 -> kolom 3.
        assert_eq!(m.index_at_x(24.0, 10.0, 0.0), 2);
        assert_eq!(m.index_at_x(26.0, 10.0, 0.0), 3);
        // Dengan scroll 30px, x yang sama berarti 3 karakter lebih jauh.
        assert_eq!(m.index_at_x(24.0, 10.0, 30.0), 5);
        m.click_at_x(21.0, 10.0, 0.0, false);
        assert_eq!(m.selection(), Selection::caret(2));
        m.drag_to_x(55.0, 10.0, 0.0);
        assert_eq!(m.selected_text(), "2345");
        m.click_at_x(999.0, 10.0, 0.0, false);
        assert_eq!(m.selection(), Selection::caret(10));
    }

    #[test]
    fn klik_titik_multi_baris_dan_drag() {
        let mut m = TextFieldModel::with_value("abcdef\nghij\nkl");
        // Baris 1 (y 20..40), kolom 3 (x 25..35 pada char_width 10).
        assert_eq!(m.index_at_point(31.0, 25.0, 10.0, 20.0, 0.0, 0.0), 10);
        m.click_at_point(2.0, 2.0, 10.0, 20.0, 0.0, 0.0, false);
        m.drag_to_point(14.0, 45.0, 10.0, 20.0, 0.0, 0.0);
        assert_eq!(m.selected_text(), "abcdef\nghij\nk");
    }

    #[test]
    fn klik_proporsional_pakai_lebar_karakter() {
        let m = TextFieldModel::with_value("abcd");
        let widths = [10.0, 4.0, 10.0, 4.0];
        assert_eq!(m.index_at_x_with_widths(4.0, &widths, 0.0), 0);
        assert_eq!(m.index_at_x_with_widths(6.0, &widths, 0.0), 1);
        assert_eq!(m.index_at_x_with_widths(13.0, &widths, 0.0), 2);
        assert_eq!(m.index_at_x_with_widths(99.0, &widths, 0.0), 4);
    }

    #[test]
    fn span_seleksi_per_baris_termasuk_newline() {
        let mut m = TextFieldModel::with_value("abcdef\nghij\nkl");
        assert_eq!(m.selection_spans(), [] as [SelectionSpan; 0]);
        m.set_selection(Selection::new(4, 13));
        let spans = m.selection_spans();
        assert_eq!(spans.len(), 3);
        assert_eq!(spans[0].range, 4..6);
        assert!(spans[0].includes_newline);
        assert_eq!(spans[1].range, 7..11);
        assert_eq!((spans[1].start_column, spans[1].end_column), (0, 4));
        assert_eq!(spans[2].range, 12..13);
        assert!(!spans[2].includes_newline);
        assert_eq!(m.line_selection_span(1), Some(spans[1].clone()));
        assert_eq!(m.line_selection_span(9), None);
    }

    #[test]
    fn pilih_kata_dan_baris() {
        let mut m = TextFieldModel::with_value("halo dunia_sawit {{baseUrl}}");
        m.select_word_at(7);
        assert_eq!(m.selected_text(), "dunia_sawit");
        m.select_word_at(4);
        assert_eq!(m.selection(), Selection::caret(4));
        let mut m = TextFieldModel::with_value("satu\ndua tiga\nempat");
        m.select_line_at(7);
        assert_eq!(m.selected_text(), "dua tiga");
    }

    #[test]
    fn scroll_horizontal_mengikuti_caret() {
        let mut m = TextFieldModel::with_value("0123456789".repeat(4));
        m.move_home(false);
        assert_eq!(m.ensure_caret_visible(100.0, 10.0, 10.0), 0.0);
        m.move_end(false);
        // Caret x=400, viewport 100, padding 10 -> offset 310.
        assert_eq!(m.ensure_caret_visible(100.0, 10.0, 10.0), 310.0);
        assert_eq!(m.horizontal_scroll_offset(), 310.0);
        m.move_home(false);
        assert_eq!(m.ensure_caret_visible(100.0, 10.0, 10.0), 0.0);
        m.scroll_horizontally_by(9999.0, 100.0, 10.0);
        assert_eq!(m.horizontal_scroll_offset(), 300.0);
        m.set_horizontal_scroll_offset(-5.0);
        assert_eq!(m.horizontal_scroll_offset(), 0.0);
        assert_eq!(clamp_scroll_offset(50.0, 80.0, 100.0), 0.0);
    }

    #[test]
    fn salin_dan_potong() {
        let mut m = TextFieldModel::with_value("halo dunia");
        m.set_selection(Selection::new(5, 10));
        assert_eq!(m.copy(), "dunia");
        assert_eq!(m.cut(), "dunia");
        assert_eq!(m.value(), "halo ");
    }
}
