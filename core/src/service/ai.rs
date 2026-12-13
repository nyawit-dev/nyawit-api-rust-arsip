//! Klien HTTP asisten AI (batch 7): chat completions
//! `OpenAI`-compatible + tes koneksi (`GET /models`). API key
//! hanya masuk header Authorization saat kirim; error dan log
//! selalu melewati `redact_secret` agar key tidak bocor.

use std::time::Duration;

use domain::ai::{build_chat_request, parse_chat_response, redact_secret, AiMessage, AiProvider};

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("nyawit-api")
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|error| error.to_string())
}

/// Kirim chat completions, kembalikan teks balasan asisten.
pub async fn chat_completion(
    provider: &AiProvider,
    messages: &[AiMessage],
) -> Result<String, String> {
    let request = build_chat_request(provider, messages)?;
    let mut builder = client()?.post(&request.url).body(request.body_json.clone());
    for (name, value) in &request.headers {
        builder = builder.header(name, value);
    }
    let response = builder.send().await.map_err(|error| {
        redact_secret(&format!("panggilan AI gagal: {error}"), &provider.api_key)
    })?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| redact_secret(&error.to_string(), &provider.api_key))?;
    if !status.is_success() {
        let detail =
            parse_chat_response(&body).unwrap_or_else(|_| body.chars().take(300).collect());
        return Err(redact_secret(
            &format!("penyedia AI menjawab {status}: {detail}"),
            &provider.api_key,
        ));
    }
    parse_chat_response(&body).map_err(|error| redact_secret(&error, &provider.api_key))
}

/// Tes koneksi: `GET /models` dengan key bila ada; kembalikan
/// jumlah model yang dilaporkan penyedia.
pub async fn test_connection(provider: &AiProvider) -> Result<usize, String> {
    if provider.endpoint.trim().is_empty() {
        return Err("endpoint AI kosong; isi di Preferences > AI".to_string());
    }
    let mut builder = client()?.get(provider.models_url());
    if !provider.api_key.trim().is_empty() {
        builder = builder.header(
            "Authorization",
            format!("Bearer {}", provider.api_key.trim()),
        );
    }
    let response = builder.send().await.map_err(|error| {
        redact_secret(&format!("tes koneksi AI gagal: {error}"), &provider.api_key)
    })?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| redact_secret(&error.to_string(), &provider.api_key))?;
    if !status.is_success() {
        return Err(redact_secret(
            &format!(
                "penyedia AI menjawab {status}: {}",
                body.chars().take(300).collect::<String>()
            ),
            &provider.api_key,
        ));
    }
    let value: serde_json::Value = serde_json::from_str(&body)
        .map_err(|error| format!("respons /models bukan JSON: {error}"))?;
    Ok(value
        .get("data")
        .and_then(serde_json::Value::as_array)
        .map_or(0, Vec::len))
}

/// Versi blocking untuk GUI/CLI sinkron (runtime tokio sekali
/// pakai, seperti jalur scripting).
pub fn chat_completion_blocking(
    provider: &AiProvider,
    messages: &[AiMessage],
) -> Result<String, String> {
    let provider = provider.clone();
    let messages = messages.to_vec();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?;
        runtime.block_on(chat_completion(&provider, &messages))
    })
    .join()
    .map_err(|_| "thread AI panik".to_string())?
}

pub fn test_connection_blocking(provider: &AiProvider) -> Result<usize, String> {
    let provider = provider.clone();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?;
        runtime.block_on(test_connection(&provider))
    })
    .join()
    .map_err(|_| "thread AI panik".to_string())?
}

/// Ambil teks dari URL (sinkronisasi `OpenAPI` dari URL).
pub fn fetch_text_blocking(url: &str) -> Result<String, String> {
    let url = url.to_string();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?;
        runtime.block_on(async move {
            let response = client()?
                .get(&url)
                .send()
                .await
                .map_err(|error| format!("ambil {url} gagal: {error}"))?;
            if !response.status().is_success() {
                return Err(format!("ambil {url}: HTTP {}", response.status()));
            }
            response
                .text()
                .await
                .map_err(|error| format!("baca {url} gagal: {error}"))
        })
    })
    .join()
    .map_err(|_| "thread unduh panik".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Server mock sekali-jawab: catat request, balas JSON.
    fn mock_server(response_body: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock");
        let port = listener.local_addr().expect("addr").port();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buffer = [0_u8; 8192];
            let read = stream.read(&mut buffer).expect("baca request");
            let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response_body.len(),
                response_body
            );
            stream.write_all(response.as_bytes()).expect("balas");
            request
        });
        (format!("http://127.0.0.1:{port}/v1"), handle)
    }

    #[test]
    fn chat_ke_mock_dan_key_tidak_bocor_di_error() {
        let (endpoint, handle) =
            mock_server(r#"{"choices":[{"message":{"content":"halo dari mock"}}]}"#);
        let provider = AiProvider {
            endpoint,
            model: "model-mock".to_string(),
            api_key: "sk-mock-rahasia".to_string(),
        };
        let reply =
            chat_completion_blocking(&provider, &[AiMessage::user("hai")]).expect("chat mock");
        assert_eq!(reply, "halo dari mock");
        let request = handle.join().expect("thread mock");
        assert!(request.contains("POST /v1/chat/completions"), "{request}");
        assert!(
            request.contains("authorization: Bearer sk-mock-rahasia")
                || request.contains("Authorization: Bearer sk-mock-rahasia")
        );
        assert!(request.contains("model-mock"));

        // Endpoint mati: error tidak memuat key.
        let dead = AiProvider {
            endpoint: "http://127.0.0.1:9/v1".to_string(),
            model: "x".to_string(),
            api_key: "sk-mock-rahasia".to_string(),
        };
        let error =
            chat_completion_blocking(&dead, &[AiMessage::user("hai")]).expect_err("harus gagal");
        assert!(!error.contains("sk-mock-rahasia"), "{error}");
    }

    #[test]
    fn tes_koneksi_ke_mock_models() {
        let (endpoint, handle) = mock_server(r#"{"data":[{"id":"a"},{"id":"b"}]}"#);
        let provider = AiProvider {
            endpoint,
            model: "a".to_string(),
            api_key: String::new(),
        };
        assert_eq!(test_connection_blocking(&provider).expect("tes"), 2);
        let request = handle.join().expect("thread mock");
        assert!(request.contains("GET /v1/models"), "{request}");
    }
}
