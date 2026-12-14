//! Klien Server-Sent Events: GET streaming `text/event-stream`
//! dengan parser inkremental domain. Auth/headers request ikut,
//! proxy/CA/mTLS dari Settings dipakai lewat client yang sama
//! dengan mesin HTTP.

use domain::auth::apply_auth_with_context;
use domain::contract::{SseTransport, TransportError};
use domain::models::{ApiRequest, Method, Settings};
use domain::sse::{SseEvent, SseParser};
use futures_util::StreamExt;

use crate::engine::auth_context;
use crate::tls::build_streaming_client_for_url;

/// Stream SSE dan panggil `on_event` untuk tiap event.
/// Berhenti setelah `max_events` (bila diisi) atau stream selesai.
/// Mengembalikan jumlah event yang diterima.
pub async fn stream_sse<F>(
    request: &ApiRequest,
    settings: &Settings,
    max_events: Option<usize>,
    on_event: F,
) -> Result<usize, String>
where
    F: FnMut(&SseEvent),
{
    stream_sse_cancellable(request, settings, max_events, None, on_event).await
}

/// Seperti `stream_sse`, tetapi berhenti di chunk berikutnya
/// bila flag `stop` diset (tombol Berhenti di GUI).
pub async fn stream_sse_cancellable<F>(
    request: &ApiRequest,
    settings: &Settings,
    max_events: Option<usize>,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    mut on_event: F,
) -> Result<usize, String>
where
    F: FnMut(&SseEvent),
{
    // Tanpa timeout total: stream SSE berumur panjang, berhenti
    // lewat flag `stop` / stream selesai / max_events.
    let client =
        build_streaming_client_for_url(settings, &request.url).map_err(|e| e.to_string())?;
    let applied = apply_auth_with_context(request, &auth_context());
    let mut builder = client
        .request(reqwest::Method::GET, &applied.url)
        .header("Accept", "text/event-stream")
        .header("Cache-Control", "no-cache");
    for header in request.headers.iter().chain(applied.headers.iter()) {
        if header.name.eq_ignore_ascii_case("accept") {
            continue;
        }
        builder = builder.header(&header.name, &header.value);
    }
    let response = builder
        .send()
        .await
        .map_err(|error| format!("gagal membuka stream SSE: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(format!(
            "stream SSE ditolak: HTTP {} {}",
            status.as_u16(),
            body.chars().take(200).collect::<String>()
        ));
    }
    let mut parser = SseParser::new();
    let mut count = 0usize;
    let mut stream = response.bytes_stream();
    loop {
        // Flag stop diperiksa sambil menunggu chunk, jadi stream
        // yang sedang idle pun berhenti segera saat tombol
        // Berhenti ditekan (bukan menunggu event berikutnya).
        let chunk = tokio::select! {
            biased;
            () = wait_stop(stop.as_ref()) => return Ok(count),
            chunk = stream.next() => chunk,
        };
        let Some(chunk) = chunk else { break };
        let chunk = chunk.map_err(|error| format!("stream SSE terputus: {error}"))?;
        for event in parser.feed_bytes(&chunk) {
            count += 1;
            on_event(&event);
            if max_events.is_some_and(|max| count >= max) {
                return Ok(count);
            }
        }
    }
    for event in parser.finish() {
        count += 1;
        on_event(&event);
        if max_events.is_some_and(|max| count >= max) {
            break;
        }
    }
    Ok(count)
}

/// Selesai bila flag stop diset; menunggu selamanya bila tanpa
/// flag (cabang `select!` tidak pernah menang).
async fn wait_stop(stop: Option<&std::sync::Arc<std::sync::atomic::AtomicBool>>) {
    let Some(flag) = stop else {
        std::future::pending::<()>().await;
        return;
    };
    while !flag.load(std::sync::atomic::Ordering::Relaxed) {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

/// Kumpulkan event SSE ke Vec (CLI/tes).
pub async fn collect_sse(
    request: &ApiRequest,
    settings: &Settings,
    max_events: Option<usize>,
) -> Result<Vec<SseEvent>, String> {
    let mut events = Vec::new();
    stream_sse(request, settings, max_events, |event| {
        events.push(event.clone());
    })
    .await?;
    Ok(events)
}

/// Request SSE sederhana dari URL + header.
pub fn sse_request(url: impl Into<String>, headers: Vec<domain::models::Header>) -> ApiRequest {
    let mut request = ApiRequest::new("sse", Method::Get, url);
    request.headers = headers;
    request
}

/// Implementasi contract domain `SseTransport` berbasis reqwest.
#[derive(Debug, Default, Clone, Copy)]
pub struct ReqwestSseTransport;

impl SseTransport for ReqwestSseTransport {
    async fn collect(
        &self,
        request: &ApiRequest,
        settings: &Settings,
        max_events: usize,
    ) -> Result<Vec<SseEvent>, TransportError> {
        collect_sse(request, settings, Some(max_events))
            .await
            .map_err(TransportError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Server HTTP mentah yang mengirim 3 event SSE lalu tutup.
    fn sse_server() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        std::thread::spawn(move || {
            if let Ok((mut socket, _)) = listener.accept() {
                let mut buffer = [0u8; 2048];
                let _ = socket.read(&mut buffer);
                let body = ": heartbeat\nid: 1\nevent: pesan\ndata: halo\n\n\
                            id: 2\ndata: {\"n\":2}\n\ndata: terakhir\n\n";
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\
                     Cache-Control: no-cache\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes());
            }
        });
        format!("http://{addr}/events")
    }

    #[tokio::test]
    async fn stream_sse_lokal() {
        let url = sse_server();
        let events = collect_sse(&sse_request(url, Vec::new()), &Settings::default(), None)
            .await
            .expect("sse");
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].name(), "pesan");
        assert_eq!(events[0].data, "halo");
        assert_eq!(events[1].id.as_deref(), Some("2"));
        assert_eq!(events[2].data, "terakhir");
    }

    #[tokio::test]
    async fn stream_sse_berhenti_saat_idle() {
        // Server mengirim satu event lalu diam; flag stop harus
        // mengakhiri stream tanpa menunggu event berikutnya.
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        std::thread::spawn(move || {
            if let Ok((mut socket, _)) = listener.accept() {
                let mut buffer = [0u8; 2048];
                let _ = socket.read(&mut buffer);
                let _ = socket.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n\
                      data: satu\n\n",
                );
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
        });
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_in_callback = stop.clone();
        let count = tokio::time::timeout(
            std::time::Duration::from_secs(3),
            stream_sse_cancellable(
                &sse_request(format!("http://{addr}/events"), Vec::new()),
                &Settings::default(),
                None,
                Some(stop),
                move |_event| {
                    stop_in_callback.store(true, std::sync::atomic::Ordering::Relaxed);
                },
            ),
        )
        .await
        .expect("tidak menggantung")
        .expect("sse berhenti bersih");
        assert_eq!(count, 1);
    }

    #[tokio::test]
    async fn stream_sse_batas_event() {
        let url = sse_server();
        let events = collect_sse(&sse_request(url, Vec::new()), &Settings::default(), Some(2))
            .await
            .expect("sse");
        assert_eq!(events.len(), 2);
    }
}
