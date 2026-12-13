//! Menerapkan auth ke request dan semua penandatanganan murni:
//! Bearer/Basic/API key, `OAuth1` (HMAC-SHA1), `OAuth2` (Bearer + URL
//! otorisasi + form token), AWS `SigV4`, WSSE, Akamai `EdgeGrid`, dan
//! perhitungan Digest. NTLM ada di `crate::ntlm`.
//!
//! Semua fungsi di sini deterministik: waktu/nonce datang dari
//! pemanggil (`AuthContext`, diisi core dari jam sistem) supaya
//! hasilnya bisa dites dengan vektor yang dikenal. Challenge-response
//! (Digest/NTLM) dan pengambilan token `OAuth2` dijalankan core.

use std::fmt::Write as _;

use hmac::{Hmac, Mac as _};
use md5::Md5;
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::digest::Digest as _;
use sha2::Sha256;

use crate::cookies::split_url;
use crate::encoding::{append_query_param, encode_form, form_decode, form_encode, graphql_body};
use crate::models::{ApiKeyPlacement, ApiRequest, Auth, Header, OAuth2Grant, RequestBody};

/// Hasil penerapan auth: header tambahan + URL akhir (API key query).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedAuth {
    pub headers: Vec<Header>,
    pub url: String,
}

/// Waktu dan nonce dari infrastruktur untuk signing yang butuh jam.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuthContext {
    pub unix_timestamp: i64,
    /// `2026-01-01T00:00:00Z` (WSSE Created).
    pub rfc3339: String,
    /// `20260101T000000Z` (AWS X-Amz-Date).
    pub amz_datetime: String,
    /// `20260101T00:00:00+0000` (`EdgeGrid` timestamp).
    pub edgegrid_timestamp: String,
    pub nonce: String,
    pub nonce_bytes: Vec<u8>,
}

#[must_use]
pub fn apply_auth(request: &ApiRequest) -> AppliedAuth {
    apply_auth_with_context(request, &AuthContext::default())
}

#[must_use]
#[allow(clippy::too_many_lines)]
pub fn apply_auth_with_context(request: &ApiRequest, context: &AuthContext) -> AppliedAuth {
    let mut headers = Vec::new();
    let mut url = request.url.clone();
    match &request.auth {
        Auth::None | Auth::Inherit | Auth::Digest { .. } | Auth::Ntlm { .. } => {}
        Auth::Bearer { token } => {
            if !token.is_empty() {
                headers.push(Header::new("Authorization", format!("Bearer {token}")));
            }
        }
        Auth::Basic { username, password } => {
            let encoded = base64_encode(format!("{username}:{password}").as_bytes());
            headers.push(Header::new("Authorization", format!("Basic {encoded}")));
        }
        Auth::ApiKey {
            key,
            value,
            placement,
        } => match placement {
            ApiKeyPlacement::Header => headers.push(Header::new(key.clone(), value.clone())),
            ApiKeyPlacement::Query => url = append_query_param(&url, key, value),
        },
        Auth::OAuth1 {
            consumer_key,
            consumer_secret,
            token,
            token_secret,
        } => {
            let extra = match &request.body {
                RequestBody::FormUrlEncoded(rows) => rows
                    .iter()
                    .filter(|row| row.enabled)
                    .map(|row| (row.key.clone(), row.value.clone()))
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            headers.push(Header::new(
                "Authorization",
                oauth1_authorization(
                    &request.method.to_string(),
                    &url,
                    &extra,
                    consumer_key,
                    consumer_secret,
                    token,
                    token_secret,
                    &context.nonce,
                    context.unix_timestamp,
                ),
            ));
        }
        Auth::OAuth2 { access_token, .. } => {
            if !access_token.is_empty() {
                headers.push(Header::new(
                    "Authorization",
                    format!("Bearer {access_token}"),
                ));
            }
        }
        Auth::AwsSigV4 {
            access_key,
            secret_key,
            region,
            service,
            session_token,
        } => {
            let signed_extra: Vec<(String, String)> = request
                .headers
                .iter()
                .filter(|header| header.name.eq_ignore_ascii_case("content-type"))
                .map(|header| ("content-type".to_string(), header.value.trim().to_string()))
                .collect();
            headers.extend(aws_sigv4_headers(
                &request.method.to_string(),
                &url,
                &signing_body(request),
                &signed_extra,
                access_key,
                secret_key,
                region,
                service,
                session_token,
                &context.amz_datetime,
            ));
        }
        Auth::Wsse { username, password } => {
            headers.push(Header::new(
                "X-WSSE",
                wsse_header(username, password, &context.nonce_bytes, &context.rfc3339),
            ));
        }
        Auth::EdgeGrid {
            client_token,
            client_secret,
            access_token,
        } => {
            headers.push(Header::new(
                "Authorization",
                edgegrid_authorization(
                    &request.method.to_string(),
                    &url,
                    &signing_body(request),
                    client_token,
                    client_secret,
                    access_token,
                    &context.edgegrid_timestamp,
                    &context.nonce,
                ),
            ));
        }
    }
    AppliedAuth { headers, url }
}

/// Byte body yang ditandatangani. Multipart tidak bisa dihitung di
/// domain (boundary + isi file urusan core), jadi kosong di sini.
#[must_use]
pub fn signing_body(request: &ApiRequest) -> Vec<u8> {
    match &request.body {
        RequestBody::None | RequestBody::Multipart(_) | RequestBody::Binary { .. } => Vec::new(),
        RequestBody::Json(text)
        | RequestBody::Raw { text, .. }
        | RequestBody::Xml(text)
        | RequestBody::Sparql(text) => text.as_bytes().to_vec(),
        RequestBody::Soap { envelope, .. } => envelope.as_bytes().to_vec(),
        RequestBody::FormUrlEncoded(rows) => encode_form(rows).into_bytes(),
        RequestBody::GraphQl { query, variables } => graphql_body(query, variables).into_bytes(),
    }
}

// ---------------------------------------------------------------------
// Primitif encoding/crypto bersama
// ---------------------------------------------------------------------

/// Base64 standar (RFC 4648) tanpa dependensi tambahan.
#[must_use]
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        out.push(TABLE[(b[0] >> 2) as usize] as char);
        out.push(TABLE[(((b[0] & 0x03) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(((b[1] & 0x0f) << 2) | (b[2] >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(b[2] & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[must_use]
pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u32> {
        Some(match byte {
            b'A'..=b'Z' => u32::from(byte - b'A'),
            b'a'..=b'z' => u32::from(byte - b'a') + 26,
            b'0'..=b'9' => u32::from(byte - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        })
    }
    let cleaned: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::new();
    for chunk in cleaned.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let mut acc = 0u32;
        let mut count = 0usize;
        for byte in chunk {
            if *byte == b'=' {
                break;
            }
            acc = (acc << 6) | value(*byte)?;
            count += 1;
        }
        acc <<= 6 * (4 - count);
        out.push(u8::try_from(acc >> 16).ok()?);
        if count > 2 {
            out.push(u8::try_from((acc >> 8) & 0xff).ok()?);
        }
        if count > 3 {
            out.push(u8::try_from(acc & 0xff).ok()?);
        }
    }
    Some(out)
}

#[must_use]
pub fn hex_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[must_use]
pub fn hex_decode(input: &str) -> Option<Vec<u8>> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if !cleaned.len().is_multiple_of(2) {
        return None;
    }
    (0..cleaned.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&cleaned[i..i + 2], 16).ok())
        .collect()
}

#[must_use]
pub fn md5_hex(input: &[u8]) -> String {
    hex_encode(&Md5::digest(input))
}

#[must_use]
pub fn sha256_hex(input: &[u8]) -> String {
    hex_encode(&Sha256::digest(input))
}

#[must_use]
pub fn hmac_md5(key: &[u8], data: &[u8]) -> [u8; 16] {
    let mut mac = <Hmac<Md5> as hmac::KeyInit>::new_from_slice(key)
        .unwrap_or_else(|_| unreachable!("HMAC menerima kunci ukuran apa pun"));
    mac.update(data);
    mac.finalize().into_bytes().into()
}

#[must_use]
pub fn hmac_sha1(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = <Hmac<Sha1> as hmac::KeyInit>::new_from_slice(key)
        .unwrap_or_else(|_| unreachable!("HMAC menerima kunci ukuran apa pun"));
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

#[must_use]
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(key)
        .unwrap_or_else(|_| unreachable!("HMAC menerima kunci ukuran apa pun"));
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

/// Percent-encode RFC 3986 (unreserved tidak di-encode; spasi %20).
#[must_use]
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

/// Bagian URL untuk signing: scheme, host, port eksplisit, path, query.
pub struct UrlParts {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    pub path: String,
    pub query: String,
}

#[must_use]
pub fn url_parts(url: &str) -> UrlParts {
    let (scheme, host, path) = split_url(url).unwrap_or_else(|| {
        (
            "http".to_string(),
            String::new(),
            if url.starts_with('/') {
                url.to_string()
            } else {
                format!("/{url}")
            },
        )
    });
    let authority = url
        .split_once("://")
        .map_or("", |(_, rest)| rest.split('/').next().unwrap_or(""));
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let port = authority
        .rsplit_once(':')
        .and_then(|(_, port)| port.parse::<u16>().ok());
    let query = url
        .split_once('?')
        .map_or("", |(_, query)| query.split('#').next().unwrap_or(""))
        .to_string();
    UrlParts {
        scheme,
        host,
        port,
        path: if path.is_empty() {
            "/".to_string()
        } else {
            path
        },
        query,
    }
}

impl UrlParts {
    /// Host untuk header/canonical: sertakan port non-standar.
    pub fn host_header(&self) -> String {
        match self.port {
            Some(port)
                if !(self.scheme == "http" && port == 80
                    || self.scheme == "https" && port == 443) =>
            {
                format!("{}:{port}", self.host)
            }
            _ => self.host.clone(),
        }
    }

    pub fn query_pairs(&self) -> Vec<(String, String)> {
        self.query
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| match pair.split_once('=') {
                Some((k, v)) => (form_decode(k), form_decode(v)),
                None => (form_decode(pair), String::new()),
            })
            .collect()
    }
}

// ---------------------------------------------------------------------
// Digest (RFC 7616)
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DigestChallenge {
    pub realm: String,
    pub nonce: String,
    pub qop: Option<String>,
    pub opaque: Option<String>,
    pub algorithm: String,
}

/// Parse nilai `WWW-Authenticate: Digest ...` (tanpa kata `Digest`
/// juga diterima).
pub fn parse_digest_challenge(header: &str) -> Option<DigestChallenge> {
    let text = header.trim();
    let text = text
        .strip_prefix("Digest")
        .or_else(|| text.strip_prefix("digest"))
        .unwrap_or(text)
        .trim();
    let mut challenge = DigestChallenge {
        algorithm: "MD5".to_string(),
        ..DigestChallenge::default()
    };
    for part in split_auth_params(text) {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"').to_string();
        match key.trim().to_ascii_lowercase().as_str() {
            "realm" => challenge.realm = value,
            "nonce" => challenge.nonce = value,
            "qop" => {
                challenge.qop = value
                    .split(',')
                    .map(str::trim)
                    .find(|qop| *qop == "auth")
                    .map(str::to_string)
                    .or_else(|| value.split(',').next().map(|q| q.trim().to_string()));
            }
            "opaque" => challenge.opaque = Some(value),
            "algorithm" => challenge.algorithm = value,
            _ => {}
        }
    }
    if challenge.nonce.is_empty() {
        None
    } else {
        Some(challenge)
    }
}

fn split_auth_params(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in text.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                current.push(ch);
            }
            ',' if !in_quotes => {
                parts.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        parts.push(current);
    }
    parts
}

/// Header `Authorization: Digest ...` untuk satu challenge.
/// Mendukung MD5/MD5-sess/SHA-256/SHA-256-sess, qop auth/auth-int.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn digest_authorization(
    username: &str,
    password: &str,
    method: &str,
    uri: &str,
    body: &[u8],
    challenge: &DigestChallenge,
    cnonce: &str,
    nonce_count: u32,
) -> String {
    let algorithm = challenge.algorithm.to_ascii_uppercase();
    let hash = |data: &str| -> String {
        if algorithm.starts_with("SHA-256") {
            sha256_hex(data.as_bytes())
        } else {
            md5_hex(data.as_bytes())
        }
    };
    let mut ha1 = hash(&format!("{username}:{}:{password}", challenge.realm));
    if algorithm.ends_with("-SESS") {
        ha1 = hash(&format!("{ha1}:{}:{cnonce}", challenge.nonce));
    }
    let ha2 = if challenge.qop.as_deref() == Some("auth-int") {
        let body_hash = if algorithm.starts_with("SHA-256") {
            sha256_hex(body)
        } else {
            md5_hex(body)
        };
        hash(&format!("{method}:{uri}:{body_hash}"))
    } else {
        hash(&format!("{method}:{uri}"))
    };
    let nc = format!("{nonce_count:08x}");
    let response = match &challenge.qop {
        Some(qop) => hash(&format!(
            "{ha1}:{}:{nc}:{cnonce}:{qop}:{ha2}",
            challenge.nonce
        )),
        None => hash(&format!("{ha1}:{}:{ha2}", challenge.nonce)),
    };
    let mut out = format!(
        "Digest username=\"{username}\", realm=\"{}\", nonce=\"{}\", uri=\"{uri}\", response=\"{response}\"",
        challenge.realm, challenge.nonce
    );
    if let Some(qop) = &challenge.qop {
        let _ = write!(out, ", qop={qop}, nc={nc}, cnonce=\"{cnonce}\"");
    }
    if let Some(opaque) = &challenge.opaque {
        let _ = write!(out, ", opaque=\"{opaque}\"");
    }
    let _ = write!(out, ", algorithm={}", challenge.algorithm);
    out
}

// ---------------------------------------------------------------------
// OAuth 1.0a (RFC 5849, HMAC-SHA1)
// ---------------------------------------------------------------------

#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn oauth1_authorization(
    method: &str,
    url: &str,
    extra_params: &[(String, String)],
    consumer_key: &str,
    consumer_secret: &str,
    token: &str,
    token_secret: &str,
    nonce: &str,
    timestamp: i64,
) -> String {
    let parts = url_parts(url);
    let base_url = format!("{}://{}{}", parts.scheme, parts.host_header(), parts.path);
    let mut params: Vec<(String, String)> = parts.query_pairs();
    params.extend(extra_params.iter().cloned());
    params.push(("oauth_consumer_key".into(), consumer_key.into()));
    params.push(("oauth_nonce".into(), nonce.into()));
    params.push(("oauth_signature_method".into(), "HMAC-SHA1".into()));
    params.push(("oauth_timestamp".into(), timestamp.to_string()));
    params.push(("oauth_version".into(), "1.0".into()));
    if !token.is_empty() {
        params.push(("oauth_token".into(), token.into()));
    }
    let mut encoded: Vec<(String, String)> = params
        .iter()
        .map(|(k, v)| (percent_encode(k), percent_encode(v)))
        .collect();
    encoded.sort();
    let parameter_string = encoded
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");
    let base_string = format!(
        "{}&{}&{}",
        method.to_ascii_uppercase(),
        percent_encode(&base_url),
        percent_encode(&parameter_string)
    );
    let signing_key = format!(
        "{}&{}",
        percent_encode(consumer_secret),
        percent_encode(token_secret)
    );
    let signature = base64_encode(&hmac_sha1(signing_key.as_bytes(), base_string.as_bytes()));
    let mut header = format!(
        "OAuth oauth_consumer_key=\"{}\", oauth_nonce=\"{}\", oauth_signature=\"{}\", oauth_signature_method=\"HMAC-SHA1\", oauth_timestamp=\"{timestamp}\", oauth_version=\"1.0\"",
        percent_encode(consumer_key),
        percent_encode(nonce),
        percent_encode(&signature)
    );
    if !token.is_empty() {
        let _ = write!(header, ", oauth_token=\"{}\"", percent_encode(token));
    }
    header
}

// ---------------------------------------------------------------------
// AWS Signature Version 4
// ---------------------------------------------------------------------

#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn aws_sigv4_headers(
    method: &str,
    url: &str,
    body: &[u8],
    signed_extra: &[(String, String)],
    access_key: &str,
    secret_key: &str,
    region: &str,
    service: &str,
    session_token: &str,
    amz_datetime: &str,
) -> Vec<Header> {
    let parts = url_parts(url);
    let date = amz_datetime.get(..8).unwrap_or(amz_datetime);
    let mut canonical_uri = String::new();
    for (index, segment) in parts.path.split('/').enumerate() {
        if index > 0 {
            canonical_uri.push('/');
        }
        for byte in segment.bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'%' => {
                    canonical_uri.push(byte as char);
                }
                _ => {
                    let _ = write!(canonical_uri, "%{byte:02X}");
                }
            }
        }
    }
    let mut query: Vec<(String, String)> = parts
        .query_pairs()
        .into_iter()
        .map(|(k, v)| (percent_encode(&k), percent_encode(&v)))
        .collect();
    query.sort();
    let canonical_query = query
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");

    let mut header_map: Vec<(String, String)> = signed_extra
        .iter()
        .map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_string()))
        .collect();
    header_map.push(("host".to_string(), parts.host_header()));
    header_map.push(("x-amz-date".to_string(), amz_datetime.to_string()));
    if !session_token.is_empty() {
        header_map.push((
            "x-amz-security-token".to_string(),
            session_token.to_string(),
        ));
    }
    header_map.sort();
    header_map.dedup_by(|a, b| a.0 == b.0);
    let mut canonical_headers = String::new();
    for (name, value) in &header_map {
        let _ = writeln!(canonical_headers, "{name}:{value}");
    }
    let signed_headers = header_map
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(";");
    let canonical_request = format!(
        "{}\n{canonical_uri}\n{canonical_query}\n{canonical_headers}\n{signed_headers}\n{}",
        method.to_ascii_uppercase(),
        sha256_hex(body)
    );
    let scope = format!("{date}/{region}/{service}/aws4_request");
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_datetime}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let k_date = hmac_sha256(format!("AWS4{secret_key}").as_bytes(), date.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, service.as_bytes());
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let signature = hex_encode(&hmac_sha256(&k_signing, string_to_sign.as_bytes()));

    let mut headers = vec![
        Header::new("X-Amz-Date", amz_datetime),
        Header::new(
            "Authorization",
            format!(
                "AWS4-HMAC-SHA256 Credential={access_key}/{scope}, SignedHeaders={signed_headers}, Signature={signature}"
            ),
        ),
    ];
    if !session_token.is_empty() {
        headers.push(Header::new("X-Amz-Security-Token", session_token));
    }
    headers
}

// ---------------------------------------------------------------------
// WSSE UsernameToken (OASIS)
// ---------------------------------------------------------------------

#[must_use]
pub fn wsse_header(username: &str, password: &str, nonce: &[u8], created: &str) -> String {
    let mut digest_input = nonce.to_vec();
    digest_input.extend_from_slice(created.as_bytes());
    digest_input.extend_from_slice(password.as_bytes());
    format!(
        "UsernameToken Username=\"{username}\", PasswordDigest=\"{}\", Nonce=\"{}\", Created=\"{created}\"",
        base64_encode(&Sha1::digest(&digest_input)),
        base64_encode(nonce)
    )
}

// ---------------------------------------------------------------------
// Akamai EdgeGrid (EG1-HMAC-SHA256)
// ---------------------------------------------------------------------

#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn edgegrid_authorization(
    method: &str,
    url: &str,
    body: &[u8],
    client_token: &str,
    client_secret: &str,
    access_token: &str,
    timestamp: &str,
    nonce: &str,
) -> String {
    let parts = url_parts(url);
    let relative_url = if parts.query.is_empty() {
        parts.path.clone()
    } else {
        format!("{}?{}", parts.path, parts.query)
    };
    let auth_header = format!(
        "EG1-HMAC-SHA256 client_token={client_token};access_token={access_token};timestamp={timestamp};nonce={nonce};"
    );
    // Content hash hanya untuk POST dengan body (spesifikasi Akamai).
    let content_hash = if method.eq_ignore_ascii_case("POST") && !body.is_empty() {
        base64_encode(&Sha256::digest(body))
    } else {
        String::new()
    };
    let data_to_sign = format!(
        "{}\t{}\t{}\t{relative_url}\t\t{content_hash}\t{auth_header}",
        method.to_ascii_uppercase(),
        parts.scheme,
        parts.host_header()
    );
    let signing_key = base64_encode(&hmac_sha256(client_secret.as_bytes(), timestamp.as_bytes()));
    let signature = base64_encode(&hmac_sha256(
        signing_key.as_bytes(),
        data_to_sign.as_bytes(),
    ));
    format!("{auth_header}signature={signature}")
}

// ---------------------------------------------------------------------
// OAuth 2.0: URL otorisasi, form token, parse response, token store
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OAuth2Token {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub expires_in: Option<i64>,
    #[serde(default)]
    pub token_type: String,
    #[serde(default)]
    pub scope: String,
}

/// Satu entri token store persisten (`oauth2-tokens.yaml` di core).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OAuth2TokenRecord {
    pub key: String,
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub expires_at_unix: Option<i64>,
}

impl OAuth2TokenRecord {
    pub fn is_fresh(&self, now_unix: i64) -> bool {
        !self.access_token.is_empty()
            && self
                .expires_at_unix
                .is_none_or(|expires| expires > now_unix + 30)
    }
}

/// Kunci token store: endpoint + client + grant (+ user untuk password).
#[must_use]
pub fn oauth2_token_key(auth: &Auth) -> String {
    match auth {
        Auth::OAuth2 {
            grant,
            token_url,
            client_id,
            username,
            ..
        } => format!(
            "{}|{}|{}|{}",
            grant.label(),
            token_url,
            client_id,
            if *grant == OAuth2Grant::Password {
                username.as_str()
            } else {
                ""
            }
        ),
        _ => String::new(),
    }
}

/// URL otorisasi untuk grant authorization-code / implicit; pengguna
/// membukanya di browser lalu menempel code/token kembali.
#[must_use]
pub fn oauth2_authorize_url(auth: &Auth, state: &str) -> Option<String> {
    let Auth::OAuth2 {
        grant,
        auth_url,
        client_id,
        scope,
        redirect_uri,
        ..
    } = auth
    else {
        return None;
    };
    if auth_url.is_empty() {
        return None;
    }
    let response_type = match grant {
        OAuth2Grant::AuthorizationCode => "code",
        OAuth2Grant::Implicit => "token",
        _ => return None,
    };
    let mut url = append_query_param(auth_url, "response_type", response_type);
    url = append_query_param(&url, "client_id", client_id);
    if !redirect_uri.is_empty() {
        url = append_query_param(&url, "redirect_uri", redirect_uri);
    }
    if !scope.is_empty() {
        url = append_query_param(&url, "scope", scope);
    }
    if !state.is_empty() {
        url = append_query_param(&url, "state", state);
    }
    Some(url)
}

/// Parameter form POST ke token endpoint. `code` untuk tukar
/// authorization code, `refresh_token` untuk refresh; selain itu
/// grant client-credentials/password dari field auth.
#[must_use]
pub fn oauth2_token_form(
    auth: &Auth,
    code: Option<&str>,
    refresh_token: Option<&str>,
) -> Vec<(String, String)> {
    let Auth::OAuth2 {
        grant,
        client_id,
        username,
        password,
        scope,
        redirect_uri,
        ..
    } = auth
    else {
        return Vec::new();
    };
    let mut form: Vec<(String, String)> = Vec::new();
    let mut push = |key: &str, value: &str| {
        if !value.is_empty() {
            form.push((key.to_string(), value.to_string()));
        }
    };
    if let Some(refresh) = refresh_token.filter(|token| !token.is_empty()) {
        push("grant_type", "refresh_token");
        push("refresh_token", refresh);
    } else if let Some(code) = code.filter(|code| !code.is_empty()) {
        push("grant_type", "authorization_code");
        push("code", code);
        push("redirect_uri", redirect_uri);
    } else {
        match grant {
            OAuth2Grant::ClientCredentials => push("grant_type", "client_credentials"),
            OAuth2Grant::Password => {
                push("grant_type", "password");
                push("username", username);
                push("password", password);
            }
            OAuth2Grant::AuthorizationCode | OAuth2Grant::Implicit => {}
        }
    }
    push("scope", scope);
    // client_id di body juga (selain Basic di core) agar server yang
    // mengabaikan header tetap jalan; secret tidak pernah di body.
    push("client_id", client_id);
    form
}

pub fn parse_oauth2_token_response(text: &str) -> Result<OAuth2Token, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("response token bukan JSON: {e}"))?;
    if let Some(error) = value.get("error").and_then(serde_json::Value::as_str) {
        let description = value
            .get("error_description")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        return Err(format!("OAuth2 error {error}: {description}"));
    }
    let access_token = value
        .get("access_token")
        .and_then(serde_json::Value::as_str)
        .ok_or("response token tanpa access_token")?
        .to_string();
    Ok(OAuth2Token {
        access_token,
        refresh_token: value
            .get("refresh_token")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string(),
        expires_in: value.get("expires_in").and_then(serde_json::Value::as_i64),
        token_type: value
            .get("token_type")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Bearer")
            .to_string(),
        scope: value
            .get("scope")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string(),
    })
}

/// PBKDF2-HMAC (SHA1/SHA256) untuk dekripsi PKCS#8/PKCS#12 di core.
#[must_use]
pub fn pbkdf2_hmac(
    password: &[u8],
    salt: &[u8],
    iterations: u32,
    key_len: usize,
    sha256: bool,
) -> Vec<u8> {
    let hash_len = if sha256 { 32 } else { 20 };
    let mut out = Vec::with_capacity(key_len);
    let mut block_index = 1u32;
    while out.len() < key_len {
        let mut data = salt.to_vec();
        data.extend_from_slice(&block_index.to_be_bytes());
        let mut u = if sha256 {
            hmac_sha256(password, &data)
        } else {
            hmac_sha1(password, &data)
        };
        let mut block = u.clone();
        for _ in 1..iterations.max(1) {
            u = if sha256 {
                hmac_sha256(password, &u)
            } else {
                hmac_sha1(password, &u)
            };
            for (target, source) in block.iter_mut().zip(u.iter()) {
                *target ^= source;
            }
        }
        out.extend_from_slice(&block[..hash_len.min(block.len())]);
        block_index += 1;
    }
    out.truncate(key_len);
    out
}

// ---------------------------------------------------------------------
// Format baris editor (key=value) dipakai GUI editor + collection auth
// ---------------------------------------------------------------------

/// Field auth sebagai baris `kunci=nilai` untuk editor GUI.
#[must_use]
pub fn auth_to_lines(auth: &Auth) -> String {
    let lines: Vec<String> = match auth {
        Auth::None | Auth::Inherit => Vec::new(),
        Auth::Bearer { token } => vec![format!("token={token}")],
        Auth::Basic { username, password }
        | Auth::Digest { username, password }
        | Auth::Wsse { username, password } => {
            vec![
                format!("username={username}"),
                format!("password={password}"),
            ]
        }
        Auth::ApiKey {
            key,
            value,
            placement,
        } => vec![
            format!("key={key}"),
            format!("value={value}"),
            format!(
                "placement={}",
                if *placement == ApiKeyPlacement::Query {
                    "query"
                } else {
                    "header"
                }
            ),
        ],
        Auth::OAuth1 {
            consumer_key,
            consumer_secret,
            token,
            token_secret,
        } => vec![
            format!("consumer_key={consumer_key}"),
            format!("consumer_secret={consumer_secret}"),
            format!("token={token}"),
            format!("token_secret={token_secret}"),
        ],
        Auth::OAuth2 {
            grant,
            token_url,
            auth_url,
            client_id,
            client_secret,
            username,
            password,
            scope,
            redirect_uri,
            access_token,
            refresh_token,
            authorization_code,
        } => vec![
            format!("grant={}", grant.label()),
            format!("token_url={token_url}"),
            format!("auth_url={auth_url}"),
            format!("client_id={client_id}"),
            format!("client_secret={client_secret}"),
            format!("username={username}"),
            format!("password={password}"),
            format!("scope={scope}"),
            format!("redirect_uri={redirect_uri}"),
            format!("access_token={access_token}"),
            format!("refresh_token={refresh_token}"),
            format!("authorization_code={authorization_code}"),
        ],
        Auth::AwsSigV4 {
            access_key,
            secret_key,
            region,
            service,
            session_token,
        } => vec![
            format!("access_key={access_key}"),
            format!("secret_key={secret_key}"),
            format!("region={region}"),
            format!("service={service}"),
            format!("session_token={session_token}"),
        ],
        Auth::EdgeGrid {
            client_token,
            client_secret,
            access_token,
        } => vec![
            format!("client_token={client_token}"),
            format!("client_secret={client_secret}"),
            format!("access_token={access_token}"),
        ],
        Auth::Ntlm {
            username,
            password,
            domain,
        } => vec![
            format!("username={username}"),
            format!("password={password}"),
            format!("domain={domain}"),
        ],
    };
    lines.join("\n")
}

/// Kebalikan `auth_to_lines`; `kind` adalah `Auth::kind_name`.
#[must_use]
pub fn auth_from_lines(kind: &str, text: &str) -> Auth {
    let rows = crate::encoding::parse_key_value_lines(text);
    let get = |key: &str| {
        rows.iter()
            .find(|row| row.key == key)
            .map_or_else(String::new, |row| row.value.clone())
    };
    match kind {
        "inherit" => Auth::Inherit,
        "bearer" => Auth::Bearer {
            token: {
                let token = get("token");
                if token.is_empty() && !text.contains('=') {
                    text.trim().to_string()
                } else {
                    token
                }
            },
        },
        "basic" => Auth::Basic {
            username: get("username"),
            password: get("password"),
        },
        "api_key" | "apikey" => Auth::ApiKey {
            key: get("key"),
            value: get("value"),
            placement: if get("placement") == "query" {
                ApiKeyPlacement::Query
            } else {
                ApiKeyPlacement::Header
            },
        },
        "digest" => Auth::Digest {
            username: get("username"),
            password: get("password"),
        },
        "oauth1" => Auth::OAuth1 {
            consumer_key: get("consumer_key"),
            consumer_secret: get("consumer_secret"),
            token: get("token"),
            token_secret: get("token_secret"),
        },
        "oauth2" => Auth::OAuth2 {
            grant: OAuth2Grant::from_label(&get("grant")),
            token_url: get("token_url"),
            auth_url: get("auth_url"),
            client_id: get("client_id"),
            client_secret: get("client_secret"),
            username: get("username"),
            password: get("password"),
            scope: get("scope"),
            redirect_uri: get("redirect_uri"),
            access_token: get("access_token"),
            refresh_token: get("refresh_token"),
            authorization_code: get("authorization_code"),
        },
        "aws_sig_v4" | "awsv4" | "aws" => Auth::AwsSigV4 {
            access_key: get("access_key"),
            secret_key: get("secret_key"),
            region: get("region"),
            service: get("service"),
            session_token: get("session_token"),
        },
        "wsse" => Auth::Wsse {
            username: get("username"),
            password: get("password"),
        },
        "edgegrid" => Auth::EdgeGrid {
            client_token: get("client_token"),
            client_secret: get("client_secret"),
            access_token: get("access_token"),
        },
        "ntlm" => Auth::Ntlm {
            username: get("username"),
            password: get("password"),
            domain: get("domain"),
        },
        _ => Auth::None,
    }
}

/// Petunjuk field untuk editor GUI per jenis auth.
#[must_use]
pub fn auth_kind_hint(kind: &str) -> &'static str {
    match kind {
        "inherit" => "Memakai auth collection (atur di sidebar Collections)",
        "bearer" => "token=... (boleh {{variabel}})",
        "basic" | "digest" | "wsse" => "username=...\npassword=...",
        "api_key" => "key=X-Api-Key\nvalue=...\nplacement=header|query",
        "oauth1" => "consumer_key=...\nconsumer_secret=...\ntoken=...\ntoken_secret=...",
        "oauth2" => "grant=client_credentials|password|authorization_code|implicit\ntoken_url=...\nauth_url=...\nclient_id=...\nclient_secret=...\nusername=...\npassword=...\nscope=...\nredirect_uri=...\naccess_token= (paste hasil implicit)\nrefresh_token=...\nauthorization_code= (paste code dari browser)",
        "aws_sig_v4" => "access_key=...\nsecret_key=...\nregion=us-east-1\nservice=execute-api\nsession_token=",
        "edgegrid" => "client_token=...\nclient_secret=...\naccess_token=...",
        "ntlm" => "username=...\npassword=...\ndomain=...",
        _ => "Tidak ada autentikasi",
    }
}

/// Form token sebagai body url-encoded (dipakai core).
#[must_use]
pub fn oauth2_token_body(auth: &Auth, code: Option<&str>, refresh_token: Option<&str>) -> String {
    oauth2_token_form(auth, code, refresh_token)
        .iter()
        .map(|(k, v)| format!("{}={}", form_encode(k), form_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Method;

    #[test]
    fn bearer_basic_api_key() {
        let mut req = ApiRequest::new("x", Method::Get, "https://a.b");
        req.auth = Auth::Bearer {
            token: "rahasia".to_string(),
        };
        assert_eq!(apply_auth(&req).headers[0].value, "Bearer rahasia");
        assert_eq!(base64_encode(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64_decode("dXNlcjpwYXNz"), Some(b"user:pass".to_vec()));
        req.auth = Auth::ApiKey {
            key: "api_key".to_string(),
            value: "k 1".to_string(),
            placement: ApiKeyPlacement::Query,
        };
        assert_eq!(apply_auth(&req).url, "https://a.b?api_key=k+1");
    }

    #[test]
    fn digest_vektor_rfc2617() {
        let challenge = parse_digest_challenge(
            "Digest realm=\"testrealm@host.com\", qop=\"auth,auth-int\", \
             nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", \
             opaque=\"5ccc069c403ebaf9f0171e9517f40e41\"",
        )
        .expect("challenge");
        let header = digest_authorization(
            "Mufasa",
            "Circle Of Life",
            "GET",
            "/dir/index.html",
            b"",
            &challenge,
            "0a4f113b",
            1,
        );
        assert!(
            header.contains("response=\"6629fae49393a05397450978507c4ef1\""),
            "{header}"
        );
        assert!(header.contains("qop=auth"));
    }

    #[test]
    fn oauth1_vektor_rfc5849() {
        // Parameter contoh RFC 5849 bagian 3.4.1 + oauth_version=1.0;
        // signature diverifikasi silang dengan Python hmac/hashlib.
        let header = oauth1_authorization(
            "POST",
            "http://example.com/request?b5=%3D%253D&a3=a&c%40=&a2=r%20b",
            &[
                ("c2".to_string(), String::new()),
                ("a3".to_string(), "2+q".to_string()),
            ],
            "9djdj82h48djs9d2",
            "j49sk3j29djd",
            "kkk9d7dh3k39sjv7",
            "dh893hdasih9",
            "7d8f3e4a",
            137_131_201,
        );
        assert!(
            header.contains("oauth_signature=\"hcrh2c990BTuIOBCxCFlyX%2BiXMg%3D\""),
            "{header}"
        );
    }

    #[test]
    fn aws_sigv4_vektor_dokumentasi_aws() {
        // Contoh resmi AWS: GET iam ListUsers.
        let headers = aws_sigv4_headers(
            "GET",
            "https://iam.amazonaws.com/?Action=ListUsers&Version=2010-05-08",
            b"",
            &[(
                "content-type".to_string(),
                "application/x-www-form-urlencoded; charset=utf-8".to_string(),
            )],
            "AKIDEXAMPLE",
            "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
            "us-east-1",
            "iam",
            "",
            "20150830T123600Z",
        );
        let authorization = &headers
            .iter()
            .find(|h| h.name == "Authorization")
            .expect("authorization")
            .value;
        assert!(
            authorization.contains(
                "Signature=5d672d79c15b13162d9279b0855cfba6789a8edb4c82c400e06b5924a6f2b5d7"
            ),
            "{authorization}"
        );
    }

    #[test]
    fn wsse_dan_edgegrid_vektor_silang() {
        // Nilai diverifikasi silang dengan Python hashlib/hmac.
        let header = wsse_header(
            "user",
            "secret",
            b"0123456789abcdef",
            "2026-01-01T00:00:00Z",
        );
        assert!(
            header.contains("PasswordDigest=\"AHdjPQqhLugJUej2bfmGQqPj3Vo=\""),
            "{header}"
        );
        assert!(header.contains("Nonce=\"MDEyMzQ1Njc4OWFiY2RlZg==\""));

        let header = edgegrid_authorization(
            "GET",
            "https://akaa-baseurl-xxxxxxxxxxx-xxxxxxxxxxxxx.luna.akamaiapis.net/",
            b"",
            "akab-client-token-xxx-xxxxxxxxxxxxxxxx",
            "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx=",
            "akab-access-token-xxx-xxxxxxxxxxxxxxxx",
            "20140321T19:34:21+0000",
            "nonce-xx-xxxx-xxxx-xxxx-xxxxxxxxxxxx",
        );
        assert!(
            header.ends_with("signature=tL+y4hxyHxgWVD30X3pWnGKHcPzmrIF+LThiAOhMxYU="),
            "{header}"
        );
    }

    #[test]
    fn oauth2_url_form_dan_parse() {
        let auth = Auth::OAuth2 {
            grant: OAuth2Grant::AuthorizationCode,
            token_url: "https://idp.example/token".to_string(),
            auth_url: "https://idp.example/authorize".to_string(),
            client_id: "klien".to_string(),
            client_secret: "rahasia".to_string(),
            username: String::new(),
            password: String::new(),
            scope: "openid profile".to_string(),
            redirect_uri: "http://localhost:8765/callback".to_string(),
            access_token: String::new(),
            refresh_token: String::new(),
            authorization_code: String::new(),
        };
        let url = oauth2_authorize_url(&auth, "state1").expect("url");
        assert!(url.contains("response_type=code"));
        assert!(url.contains("client_id=klien"));
        assert!(url.contains("state=state1"));
        let form = oauth2_token_form(&auth, Some("kode123"), None);
        assert!(form.contains(&("grant_type".into(), "authorization_code".into())));
        assert!(form.contains(&("code".into(), "kode123".into())));
        let token = parse_oauth2_token_response(
            r#"{"access_token":"abc","refresh_token":"def","expires_in":3600,"token_type":"Bearer"}"#,
        )
        .expect("token");
        assert_eq!(token.access_token, "abc");
        assert_eq!(token.expires_in, Some(3600));
        assert!(parse_oauth2_token_response(r#"{"error":"invalid_grant"}"#).is_err());
    }

    #[test]
    fn editor_lines_roundtrip_semua_jenis() {
        let kinds = [
            "none",
            "inherit",
            "bearer",
            "basic",
            "api_key",
            "digest",
            "oauth1",
            "oauth2",
            "aws_sig_v4",
            "wsse",
            "edgegrid",
            "ntlm",
        ];
        for kind in kinds {
            let auth = auth_from_lines(kind, "username=u\npassword=p\ntoken=t\nkey=k\nvalue=v\nconsumer_key=ck\nconsumer_secret=cs\ntoken_secret=ts\ngrant=password\ntoken_url=https://idp/token\nclient_id=cid\naccess_key=ak\nsecret_key=sk\nregion=r\nservice=s\nclient_token=ct\naccess_token=at\ndomain=D");
            assert_eq!(auth.kind_name(), kind, "{kind}");
            let back = auth_from_lines(kind, &auth_to_lines(&auth));
            assert_eq!(back, auth, "{kind}");
        }
    }
}
