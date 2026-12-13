//! Mesin HTTP async berbasis reqwest + tokio.
//!
//! Pelajaran: `async fn` tidak berjalan sampai di-`.await`;
//! operator `?` meneruskan error ke pemanggil (pengganti try/catch);
//! `#[from]` di thiserror membuat konversi error otomatis.

use std::time::Instant;

use domain::models::{ApiRequest, ApiResponse, Header, Method};
use domain::ports::{HttpTransport, TransportError};

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("gagal mengirim request: {0}")]
    Http(#[from] reqwest::Error),
    #[error("header tidak valid: {0}")]
    InvalidHeader(String),
}

/// Kirim satu request dan ukur waktunya.
pub async fn send(request: &ApiRequest) -> Result<ApiResponse, EngineError> {
    let client = reqwest::Client::builder()
        .user_agent("nyawit-api/0.1")
        .build()?;

    let method = match request.method {
        Method::Get => reqwest::Method::GET,
        Method::Post => reqwest::Method::POST,
        Method::Put => reqwest::Method::PUT,
        Method::Patch => reqwest::Method::PATCH,
        Method::Delete => reqwest::Method::DELETE,
    };

    let mut builder = client.request(method, &request.url);
    for header in &request.headers {
        builder = builder.header(&header.name, &header.value);
    }
    if let Some(body) = &request.body {
        builder = builder.body(body.clone());
    }

    tracing::debug!(method = %request.method, url = %request.url, "mengirim request");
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

/// Mesin HTTP sebagai implementasi port domain `HttpTransport`.
#[derive(Debug, Default, Clone, Copy)]
pub struct HttpEngine;

impl HttpTransport for HttpEngine {
    async fn send(&self, request: &ApiRequest) -> Result<ApiResponse, TransportError> {
        send(request)
            .await
            .map_err(|e| TransportError(e.to_string()))
    }
}
