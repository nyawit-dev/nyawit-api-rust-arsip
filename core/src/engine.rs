//! Mesin HTTP async berbasis reqwest + tokio.
//!
//! Di sini auth diterapkan, query params digabung ke URL, dan semua
//! jenis body (JSON, raw, form, multipart file, GraphQL) dikirim.
//! Settings mengendalikan timeout, redirect, dan verifikasi TLS.

use std::path::Path;
use std::time::{Duration, Instant};

use domain::auth::apply_auth;
use domain::encoding::{encode_form, graphql_body, join_query};
use domain::models::{ApiRequest, ApiResponse, FormValue, Header, Method, RequestBody, Settings};
use domain::ports::{HttpTransport, TransportError};

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("gagal mengirim request: {0}")]
    Http(#[from] reqwest::Error),
    #[error("gagal membaca file upload {path}: {source}")]
    UploadFile {
        path: String,
        source: std::io::Error,
    },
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
    let mut builder = reqwest::Client::builder()
        .user_agent("nyawit-api/0.2")
        .timeout(Duration::from_secs(settings.timeout_secs.max(1)))
        .danger_accept_invalid_certs(!settings.verify_tls);
    if !settings.follow_redirects {
        builder = builder.redirect(reqwest::redirect::Policy::none());
    }
    let client = builder.build()?;

    let method = match request.method {
        Method::Get => reqwest::Method::GET,
        Method::Post => reqwest::Method::POST,
        Method::Put => reqwest::Method::PUT,
        Method::Patch => reqwest::Method::PATCH,
        Method::Delete => reqwest::Method::DELETE,
        Method::Head => reqwest::Method::HEAD,
        Method::Options => reqwest::Method::OPTIONS,
    };

    // Query params dari tab Params digabung, lalu auth (API key query
    // menempel terakhir supaya tidak tertimpa sinkronisasi params).
    let url_with_params = join_query(&request.url, &request.query_params);
    let mut effective = request.clone();
    effective.url = url_with_params;
    let applied = apply_auth(&effective);

    let mut builder = client.request(method, &applied.url);
    let mut has_content_type = false;
    for header in request.headers.iter().chain(applied.headers.iter()) {
        if header.name.eq_ignore_ascii_case("content-type") {
            has_content_type = true;
        }
        builder = builder.header(&header.name, &header.value);
    }

    builder = attach_body(builder, &request.body, has_content_type)?;

    tracing::debug!(method = %request.method, url = %applied.url, "mengirim request");
    let started = Instant::now();
    let response = builder.send().await?;
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| {
            Header::new(
                name.to_string(),
                value.to_str().unwrap_or("<biner>").to_string(),
            )
        })
        .collect();
    let body = response.text().await?;
    let duration_ms = started.elapsed().as_millis();

    tracing::debug!(status, duration_ms, "response diterima");
    Ok(ApiResponse {
        status,
        headers,
        size_bytes: body.len(),
        body,
        duration_ms,
    })
}

fn attach_body(
    builder: reqwest::RequestBuilder,
    body: &RequestBody,
    has_content_type: bool,
) -> Result<reqwest::RequestBuilder, EngineError> {
    let with_type = |builder: reqwest::RequestBuilder, content_type: &str| {
        if has_content_type {
            builder
        } else {
            builder.header("Content-Type", content_type)
        }
    };
    Ok(match body {
        RequestBody::None => builder,
        RequestBody::Json(text) => with_type(builder, "application/json").body(text.clone()),
        RequestBody::Raw { content_type, text } => {
            with_type(builder, content_type).body(text.clone())
        }
        RequestBody::FormUrlEncoded(rows) => {
            with_type(builder, "application/x-www-form-urlencoded").body(encode_form(rows))
        }
        RequestBody::GraphQl { query, variables } => {
            with_type(builder, "application/json").body(graphql_body(query, variables))
        }
        RequestBody::Multipart(fields) => {
            let boundary = format!(
                "----NyawitApiBoundary{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or_default(|d| d.as_nanos())
            );
            let payload = build_multipart(fields, &boundary)?;
            builder
                .header(
                    "Content-Type",
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(payload)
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
                let bytes = std::fs::read(path).map_err(|source| EngineError::UploadFile {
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

/// Mesin HTTP sebagai implementasi port domain `HttpTransport`.
#[derive(Debug, Default, Clone, Copy)]
pub struct HttpEngine;

impl HttpTransport for HttpEngine {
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
}
