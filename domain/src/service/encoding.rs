//! Encoding URL/form dan sinkronisasi query params dengan URL.
//! Murni: dipakai editor (tab Params), core, dan CLI.

use std::fmt::Write as _;

use crate::models::KeyValue;

/// Percent-encode komponen form (spasi menjadi `+`).
#[must_use]
pub fn form_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                let _ = write!(out, "{byte:02X}");
            }
        }
    }
    out
}

/// Percent-decode tunggal untuk seluruh workspace.
/// `plus_as_space` untuk form/query, bukan untuk path/userinfo.
#[must_use]
pub fn percent_decode(input: &str, plus_as_space: bool) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' if plus_as_space => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(value) = u8::from_str_radix(hex, 16) {
                    out.push(value);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Body `application/x-www-form-urlencoded` dari baris aktif.
#[must_use]
pub fn encode_form(rows: &[KeyValue]) -> String {
    rows.iter()
        .filter(|r| r.enabled && !r.key.is_empty())
        .map(|r| format!("{}={}", form_encode(&r.key), form_encode(&r.value)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Percent-encode komponen query sambil mempertahankan placeholder `{{...}}`
/// agar substitusi variabel tidak rusak menjadi `%7B%7B...%7D%7D`.
#[must_use]
pub fn form_encode_preserving_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("{{") {
        let before = &rest[..start];
        out.push_str(&form_encode(before));
        let after_open = &rest[start..];
        if let Some(end) = after_open.find("}}") {
            let token_end = end + 2;
            out.push_str(&after_open[..token_end]);
            rest = &after_open[token_end..];
        } else {
            out.push_str(&form_encode(after_open));
            rest = "";
            break;
        }
    }
    if !rest.is_empty() {
        out.push_str(&form_encode(rest));
    }
    out
}

/// Tambah satu query param ke URL (menangani `?`, `&`, dan fragment).
#[must_use]
pub fn append_query_param(url: &str, key: &str, value: &str) -> String {
    let (base, fragment) = match url.split_once('#') {
        Some((base, frag)) => (base, Some(frag)),
        None => (url, None),
    };
    let separator = if base.contains('?') {
        if base.ends_with('?') || base.ends_with('&') {
            ""
        } else {
            "&"
        }
    } else {
        "?"
    };
    let mut out = format!(
        "{base}{separator}{}={}",
        form_encode_preserving_vars(key),
        form_encode_preserving_vars(value)
    );
    if let Some(frag) = fragment {
        out.push('#');
        out.push_str(frag);
    }
    out
}

/// Pisahkan URL menjadi (tanpa query, params). Fragment dibuang dari
/// params tapi dipertahankan di base? Tidak: fragment tidak dikirim
/// ke server, jadi dibuang sekalian saat sinkronisasi.
#[must_use]
pub fn split_query(url: &str) -> (String, Vec<KeyValue>) {
    let without_fragment = url.split('#').next().unwrap_or(url);
    match without_fragment.split_once('?') {
        None => (without_fragment.to_string(), Vec::new()),
        Some((base, query)) => {
            let params = query
                .split('&')
                .filter(|pair| !pair.is_empty())
                .map(|pair| match pair.split_once('=') {
                    Some((k, v)) => KeyValue::new(form_decode(k), form_decode(v)),
                    None => KeyValue::new(form_decode(pair), ""),
                })
                .collect();
            (base.to_string(), params)
        }
    }
}

/// URL akhir dari base + params aktif (sinkronisasi tab Params).
/// Bila tidak ada params aktif, query yang sudah ada di URL
/// dipertahankan apa adanya (mis. `?req={{$randomUUID}}` hasil
/// substitusi scripting tidak boleh hilang).
#[must_use]
pub fn join_query(base: &str, params: &[KeyValue]) -> String {
    if !params.iter().any(|p| p.enabled && !p.key.is_empty()) {
        return base.to_string();
    }
    let (clean_base, _) = split_query(base);
    let mut url = clean_base;
    for param in params.iter().filter(|p| p.enabled && !p.key.is_empty()) {
        url = append_query_param(&url, &param.key, &param.value);
    }
    url
}

/// Body GraphQL: JSON `{query, variables}`; variables kosong/invalid
/// diperlakukan sebagai objek kosong agar request tetap terkirim.
#[must_use]
pub fn graphql_body(query: &str, variables: &str) -> String {
    let variables_value: serde_json::Value = if variables.trim().is_empty() {
        serde_json::json!({})
    } else {
        serde_json::from_str(variables).unwrap_or_else(|_| serde_json::json!({}))
    };
    serde_json::json!({ "query": query, "variables": variables_value }).to_string()
}

/// Parse baris `key=value` dari editor (params/form). Baris diawali
/// `#` dianggap nonaktif.
#[must_use]
pub fn parse_key_value_lines(text: &str) -> Vec<KeyValue> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let (enabled, line) = match line.trim_start().strip_prefix('#') {
                Some(rest) => (false, rest.trim_start()),
                None => (true, line.trim()),
            };
            let (key, value) = match line.split_once('=') {
                Some((k, v)) => (k.trim().to_string(), v.trim().to_string()),
                None => (line.to_string(), String::new()),
            };
            KeyValue {
                key,
                value,
                enabled,
            }
        })
        .collect()
}

/// Slug nama file: alfanumerik huruf kecil, sisanya `-`
/// (semantik nama file lama dipertahankan persis).
#[must_use]
pub fn slugify(name: &str) -> String {
    name.chars()
        .map(|ch| {
            if ch.is_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 standar RFC 4648, satu implementasi workspace.
#[must_use]
pub fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(B64_TABLE[(n >> 18) as usize & 63] as char);
        out.push(B64_TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64_TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Decode base64 standar + url-safe, whitespace diabaikan,
/// padding opsional. Satu implementasi workspace.
pub fn base64_decode_result(text: &str) -> Result<Vec<u8>, String> {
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
        out.push(u8::try_from(n >> 16).unwrap_or_default());
        if chunk.len() > 2 {
            out.push(u8::try_from((n >> 8) & 0xff).unwrap_or_default());
        }
        if chunk.len() > 3 {
            out.push(u8::try_from(n & 0xff).unwrap_or_default());
        }
    }
    Ok(out)
}

/// Varian Option dari `base64_decode_result`.
#[must_use]
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    base64_decode_result(text).ok()
}

/// Form-decode = percent-decode dengan `+` sebagai spasi.
#[must_use]
pub fn form_decode(input: &str) -> String {
    percent_decode(input, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_encoding_benar() {
        let rows = vec![
            KeyValue::new("nama", "Budi Santoso"),
            KeyValue::new("email", "a+b@x.id"),
            KeyValue {
                key: "mati".to_string(),
                value: "x".to_string(),
                enabled: false,
            },
        ];
        assert_eq!(encode_form(&rows), "nama=Budi+Santoso&email=a%2Bb%40x.id");
        assert_eq!(form_decode("Budi+Santoso%21"), "Budi Santoso!");
    }

    #[test]
    fn query_sync_bolak_balik() {
        let (base, params) = split_query("https://a.b/users?page=2&q=sawit+hijau#frag");
        assert_eq!(base, "https://a.b/users");
        assert_eq!(params.len(), 2);
        assert_eq!(params[1].value, "sawit hijau");
        let url = join_query(&base, &params);
        assert_eq!(url, "https://a.b/users?page=2&q=sawit+hijau");
        // Params nonaktif tidak ikut ke URL.
        let mut params = params;
        params[0].enabled = false;
        assert_eq!(
            join_query(&base, &params),
            "https://a.b/users?q=sawit+hijau"
        );
        let var_params = vec![KeyValue::new("token", "{{apiToken}}")];
        assert_eq!(
            join_query("https://{{host}}/items", &var_params),
            "https://{{host}}/items?token={{apiToken}}"
        );
    }

    #[test]
    fn graphql_body_valid() {
        let body = graphql_body("{ me { id } }", "{\"x\":1}");
        let parsed: serde_json::Value = serde_json::from_str(&body).expect("json");
        assert_eq!(parsed["query"], "{ me { id } }");
        assert_eq!(parsed["variables"]["x"], 1);
        let kosong: serde_json::Value =
            serde_json::from_str(&graphql_body("{ a }", "bukan json")).expect("json");
        assert_eq!(kosong["variables"], serde_json::json!({}));
    }

    #[test]
    fn parse_baris_key_value() {
        let rows = parse_key_value_lines("a=1\n# b=2\nc\n\n");
        assert_eq!(rows.len(), 3);
        assert!(rows[0].enabled);
        assert!(!rows[1].enabled);
        assert_eq!(rows[2].key, "c");
    }
}
