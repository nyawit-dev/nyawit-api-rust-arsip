//! Paste cURL -> request: tokenizer shell (kutip tunggal/ganda,
//! escape, sambungan baris `\`) + opsi umum curl
//! (`-X/-H/-d/--data-*/-F/-u/-G/--json/--bearer` gaya
//! `--oauth2-bearer`, `--digest/--ntlm/--aws-sigv4`).
//! Opsi tampilan (`-s/-v/-i/-k/-L/--compressed`) diabaikan;
//! header `Authorization: Bearer/Basic` diangkat jadi auth.

use domain::encoding::split_query;
use domain::models::{ApiRequest, Auth, FormField, Header, KeyValue, Method, RequestBody};

/// Pecah perintah shell menjadi token, menghormati kutip.
fn shell_tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut chars = input.chars().peekable();
    let mut in_token = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('\n') | None => {}
                Some(escaped) => {
                    current.push(escaped);
                    in_token = true;
                }
            },
            '\'' => {
                in_token = true;
                for next in chars.by_ref() {
                    if next == '\'' {
                        break;
                    }
                    current.push(next);
                }
            }
            '"' => {
                in_token = true;
                while let Some(next) = chars.next() {
                    match next {
                        '"' => break,
                        '\\' => {
                            if let Some(escaped) = chars.next() {
                                if matches!(escaped, '"' | '\\' | '$' | '`') {
                                    current.push(escaped);
                                } else {
                                    current.push('\\');
                                    current.push(escaped);
                                }
                            }
                        }
                        _ => current.push(next),
                    }
                }
            }
            c if c.is_whitespace() => {
                if in_token {
                    tokens.push(std::mem::take(&mut current));
                    in_token = false;
                }
            }
            _ => {
                current.push(c);
                in_token = true;
            }
        }
    }
    if in_token {
        tokens.push(current);
    }
    tokens
}

fn base64_decode(input: &str) -> Option<String> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut values = Vec::new();
    for byte in input.bytes() {
        if byte == b'=' {
            break;
        }
        values.push(TABLE.iter().position(|candidate| *candidate == byte)? as u32);
    }
    let mut bytes = Vec::new();
    for chunk in values.chunks(4) {
        let mut accumulator = 0u32;
        for (index, value) in chunk.iter().enumerate() {
            accumulator |= value << (18 - 6 * index);
        }
        bytes.push((accumulator >> 16) as u8);
        if chunk.len() > 2 {
            bytes.push((accumulator >> 8) as u8);
        }
        if chunk.len() > 3 {
            bytes.push(accumulator as u8);
        }
    }
    String::from_utf8(bytes).ok()
}

/// Encode base64 (dipakai codegen untuk Basic auth).
#[must_use]
pub fn base64_encode(input: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = input.as_bytes();
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let accumulator = chunk
            .iter()
            .fold(0u32, |acc, byte| (acc << 8) | u32::from(*byte))
            << (8 * (3 - chunk.len()));
        for index in 0..4 {
            if index <= chunk.len() {
                out.push(TABLE[((accumulator >> (18 - 6 * index)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

const NO_VALUE_FLAGS: &[&str] = &[
    "-s",
    "--silent",
    "-v",
    "--verbose",
    "-i",
    "--include",
    "-I",
    "--head",
    "-k",
    "--insecure",
    "-L",
    "--location",
    "--compressed",
    "-f",
    "--fail",
    "-S",
    "--show-error",
    "--http1.1",
    "--http2",
    "-g",
    "--globoff",
    "--digest",
    "--ntlm",
    "--basic",
    "--anyauth",
    "-#",
    "--progress-bar",
];

/// Parse teks perintah cURL menjadi request.
#[allow(clippy::too_many_lines)]
pub fn parse_curl(input: &str) -> Result<ApiRequest, String> {
    let text = input.trim().trim_start_matches('$').trim();
    let tokens = shell_tokens(text);
    let mut iter = tokens.iter().peekable();
    match iter.next().map(String::as_str) {
        Some("curl") => {}
        _ => return Err("teks tidak diawali perintah curl".to_string()),
    }
    let mut method: Option<Method> = None;
    let mut url = String::new();
    let mut headers: Vec<Header> = Vec::new();
    let mut data_parts: Vec<String> = Vec::new();
    let mut form_urlencoded: Vec<KeyValue> = Vec::new();
    let mut multipart: Vec<FormField> = Vec::new();
    let mut user: Option<String> = None;
    let mut auth: Option<Auth> = None;
    let mut digest = false;
    let mut ntlm = false;
    let mut aws: Option<String> = None;
    let mut get_with_data = false;
    let mut json_mode = false;

    let next_value = |iter: &mut std::iter::Peekable<std::slice::Iter<'_, String>>,
                      flag: &str|
     -> Result<String, String> {
        iter.next()
            .cloned()
            .ok_or_else(|| format!("opsi {flag} butuh nilai"))
    };
    while let Some(token) = iter.next() {
        let (flag, inline_value) = match token.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_string())),
            _ => (token.as_str(), None),
        };
        let value =
            |iter: &mut std::iter::Peekable<std::slice::Iter<'_, String>>| match &inline_value {
                Some(value) => Ok(value.clone()),
                None => next_value(iter, flag),
            };
        match flag {
            "-X" | "--request" => {
                method = Some(value(&mut iter)?.parse::<Method>()?);
            }
            "-H" | "--header" => {
                let raw = value(&mut iter)?;
                if let Some((name, header_value)) = raw.split_once(':') {
                    headers.push(Header::new(name.trim(), header_value.trim()));
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-ascii" | "--data-binary" => {
                data_parts.push(value(&mut iter)?);
            }
            "--data-urlencode" => {
                let raw = value(&mut iter)?;
                match raw.split_once('=') {
                    Some((key, field_value)) => {
                        form_urlencoded.push(KeyValue::new(key, field_value));
                    }
                    None => data_parts.push(raw),
                }
            }
            "-F" | "--form" | "--form-string" => {
                let raw = value(&mut iter)?;
                if let Some((name, field_value)) = raw.split_once('=') {
                    let field_value = field_value.split(';').next().unwrap_or(field_value);
                    if flag == "--form-string" {
                        multipart.push(FormField::text(name, field_value));
                    } else if let Some(path) = field_value.strip_prefix('@') {
                        multipart.push(FormField::file(name, path));
                    } else if let Some(path) = field_value.strip_prefix('<') {
                        multipart.push(FormField::file(name, path));
                    } else {
                        multipart.push(FormField::text(name, field_value));
                    }
                }
            }
            "-u" | "--user" => user = Some(value(&mut iter)?),
            "--oauth2-bearer" => {
                auth = Some(Auth::Bearer {
                    token: value(&mut iter)?,
                });
            }
            "--aws-sigv4" => aws = Some(value(&mut iter)?),
            "-A" | "--user-agent" => {
                headers.push(Header::new("User-Agent", value(&mut iter)?));
            }
            "-e" | "--referer" => {
                headers.push(Header::new("Referer", value(&mut iter)?));
            }
            "-b" | "--cookie" => {
                headers.push(Header::new("Cookie", value(&mut iter)?));
            }
            "--url" => url = value(&mut iter)?,
            "-G" | "--get" => get_with_data = true,
            "--json" => {
                json_mode = true;
                data_parts.push(value(&mut iter)?);
            }
            "--digest" => digest = true,
            "--ntlm" => ntlm = true,
            other if NO_VALUE_FLAGS.contains(&other) => {}
            other if other.starts_with('-') && other.len() > 1 => {
                // Opsi gabungan pendek seperti -sSL: abaikan bila
                // semua hurufnya flag tampilan; selain itu lewati
                // beserta nilainya bila token berikut bukan URL.
                let combined =
                    !other.starts_with("--") && other[1..].chars().all(|c| "svikLfS#g".contains(c));
                if !combined {
                    if let Some(peek) = iter.peek() {
                        if !peek.starts_with('-') && !peek.contains("://") {
                            let _ = iter.next();
                        }
                    }
                }
            }
            _ => {
                if url.is_empty() {
                    url.clone_from(token);
                }
            }
        }
    }
    if url.is_empty() {
        return Err("perintah curl tanpa URL".to_string());
    }
    let (base_url, mut query_params) = split_query(&url);
    let data = data_parts.join("&");
    if get_with_data && !data.is_empty() {
        let (_, params) = split_query(&format!("x?{data}"));
        query_params.extend(params);
    }
    let content_type = headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case("content-type"))
        .map_or_default(|header| header.value.to_ascii_lowercase());
    let body = if !multipart.is_empty() {
        RequestBody::Multipart(multipart)
    } else if !form_urlencoded.is_empty() && data.is_empty() {
        RequestBody::FormUrlEncoded(form_urlencoded)
    } else if data.is_empty() || get_with_data {
        RequestBody::None
    } else if json_mode
        || content_type.contains("json")
        || data.trim_start().starts_with(['{', '['])
    {
        RequestBody::Json(data.clone())
    } else if content_type.contains("xml") {
        RequestBody::Xml(data.clone())
    } else if content_type.contains("x-www-form-urlencoded")
        || (content_type.is_empty() && data.contains('=') && !data.contains(' '))
    {
        let (_, params) = split_query(&format!("x?{data}"));
        let mut rows = form_urlencoded;
        rows.extend(params);
        RequestBody::FormUrlEncoded(rows)
    } else {
        RequestBody::Raw {
            content_type: if content_type.is_empty() {
                "text/plain".to_string()
            } else {
                content_type.clone()
            },
            text: data.clone(),
        }
    };
    // Header Content-Type yang sudah terwakili body dibuang agar
    // tidak dobel saat dikirim/codegen.
    if matches!(
        body,
        RequestBody::Json(_)
            | RequestBody::FormUrlEncoded(_)
            | RequestBody::Multipart(_)
            | RequestBody::Xml(_)
    ) {
        headers.retain(|header| !header.name.eq_ignore_ascii_case("content-type"));
    }
    // Angkat Authorization header menjadi auth.
    if auth.is_none() {
        if let Some(position) = headers
            .iter()
            .position(|header| header.name.eq_ignore_ascii_case("authorization"))
        {
            let value = headers[position].value.clone();
            let lifted = if let Some(token) = value.strip_prefix("Bearer ") {
                Some(Auth::Bearer {
                    token: token.trim().to_string(),
                })
            } else if let Some(encoded) = value.strip_prefix("Basic ") {
                base64_decode(encoded.trim()).and_then(|decoded| {
                    decoded
                        .split_once(':')
                        .map(|(username, password)| Auth::Basic {
                            username: username.to_string(),
                            password: password.to_string(),
                        })
                })
            } else {
                None
            };
            if let Some(lifted) = lifted {
                auth = Some(lifted);
                headers.remove(position);
            }
        }
    }
    if auth.is_none() {
        if let Some(user) = user {
            let (username, password) = user
                .split_once(':')
                .map_or((user.as_str(), ""), |(u, p)| (u, p));
            auth = Some(if let Some(spec) = &aws {
                // --aws-sigv4 "provider:region:service"
                let parts: Vec<&str> = spec.split(':').collect();
                Auth::AwsSigV4 {
                    access_key: username.to_string(),
                    secret_key: password.to_string(),
                    region: parts.get(1).unwrap_or(&"").to_string(),
                    service: parts.get(2).unwrap_or(&"").to_string(),
                    session_token: String::new(),
                }
            } else if digest {
                Auth::Digest {
                    username: username.to_string(),
                    password: password.to_string(),
                }
            } else if ntlm {
                Auth::Ntlm {
                    username: username.to_string(),
                    password: password.to_string(),
                    domain: String::new(),
                }
            } else {
                Auth::Basic {
                    username: username.to_string(),
                    password: password.to_string(),
                }
            });
        }
    }
    let method = method.unwrap_or(if body.is_empty() {
        Method::Get
    } else {
        Method::Post
    });
    let name = {
        let path = base_url
            .split("://")
            .nth(1)
            .and_then(|rest| rest.split_once('/'))
            .map_or("", |(_, path)| path);
        if path.is_empty() {
            "cURL import".to_string()
        } else {
            format!("{method} /{path}")
        }
    };
    Ok(ApiRequest {
        name,
        method,
        url: base_url,
        headers,
        query_params,
        auth: auth.unwrap_or(Auth::None),
        body,
        ..ApiRequest::new("", Method::Get, "")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_curl_json_bearer() {
        let request = parse_curl(
            "curl -X POST 'https://api.contoh.id/login?next=/home' \\\n  -H 'Content-Type: application/json' \\\n  -H 'Authorization: Bearer rahasia' \\\n  --data-raw '{\"email\":\"a@b.id\"}'",
        )
        .expect("parse curl");
        assert_eq!(request.method, Method::Post);
        assert_eq!(request.url, "https://api.contoh.id/login");
        assert_eq!(request.query_params[0].key, "next");
        assert_eq!(
            request.auth,
            Auth::Bearer {
                token: "rahasia".to_string()
            }
        );
        assert!(request.headers.is_empty(), "{:?}", request.headers);
        assert!(matches!(request.body, RequestBody::Json(_)));
    }

    #[test]
    fn parse_curl_form_basic_dan_multipart() {
        let request =
            parse_curl("curl https://a.b/form -u u:p -d 'email=a@b.id&sandi=x'").expect("form");
        assert_eq!(request.method, Method::Post);
        assert!(matches!(request.auth, Auth::Basic { .. }));
        match &request.body {
            RequestBody::FormUrlEncoded(rows) => assert_eq!(rows.len(), 2),
            other => panic!("body salah: {other:?}"),
        }

        let request = parse_curl(
            "curl -sSL https://a.b/upload -F judul=halo -F berkas=@foto.png;type=image/png",
        )
        .expect("multipart");
        match &request.body {
            RequestBody::Multipart(fields) => {
                assert_eq!(fields.len(), 2);
                assert!(matches!(
                    fields[1].value,
                    domain::models::FormValue::File { .. }
                ));
            }
            other => panic!("body salah: {other:?}"),
        }

        let request = parse_curl("curl -G https://a.b/cari -d q=sawit -d page=2").expect("get");
        assert_eq!(request.method, Method::Get);
        assert_eq!(request.query_params.len(), 2);
        assert!(request.body.is_empty());
    }

    #[test]
    fn base64_roundtrip() {
        assert_eq!(base64_encode("u:p"), "dTpw");
        assert_eq!(base64_decode("dTpw").as_deref(), Some("u:p"));
        assert_eq!(base64_encode("halo dunia"), "aGFsbyBkdW5pYQ==");
    }
}
