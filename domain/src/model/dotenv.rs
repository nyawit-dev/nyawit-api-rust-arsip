//! Model file `.env` untuk editor GUI (putaran poles A): parse
//! mempertahankan komentar/baris kosong saat round-trip, edit
//! per baris `KUNCI=nilai`, validasi nama variabel.

/// Satu baris file `.env`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DotEnvLine {
    /// Baris kosong.
    Blank,
    /// Komentar `# ...` (teks sesudah `#`).
    Comment(String),
    /// `KUNCI=nilai` (nilai sudah tanpa quote).
    Entry { key: String, value: String },
    /// Baris tidak dikenal, dipertahankan apa adanya.
    Raw(String),
}

/// Dokumen `.env` ter-parse.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DotEnvDocument {
    pub lines: Vec<DotEnvLine>,
}

impl DotEnvDocument {
    pub fn parse(text: &str) -> Self {
        Self {
            lines: text.lines().map(parse_line).collect(),
        }
    }

    /// Serialisasi kembali; nilai yang butuh quote dibungkus
    /// quote ganda dengan escape.
    pub fn render(&self) -> String {
        let mut out = String::new();
        for line in &self.lines {
            match line {
                DotEnvLine::Blank => {}
                DotEnvLine::Comment(text) => {
                    out.push('#');
                    out.push_str(text);
                }
                DotEnvLine::Entry { key, value } => {
                    out.push_str(key);
                    out.push('=');
                    out.push_str(&quote_value(value));
                }
                DotEnvLine::Raw(text) => out.push_str(text),
            }
            out.push('\n');
        }
        out
    }

    /// Pasangan kunci/nilai efektif (duplikat: terakhir menang,
    /// urutan kemunculan pertama dipertahankan).
    pub fn entries(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for line in &self.lines {
            if let DotEnvLine::Entry { key, value } = line {
                if let Some(existing) = out.iter_mut().find(|(k, _)| k == key) {
                    existing.1.clone_from(value);
                } else {
                    out.push((key.clone(), value.clone()));
                }
            }
        }
        out
    }

    /// Set/tambah variabel; komentar dan baris lain utuh.
    pub fn set(&mut self, key: &str, value: &str) {
        for line in &mut self.lines {
            if let DotEnvLine::Entry {
                key: existing,
                value: existing_value,
            } = line
            {
                if existing == key {
                    *existing_value = value.to_string();
                    return;
                }
            }
        }
        self.lines.push(DotEnvLine::Entry {
            key: key.to_string(),
            value: value.to_string(),
        });
    }

    /// Hapus variabel (semua kemunculan).
    pub fn remove(&mut self, key: &str) {
        self.lines.retain(
            |line| !matches!(line, DotEnvLine::Entry { key: existing, .. } if existing == key),
        );
    }

    /// Masalah validasi: nama tidak valid / duplikat.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut seen: Vec<&str> = Vec::new();
        for line in &self.lines {
            if let DotEnvLine::Entry { key, .. } = line {
                if !valid_key(key) {
                    problems.push(format!("nama variabel tidak valid: {key}"));
                }
                if seen.contains(&key.as_str()) {
                    problems.push(format!("variabel duplikat: {key} (terakhir menang)"));
                } else {
                    seen.push(key);
                }
            }
        }
        problems
    }
}

/// Nama variabel `.env` yang sah: `[A-Za-z_][A-Za-z0-9_]*`.
pub fn valid_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn parse_line(line: &str) -> DotEnvLine {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return DotEnvLine::Blank;
    }
    if let Some(comment) = trimmed.strip_prefix('#') {
        return DotEnvLine::Comment(comment.to_string());
    }
    let body = trimmed.strip_prefix("export ").unwrap_or(trimmed);
    match body.split_once('=') {
        Some((key, value)) if valid_key(key.trim()) => DotEnvLine::Entry {
            key: key.trim().to_string(),
            value: unquote_value(value.trim()),
        },
        _ => DotEnvLine::Raw(line.to_string()),
    }
}

fn unquote_value(value: &str) -> String {
    if value.len() >= 2 {
        let bytes = value.as_bytes();
        if (bytes[0] == b'"' && bytes[value.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[value.len() - 1] == b'\'')
        {
            let inner = &value[1..value.len() - 1];
            if bytes[0] == b'"' {
                return inner
                    .replace("\\n", "\n")
                    .replace("\\\"", "\"")
                    .replace("\\\\", "\\");
            }
            return inner.to_string();
        }
    }
    // Komentar ekor tanpa quote: `KUNCI=nilai # komentar`.
    match value.split_once(" #") {
        Some((head, _)) => head.trim_end().to_string(),
        None => value.to_string(),
    }
}

fn quote_value(value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    let needs_quote = value
        .chars()
        .any(|ch| ch.is_whitespace() || matches!(ch, '#' | '"' | '\'' | '\\'));
    if needs_quote {
        format!(
            "\"{}\"",
            value
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
        )
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_dan_edit() {
        let text = "# rahasia lokal\nAPI_URL=http://localhost:3000\nexport TOKEN=\"a b\"\n\nRUSAK TANPA SAMA\n";
        let mut doc = DotEnvDocument::parse(text);
        assert_eq!(
            doc.entries(),
            vec![
                ("API_URL".to_string(), "http://localhost:3000".to_string()),
                ("TOKEN".to_string(), "a b".to_string()),
            ]
        );
        doc.set("TOKEN", "baru");
        doc.set("BARU", "x y");
        doc.remove("API_URL");
        let rendered = doc.render();
        assert!(rendered.contains("# rahasia lokal"));
        assert!(rendered.contains("TOKEN=baru"));
        assert!(rendered.contains("BARU=\"x y\""));
        assert!(rendered.contains("RUSAK TANPA SAMA"));
        assert!(!rendered.contains("API_URL"));
        assert_eq!(doc.problems(), Vec::<String>::new());
    }

    #[test]
    fn duplikat_dan_validasi() {
        let doc = DotEnvDocument::parse("A=1\nA=2\n");
        assert_eq!(doc.entries(), vec![("A".to_string(), "2".to_string())]);
        assert_eq!(doc.problems().len(), 1);
        assert!(valid_key("_A1"));
        assert!(!valid_key("1A"));
        assert!(!valid_key("A-B"));
    }
}
