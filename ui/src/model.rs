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

/// Model field teks satu baris: nilai plus seleksi/caret.
/// Komponen `TextField` hanya menggambar model ini; penyuntingan
/// (ketik, hapus, panah, Home/End, pilih semua) hidup di sini.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextFieldModel {
    value: String,
    selection: Selection,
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
}
