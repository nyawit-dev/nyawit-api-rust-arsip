//! Mesin HTTP async berbasis reqwest + tokio.
//!
//! Di sini auth diterapkan (termasuk handshake Digest/NTLM dan
//! pengambilan token `OAuth2`), query params digabung ke URL, cookie
//! jar dikirim/disimpan otomatis, redirect diikuti manual agar
//! cookie dan auth benar di tiap hop, dan semua jenis body (JSON,
//! raw, form, multipart file, GraphQL) dikirim. Proxy/CA/mTLS dari
//! Settings dibangun di `crate::tls`.

use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use domain::auth::{
    apply_auth_with_context, digest_authorization, hex_encode, parse_digest_challenge, url_parts,
    AuthContext,
};
use domain::contract::{HttpTransport, TransportError};
use domain::encoding::{encode_form, graphql_body, join_query};
use domain::models::{
    soap_action_header, ApiRequest, ApiResponse, Auth, FormValue, Header, Method, RequestBody,
    ResponseTiming, Settings,
};

use crate::storage::Storage;
use crate::tls::build_client_for_url_timed;
use crate::transport::timing::TimingRecorder;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("gagal mengirim request: {0}")]
    Http(#[from] reqwest::Error),
    #[error("gagal membaca file {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    #[error("{0}")]
    Config(String),
}

/// Kirim satu request dengan settings default.
pub async fn send(request: &ApiRequest) -> Result<ApiResponse, EngineError> {
    send_with_settings(request, &Settings::default()).await
}

/// Kirim satu request dan ukur waktunya.
pub async fn send_with_settings(
    request: &ApiRequest,
    settings: &Settings,
) -> Result<ApiResponse, EngineError> {
    let storage = Storage::open_default().ok();
    send_inner(request, settings, storage.as_ref()).await
}

#[allow(clippy::too_many_lines)]
async fn send_inner(
    request: &ApiRequest,
    settings: &Settings,
    storage: Option<&Storage>,
) -> Result<ApiResponse, EngineError> {
    let mut effective = request.clone();

    // OAuth2: pastikan access token segar sebelum kirim.
    if matches!(effective.auth, Auth::OAuth2 { .. }) {
        if let Some(token) =
            crate::oauth2::ensure_access_token(&effective.auth, settings, storage, false).await?
        {
            set_oauth2_access_token(&mut effective.auth, token);
        }
    }

    // Pengaturan per-request menimpa global (timeout di client).
    let mut owned_settings;
    let settings = if let Some(timeout) = effective.settings.timeout_secs {
        owned_settings = settings.clone();
        owned_settings.timeout_secs = timeout.max(1);
        &owned_settings
    } else {
        settings
    };
    let follow_redirects = effective
        .settings
        .follow_redirects
        .unwrap_or(settings.follow_redirects);
    let max_redirects = effective.settings.max_redirects.unwrap_or(10);
    let host = domain::cookies::split_url(&effective.url).map(|(_, host, _)| host);
    // Client per pengiriman dengan recorder fase koneksi
    // (DNS + TCP/TLS) untuk rincian Timeline response.
    let recorder = TimingRecorder::new();
    let client = build_client_for_url_timed(settings, &effective.url, recorder.clone())?;
    let _ = &host;

    let mut current_url = join_query(&effective.url, &effective.query_params);
    if effective.settings.url_encoding {
        current_url = encode_url(&current_url);
    }
    let mut current_method = effective.method;
    let mut prepared_body = prepare_body(&effective.body)?;
    let mut challenge_header: Option<Header> = None;
    let mut digest_tried = false;
    let mut ntlm_stage = 0u8;
    let mut oauth2_retried = false;
    let mut redirects = 0u32;
    let mut strip_auth = false;

    let started = Instant::now();
    let mut attempts = 0u32;
    loop {
        attempts += 1;
        recorder.begin_attempt();
        let attempt_started = Instant::now();
        let mut attempt = effective.clone();
        attempt.url.clone_from(&current_url);
        attempt.method = current_method;
        attempt.query_params.clear();
        let applied = apply_auth_with_context(&attempt, &auth_context());

        let mut builder = client.request(reqwest_method(current_method), &applied.url);
        let mut has_content_type = false;
        let mut has_cookie = false;
        for header in &effective.headers {
            if header.name.eq_ignore_ascii_case("content-type") {
                has_content_type = true;
            }
            if header.name.eq_ignore_ascii_case("cookie") {
                has_cookie = true;
            }
            if (challenge_header.is_some() || strip_auth)
                && header.name.eq_ignore_ascii_case("authorization")
            {
                continue;
            }
            builder = builder.header(&header.name, &header.value);
        }
        for header in &applied.headers {
            if (challenge_header.is_some() || strip_auth)
                && header.name.eq_ignore_ascii_case("authorization")
            {
                continue;
            }
            builder = builder.header(&header.name, &header.value);
        }
        // SOAP: header SOAPAction dari body bila belum ditulis manual.
        if let RequestBody::Soap { action, .. } = &effective.body {
            let manual = effective
                .headers
                .iter()
                .any(|h| h.name.eq_ignore_ascii_case("soapaction"));
            if !manual {
                let header = soap_action_header(action);
                builder = builder.header(&header.name, &header.value);
            }
        }
        if let Some(header) = &challenge_header {
            builder = builder.header(&header.name, &header.value);
            if matches!(effective.auth, Auth::Ntlm { .. }) {
                builder = builder.header("Connection", "keep-alive");
            }
        }
        if settings.cookies_enabled && !has_cookie {
            if let Some(storage) = storage {
                if let Ok(jar) = storage.load_cookies() {
                    if let Some(cookie) = jar.cookie_header(&current_url, crate::now_unix()) {
                        builder = builder.header("Cookie", cookie);
                    }
                }
            }
        }
        if !has_content_type {
            if let Some(content_type) = &prepared_body.content_type {
                builder = builder.header("Content-Type", content_type);
            }
        }
        if let Some(bytes) = &prepared_body.bytes {
            builder = builder.body(bytes.clone());
        }

        tracing::debug!(method = %current_method, url = %applied.url, "mengirim request");
        let response = builder.send().await?;
        // Header diterima: fase koneksi percobaan ini selesai,
        // sisanya menunggu byte pertama (TTFB) di luar koneksi.
        let headers_elapsed = attempt_started.elapsed();
        let connection = recorder.snapshot();
        let ttfb = headers_elapsed.saturating_sub(connection.connection_total);
        let status = response.status().as_u16();
        let headers: Vec<Header> = response
            .headers()
            .iter()
            .map(|(name, value)| {
                Header::new(
                    name.to_string(),
                    value.to_str().unwrap_or("<biner>").to_string(),
                )
            })
            .collect();
        let set_cookies: Vec<String> = response
            .headers()
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok().map(str::to_string))
            .collect();
        let download_started = Instant::now();
        let body = response.text().await?;
        let download = download_started.elapsed();

        if settings.cookies_enabled && !set_cookies.is_empty() {
            if let Some(storage) = storage {
                if let Ok(mut jar) = storage.load_cookies() {
                    for set_cookie in &set_cookies {
                        jar.store_set_cookie(set_cookie, &current_url, crate::now_unix());
                    }
                    jar.purge_expired(crate::now_unix());
                    let _ = storage.save_cookies(&jar);
                }
            }
        }

        let www_authenticate: Vec<String> = headers
            .iter()
            .filter(|header| header.name.eq_ignore_ascii_case("www-authenticate"))
            .map(|header| header.value.clone())
            .collect();

        // Digest: jawab challenge sekali.
        if status == 401 && !digest_tried {
            if let Auth::Digest { username, password } = &effective.auth {
                if let Some(challenge) = www_authenticate
                    .iter()
                    .find(|value| value.to_ascii_lowercase().starts_with("digest"))
                    .and_then(|value| parse_digest_challenge(value))
                {
                    let parts = url_parts(&current_url);
                    let uri = if parts.query.is_empty() {
                        parts.path.clone()
                    } else {
                        format!("{}?{}", parts.path, parts.query)
                    };
                    let cnonce = hex_encode(&random_bytes(8));
                    challenge_header = Some(Header::new(
                        "Authorization",
                        digest_authorization(
                            username,
                            password,
                            &current_method.to_string(),
                            &uri,
                            prepared_body.bytes.as_deref().unwrap_or_default(),
                            &challenge,
                            &cnonce,
                            1,
                        ),
                    ));
                    digest_tried = true;
                    continue;
                }
            }
        }

        // NTLM: Type 1 lalu Type 3 menjawab Type 2 (koneksi sama
        // lewat pool client + keep-alive).
        if status == 401 {
            if let Auth::Ntlm {
                username,
                password,
                domain,
            } = &effective.auth
            {
                let ntlm_value = www_authenticate.iter().find_map(|value| {
                    let lower = value.to_ascii_lowercase();
                    if lower.starts_with("ntlm") || lower.starts_with("negotiate") {
                        Some(value.clone())
                    } else {
                        None
                    }
                });
                if let Some(value) = ntlm_value {
                    if ntlm_stage == 0 {
                        challenge_header = Some(Header::new(
                            "Authorization",
                            format!("NTLM {}", domain::ntlm::type1_message(domain)),
                        ));
                        ntlm_stage = 1;
                        continue;
                    }
                    if ntlm_stage == 1 {
                        let encoded = value.split_once(' ').map_or("", |(_, rest)| rest.trim());
                        if let Some(challenge) = domain::ntlm::parse_type2(encoded) {
                            let filetime = u64::try_from(crate::now_unix() + 11_644_473_600)
                                .unwrap_or_default()
                                * 10_000_000;
                            let client_challenge: [u8; 8] =
                                random_bytes(8).try_into().unwrap_or([0; 8]);
                            challenge_header = Some(Header::new(
                                "Authorization",
                                format!(
                                    "NTLM {}",
                                    domain::ntlm::type3_message(
                                        username,
                                        password,
                                        domain,
                                        &challenge,
                                        filetime,
                                        client_challenge,
                                    )
                                ),
                            ));
                            ntlm_stage = 2;
                            continue;
                        }
                    }
                }
            }
        }

        // OAuth2 ditolak: refresh paksa sekali lalu ulangi.
        if status == 401 && !oauth2_retried && matches!(effective.auth, Auth::OAuth2 { .. }) {
            oauth2_retried = true;
            if let Ok(Some(token)) =
                crate::oauth2::ensure_access_token(&effective.auth, settings, storage, true).await
            {
                set_oauth2_access_token(&mut effective.auth, token);
                continue;
            }
        }

        // Redirect manual: cookie/auth dihitung ulang per hop.
        if follow_redirects && redirects < max_redirects {
            if let Some(location) = headers
                .iter()
                .find(|header| header.name.eq_ignore_ascii_case("location"))
                .map(|header| header.value.clone())
            {
                if [301, 302, 303, 307, 308].contains(&status) {
                    let next_url = resolve_url(&current_url, &location);
                    // Auth tidak diteruskan ke host lain kecuali
                    // per-request follow_auth_redirect diaktifkan.
                    if !effective.settings.follow_auth_redirect
                        && domain::cookies::split_url(&next_url).map(|(_, host, _)| host)
                            != domain::cookies::split_url(&current_url).map(|(_, host, _)| host)
                    {
                        strip_auth = true;
                    }
                    current_url = next_url;
                    if (status == 303 && current_method != Method::Head)
                        || ((status == 301 || status == 302) && current_method == Method::Post)
                    {
                        current_method = Method::Get;
                        prepared_body = PreparedBody::default();
                    }
                    challenge_header = None;
                    digest_tried = false;
                    ntlm_stage = 0;
                    redirects += 1;
                    continue;
                }
            }
        }

        let duration_ms = started.elapsed().as_millis();
        tracing::debug!(status, duration_ms, "response diterima");
        return Ok(ApiResponse {
            status,
            headers,
            size_bytes: body.len(),
            body,
            duration_ms,
            timing: Some(ResponseTiming {
                dns_ms: connection.dns.map(|elapsed| elapsed.as_millis()),
                connect_ms: connection.connect.map(|elapsed| elapsed.as_millis()),
                ttfb_ms: ttfb.as_millis(),
                download_ms: download.as_millis(),
                total_ms: duration_ms,
                attempts,
            }),
        });
    }
}

/// Percent-encode karakter yang tidak aman di URL (spasi,
/// non-ASCII, kontrol) tanpa menyentuh struktur/escape yang ada.
fn encode_url(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for byte in url.bytes() {
        match byte {
            b' ' => out.push_str("%20"),
            0x21..=0x7e => out.push(byte as char),
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

fn set_oauth2_access_token(auth: &mut Auth, token: String) {
    if let Auth::OAuth2 { access_token, .. } = auth {
        *access_token = token;
    }
}

fn reqwest_method(method: Method) -> reqwest::Method {
    match method {
        Method::Get => reqwest::Method::GET,
        Method::Post => reqwest::Method::POST,
        Method::Put => reqwest::Method::PUT,
        Method::Patch => reqwest::Method::PATCH,
        Method::Delete => reqwest::Method::DELETE,
        Method::Head => reqwest::Method::HEAD,
        Method::Options => reqwest::Method::OPTIONS,
    }
}

/// Selesaikan URL redirect relatif terhadap URL sekarang.
fn resolve_url(base: &str, location: &str) -> String {
    if location.contains("://") {
        return location.to_string();
    }
    let parts = url_parts(base);
    let origin = format!("{}://{}", parts.scheme, parts.host_header());
    if let Some(rest) = location.strip_prefix("//") {
        return format!("{}://{rest}", parts.scheme);
    }
    if location.starts_with('/') {
        return format!("{origin}{location}");
    }
    let directory = parts
        .path
        .rfind('/')
        .map_or("/", |index| &parts.path[..=index]);
    format!("{origin}{directory}{location}")
}

/// Konteks signing dari jam sistem + nonce acak ringan (bukan untuk
/// kunci; hanya nonce/cnonce).
pub fn auth_context() -> AuthContext {
    let now = chrono::Utc::now();
    let nonce_bytes = random_bytes(16);
    AuthContext {
        unix_timestamp: now.timestamp(),
        rfc3339: now.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        amz_datetime: now.format("%Y%m%dT%H%M%SZ").to_string(),
        edgegrid_timestamp: now.format("%Y%m%dT%H:%M:%S+0000").to_string(),
        nonce: hex_encode(&nonce_bytes),
        nonce_bytes,
    }
}

fn random_bytes(count: usize) -> Vec<u8> {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos())
        ^ (u128::from(std::process::id()) << 64);
    let mut state = u64::try_from(seed & 0xffff_ffff_ffff_ffff).unwrap_or(0x9e37_79b9_7f4a_7c15)
        ^ u64::try_from(seed >> 64).unwrap_or(0);
    if state == 0 {
        state = 0x9e37_79b9_7f4a_7c15;
    }
    (0..count)
        .map(|_| {
            // xorshift64*
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            u8::try_from((state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 56) & 0xff)
                .unwrap_or_default()
        })
        .collect()
}

#[derive(Default)]
struct PreparedBody {
    bytes: Option<Vec<u8>>,
    content_type: Option<String>,
}

fn prepare_body(body: &RequestBody) -> Result<PreparedBody, EngineError> {
    Ok(match body {
        RequestBody::None => PreparedBody::default(),
        RequestBody::Json(text) => PreparedBody {
            bytes: Some(text.as_bytes().to_vec()),
            content_type: Some("application/json".to_string()),
        },
        RequestBody::Raw { content_type, text } => PreparedBody {
            bytes: Some(text.as_bytes().to_vec()),
            content_type: Some(content_type.clone()),
        },
        RequestBody::FormUrlEncoded(rows) => PreparedBody {
            bytes: Some(encode_form(rows).into_bytes()),
            content_type: Some("application/x-www-form-urlencoded".to_string()),
        },
        RequestBody::GraphQl { query, variables } => PreparedBody {
            bytes: Some(graphql_body(query, variables).into_bytes()),
            content_type: Some("application/json".to_string()),
        },
        RequestBody::Xml(text) => PreparedBody {
            bytes: Some(text.as_bytes().to_vec()),
            content_type: Some("text/xml; charset=utf-8".to_string()),
        },
        RequestBody::Soap { envelope, .. } => PreparedBody {
            bytes: Some(envelope.as_bytes().to_vec()),
            content_type: Some("text/xml; charset=utf-8".to_string()),
        },
        RequestBody::Sparql(text) => PreparedBody {
            bytes: Some(text.as_bytes().to_vec()),
            content_type: Some("application/sparql-query".to_string()),
        },
        RequestBody::Binary { path, content_type } => PreparedBody {
            bytes: Some(std::fs::read(path).map_err(|source| EngineError::ReadFile {
                path: path.clone(),
                source,
            })?),
            content_type: Some(content_type.clone()),
        },
        RequestBody::Multipart(fields) => {
            let boundary = format!(
                "----NyawitApiBoundary{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or_default(|d| d.as_nanos())
            );
            PreparedBody {
                bytes: Some(build_multipart(fields, &boundary)?),
                content_type: Some(format!("multipart/form-data; boundary={boundary}")),
            }
        }
    })
}

/// Susun body multipart/form-data manual (teks + file) supaya tidak
/// butuh fitur tambahan reqwest dan mudah diaudit.
fn build_multipart(
    fields: &[domain::models::FormField],
    boundary: &str,
) -> Result<Vec<u8>, EngineError> {
    let mut out: Vec<u8> = Vec::new();
    for field in fields.iter().filter(|f| f.enabled) {
        out.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        match &field.value {
            FormValue::Text { value } => {
                out.extend_from_slice(
                    format!(
                        "Content-Disposition: form-data; name=\"{}\"\r\n\r\n{}\r\n",
                        field.name, value
                    )
                    .as_bytes(),
                );
            }
            FormValue::File { path } => {
                let bytes = std::fs::read(path).map_err(|source| EngineError::ReadFile {
                    path: path.clone(),
                    source,
                })?;
                let filename = Path::new(path)
                    .file_name()
                    .map_or_else(|| "file".to_string(), |n| n.to_string_lossy().into_owned());
                out.extend_from_slice(
                    format!(
                        "Content-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
                        field.name,
                        filename,
                        guess_content_type(path)
                    )
                    .as_bytes(),
                );
                out.extend_from_slice(&bytes);
                out.extend_from_slice(b"\r\n");
            }
        }
    }
    out.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    Ok(out)
}

fn guess_content_type(path: &str) -> &'static str {
    match Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("pdf") => "application/pdf",
        Some("txt" | "md") => "text/plain",
        Some("csv") => "text/csv",
        _ => "application/octet-stream",
    }
}

/// Implementasi contract domain `HttpTransport` berbasis reqwest
/// (setara `class ReqwestHttpTransport : HttpTransport` di Kotlin).
#[derive(Debug, Default, Clone, Copy)]
pub struct ReqwestHttpTransport;

/// Nama lama, dipertahankan sebagai alias.
pub type HttpEngine = ReqwestHttpTransport;

impl HttpTransport for ReqwestHttpTransport {
    async fn send(&self, request: &ApiRequest) -> Result<ApiResponse, TransportError> {
        send(request)
            .await
            .map_err(|e| TransportError(e.to_string()))
    }

    async fn send_with_settings(
        &self,
        request: &ApiRequest,
        settings: &Settings,
    ) -> Result<ApiResponse, TransportError> {
        send_with_settings(request, settings)
            .await
            .map_err(|e| TransportError(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::models::FormField;

    #[test]
    fn multipart_terbentuk_benar() {
        let fields = vec![
            FormField::text("nama", "sawit"),
            FormField {
                name: "mati".to_string(),
                value: FormValue::Text {
                    value: "x".to_string(),
                },
                enabled: false,
            },
        ];
        let body = build_multipart(&fields, "BATAS").expect("multipart");
        let text = String::from_utf8(body).expect("utf8");
        assert!(text.contains("--BATAS\r\nContent-Disposition: form-data; name=\"nama\""));
        assert!(text.contains("sawit\r\n--BATAS--\r\n"));
        assert!(!text.contains("mati"));
    }

    #[test]
    fn encode_url_aman() {
        assert_eq!(
            encode_url("https://a.b/x y?q=é&z=%20"),
            "https://a.b/x%20y?q=%C3%A9&z=%20"
        );
    }

    #[tokio::test]
    async fn timing_fase_tercatat_dari_server_lokal() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        std::thread::spawn(move || {
            if let Ok((mut socket, _)) = listener.accept() {
                let mut buffer = [0u8; 8192];
                let _ = socket.read(&mut buffer);
                // Jeda sebelum header: harus terbaca sebagai TTFB,
                // bukan fase koneksi.
                std::thread::sleep(std::time::Duration::from_millis(40));
                let body = "{\"ok\":true}";
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes());
            }
        });
        let request = ApiRequest::new("timing", Method::Get, format!("http://{addr}/halo"));
        let settings = Settings {
            cookies_enabled: false,
            ..Settings::default()
        };
        let response = send_inner(&request, &settings, None)
            .await
            .expect("kirim ke server lokal");
        assert_eq!(response.status, 200);
        let timing = response.timing.expect("timing tercatat");
        assert_eq!(timing.attempts, 1);
        assert_eq!(timing.total_ms, response.duration_ms);
        // Host IP langsung: tidak ada resolusi DNS.
        assert_eq!(timing.dns_ms, None);
        assert!(timing.connect_ms.is_some(), "fase koneksi tercatat");
        assert!(
            timing.ttfb_ms >= 30,
            "jeda server 40ms terbaca sebagai TTFB, dapat {}ms",
            timing.ttfb_ms
        );
        assert!(timing.total_ms >= timing.ttfb_ms);
    }

    #[test]
    fn redirect_relatif_terselesaikan() {
        assert_eq!(resolve_url("https://a.b/x/y?q=1", "/z"), "https://a.b/z");
        assert_eq!(resolve_url("https://a.b/x/y", "z"), "https://a.b/x/z");
        assert_eq!(
            resolve_url("https://a.b/x/y", "https://c.d/w"),
            "https://c.d/w"
        );
    }
}
