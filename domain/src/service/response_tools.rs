//! Alat panel response + editor: hex dump, base64, pencarian
//! body, preview HTML sebagai teks, render Markdown sederhana,
//! prettify XML, dan bulk-edit tabel header/params. Murni.

use std::fmt::Write as _;

use crate::models::{Header, KeyValue};

/// Batas baris render panel response (catatan ditampilkan GUI).
pub const RENDER_LINE_CAP: usize = 2000;

/// Hex dump gaya `xxd`: offset, 16 byte hex, kolom ASCII.
pub fn hex_dump(bytes: &[u8], cap_bytes: usize) -> String {
    let shown = &bytes[..bytes.len().min(cap_bytes)];
    let mut out = String::new();
    for (index, chunk) in shown.chunks(16).enumerate() {
        let _ = write!(out, "{:08x}  ", index * 16);
        for i in 0..16 {
            match chunk.get(i) {
                Some(byte) => {
                    let _ = write!(out, "{byte:02x} ");
                }
                None => out.push_str("   "),
            }
            if i == 7 {
                out.push(' ');
            }
        }
        out.push_str(" |");
        for byte in chunk {
            out.push(if byte.is_ascii_graphic() || *byte == b' ' {
                *byte as char
            } else {
                '.'
            });
        }
        out.push_str("|\n");
    }
    if bytes.len() > cap_bytes {
        let _ = writeln!(
            out,
            "… ({} byte lagi tidak ditampilkan, batas render {cap_bytes} byte)",
            bytes.len() - cap_bytes
        );
    }
    out
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Decode base64 (standar + url-safe, whitespace diabaikan,
/// padding opsional).
pub fn base64_decode(text: &str) -> Result<Vec<u8>, String> {
    let mut values: Vec<u8> = Vec::new();
    for ch in text.chars() {
        if ch.is_whitespace() || ch == '=' {
            continue;
        }
        let value = match ch {
            'A'..='Z' => ch as u8 - b'A',
            'a'..='z' => ch as u8 - b'a' + 26,
            '0'..='9' => ch as u8 - b'0' + 52,
            '+' | '-' => 62,
            '/' | '_' => 63,
            other => return Err(format!("karakter base64 tidak valid: {other}")),
        };
        values.push(value);
    }
    if values.len() % 4 == 1 {
        return Err("panjang base64 tidak valid".to_string());
    }
    let mut out = Vec::new();
    for chunk in values.chunks(4) {
        let mut n: u32 = 0;
        for i in 0..4 {
            n = (n << 6) | u32::from(*chunk.get(i).unwrap_or(&0));
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Ok(out)
}

/// Tampilan decode base64 untuk panel: teks bila UTF-8, selain
/// itu hex dump.
pub fn base64_preview(text: &str) -> String {
    match base64_decode(text.trim()) {
        Ok(bytes) => match String::from_utf8(bytes.clone()) {
            Ok(decoded) => decoded,
            Err(_) => format!(
                "(hasil decode {} byte biner)\n{}",
                bytes.len(),
                hex_dump(&bytes, 4096)
            ),
        },
        Err(error) => format!("(bukan base64 valid: {error})"),
    }
}

/// Cari di body: (nomor baris 1-based, isi baris) yang mengandung
/// query (case-insensitive). Query kosong = tidak ada hasil.
pub fn search_body(body: &str, query: &str) -> Vec<(usize, String)> {
    let query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    body.lines()
        .enumerate()
        .filter(|(_, line)| line.to_ascii_lowercase().contains(&query))
        .map(|(index, line)| (index + 1, line.to_string()))
        .collect()
}

/// Jumlah kemunculan query di body (case-insensitive).
pub fn count_occurrences(body: &str, query: &str) -> usize {
    let query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return 0;
    }
    body.to_ascii_lowercase().matches(&query).count()
}

/// Preview HTML sebagai teks terbaca: buang script/style/tag,
/// decode entity umum, rapikan baris kosong. (GPUI tanpa webview;
/// ini preview teks, bukan render browser.)
pub fn html_to_text(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    loop {
        let lower = rest.to_ascii_lowercase();
        let skip = ["<script", "<style"]
            .iter()
            .filter_map(|tag| {
                lower.find(tag).map(|start| {
                    let close = format!("</{}>", &tag[1..]);
                    let end = lower[start..]
                        .find(&close)
                        .map_or(rest.len(), |offset| start + offset + close.len());
                    (start, end)
                })
            })
            .min_by_key(|(start, _)| *start);
        if let Some((start, end)) = skip {
            out.push_str(&strip_tags(&rest[..start]));
            rest = &rest[end.min(rest.len())..];
        } else {
            out.push_str(&strip_tags(rest));
            break;
        }
    }
    let decoded = decode_entities(&out);
    let mut lines: Vec<String> = Vec::new();
    for line in decoded.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines.join("\n")
}

fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut tag = String::new();
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' => {
                in_tag = false;
                let name = tag
                    .trim_start_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(
                    name.as_str(),
                    "p" | "div"
                        | "br"
                        | "li"
                        | "tr"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "section"
                        | "article"
                        | "header"
                        | "footer"
                ) {
                    out.push('\n');
                } else {
                    out.push(' ');
                }
            }
            _ if in_tag => tag.push(ch),
            _ => out.push(ch),
        }
    }
    out
}

fn decode_entities(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Blok Markdown sederhana untuk render docs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MdBlock {
    Heading(u8, String),
    Paragraph(String),
    ListItem(String),
    Code(String),
    Quote(String),
}

/// Parse Markdown subset: heading `#`, paragraf, list `-`/`*`,
/// fence kode, quote `>`, penanda bold/code inline dibuang
/// penandanya. Cukup untuk docs request/folder/collection.
pub fn markdown_blocks(markdown: &str) -> Vec<MdBlock> {
    let mut blocks = Vec::new();
    let mut code: Option<Vec<String>> = None;
    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            match code.take() {
                Some(lines) => blocks.push(MdBlock::Code(lines.join("\n"))),
                None => code = Some(Vec::new()),
            }
            continue;
        }
        if let Some(lines) = &mut code {
            lines.push(line.to_string());
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            blocks.push(MdBlock::Heading(1, inline(rest)));
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            blocks.push(MdBlock::Heading(2, inline(rest)));
        } else if let Some(rest) = trimmed.strip_prefix("### ") {
            blocks.push(MdBlock::Heading(3, inline(rest)));
        } else if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            blocks.push(MdBlock::ListItem(inline(rest)));
        } else if let Some(rest) = trimmed.strip_prefix("> ") {
            blocks.push(MdBlock::Quote(inline(rest)));
        } else {
            blocks.push(MdBlock::Paragraph(inline(trimmed)));
        }
    }
    if let Some(lines) = code {
        blocks.push(MdBlock::Code(lines.join("\n")));
    }
    blocks
}

fn inline(text: &str) -> String {
    text.replace("**", "").replace('`', "")
}

/// Prettify XML: indentasi per elemen. Teks di antara tag yang
/// bukan whitespace dipertahankan sebaris dengan tag-nya.
pub fn prettify_xml(xml: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut depth = 0usize;
    let mut rest = xml.trim();
    while !rest.is_empty() {
        if let Some(stripped) = rest.strip_prefix('<') {
            let Some(end) = stripped.find('>') else {
                break;
            };
            let tag = &stripped[..end];
            rest = stripped[end + 1..].trim_start();
            if tag.starts_with('/') {
                depth = depth.saturating_sub(1);
                out.push(format!("{}<{tag}>", "  ".repeat(depth)));
            } else if tag.ends_with('/') || tag.starts_with('?') || tag.starts_with('!') {
                out.push(format!("{}<{tag}>", "  ".repeat(depth)));
            } else {
                // <a>teks</a> sebaris bila isi teks pendek tanpa tag.
                if let Some(close) = rest.find("</") {
                    let text = &rest[..close];
                    if !text.contains('<') && text.trim().len() <= 80 {
                        let after = &rest[close..];
                        if let Some(end) = after.find('>') {
                            out.push(format!(
                                "{}<{tag}>{}{}",
                                "  ".repeat(depth),
                                text.trim(),
                                &after[..=end]
                            ));
                            rest = after[end + 1..].trim_start();
                            continue;
                        }
                    }
                }
                out.push(format!("{}<{tag}>", "  ".repeat(depth)));
                depth += 1;
            }
        } else {
            let end = rest.find('<').unwrap_or(rest.len());
            let text = rest[..end].trim();
            if !text.is_empty() {
                out.push(format!("{}{text}", "  ".repeat(depth)));
            }
            rest = &rest[end..];
        }
    }
    if out.is_empty() {
        xml.to_string()
    } else {
        out.join("\n")
    }
}

/// Bulk-edit: header <-> teks `Nama: nilai` (`#` = nonaktif,
/// dipertahankan di teks editor, tidak dikirim).
pub fn headers_to_bulk(headers: &[Header]) -> String {
    headers
        .iter()
        .map(|header| format!("{}: {}", header.name, header.value))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn headers_from_bulk(text: &str) -> Vec<Header> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (name, value) = line.split_once(':')?;
            let name = name.trim();
            if name.is_empty() {
                return None;
            }
            Some(Header::new(name, value.trim()))
        })
        .collect()
}

/// Bulk-edit params <-> teks `kunci=nilai` (`#` = nonaktif).
pub fn params_to_bulk(params: &[KeyValue]) -> String {
    params
        .iter()
        .map(|param| {
            if param.enabled {
                format!("{}={}", param.key, param.value)
            } else {
                format!("# {}={}", param.key, param.value)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Pilihan data-type body raw (selector editor).
pub const DATA_TYPES: [&str; 8] = [
    "text/plain",
    "application/json",
    "text/xml",
    "text/html",
    "text/csv",
    "application/x-www-form-urlencoded",
    "application/sparql-query",
    "application/octet-stream",
];

/// Tebak data-type dari isi teks body.
pub fn infer_data_type(text: &str) -> &'static str {
    let trimmed = text.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        "application/json"
    } else if trimmed.starts_with("<?xml") || trimmed.starts_with('<') && trimmed.contains('>') {
        if trimmed.to_ascii_lowercase().contains("<html") {
            "text/html"
        } else {
            "text/xml"
        }
    } else if trimmed
        .lines()
        .next()
        .is_some_and(|line| line.matches(',').count() >= 2)
    {
        "text/csv"
    } else {
        "text/plain"
    }
}

/// Entri timeline per tab (kirim/response/error/runner).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TimelineEntry {
    pub label: String,
    #[serde(default)]
    pub detail: String,
    /// Offset ms sejak awal sesi tab (relatif, bukan jam dinding).
    #[serde(default)]
    pub at_ms: u128,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_dan_base64() {
        let dump = hex_dump(b"halo\x00\xff", 4096);
        assert!(dump.contains("68 61 6c 6f 00 ff"));
        assert!(dump.contains("|halo..|"));
        assert_eq!(base64_encode(b"halo"), "aGFsbw==");
        assert_eq!(base64_decode("aGFsbw==").expect("decode"), b"halo");
        assert_eq!(base64_decode("aGFsbw").expect("tanpa padding"), b"halo");
        assert_eq!(base64_preview("aGFsbw=="), "halo");
        assert!(base64_decode("!!!").is_err());
    }

    #[test]
    fn search_html_markdown() {
        let body = "satu\nDua dua\ntiga";
        assert_eq!(search_body(body, "dua"), vec![(2, "Dua dua".to_string())]);
        assert_eq!(count_occurrences(body, "dua"), 2);
        let text = html_to_text(
            "<html><head><style>x{}</style></head><body><h1>Judul &amp; isi</h1>\
             <p>Paragraf <b>tebal</b></p><script>alert(1)</script></body></html>",
        );
        assert!(text.contains("Judul & isi"));
        assert!(text.contains("Paragraf tebal"));
        assert!(!text.contains("alert"));
        let blocks = markdown_blocks("# Judul\n\n- satu\n- **dua**\n\n```\nkode\n```\n> kutip");
        assert_eq!(blocks[0], MdBlock::Heading(1, "Judul".to_string()));
        assert_eq!(blocks[2], MdBlock::ListItem("dua".to_string()));
        assert_eq!(blocks[3], MdBlock::Code("kode".to_string()));
    }

    #[test]
    fn prettify_xml_dan_bulk() {
        let pretty = prettify_xml("<a><b>1</b><c><d/></c></a>");
        assert_eq!(pretty, "<a>\n  <b>1</b>\n  <c>\n    <d/>\n  </c>\n</a>");
        let headers = headers_from_bulk("X-A: 1\n# X-Mati: 2\nAccept: application/json");
        assert_eq!(headers.len(), 2);
        assert_eq!(
            headers_to_bulk(&headers),
            "X-A: 1\nAccept: application/json"
        );
        assert_eq!(infer_data_type("{\"a\":1}"), "application/json");
        assert_eq!(infer_data_type("<html></html>"), "text/html");
    }
}
