//! Server HTTP mock kecil (`std::net::TcpListener`, satu thread
//! accept dan thread per koneksi): cukup untuk mock lokal tanpa
//! menarik framework server. Route/matcher dari model domain;
//! log request dibagikan ke GUI/CLI lewat `Arc<Mutex<...>>`.

use std::fmt::Write as _;
use std::io::{Read, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use domain::mock::{IncomingMockRequest, MockLogEntry, MockServerConfig};
use domain::models::{Header, KeyValue};

/// Handle mock server berjalan: alamat terikat, log, stop.
pub struct MockServerHandle {
    pub name: String,
    pub port: u16,
    log: Arc<Mutex<Vec<MockLogEntry>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl MockServerHandle {
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn log(&self) -> Vec<MockLogEntry> {
        self.log.lock().map_or_default(|log| log.clone())
    }

    pub fn is_running(&self) -> bool {
        !self.stop.load(Ordering::Relaxed)
    }

    /// Berhenti menerima koneksi baru (thread accept keluar
    /// pada poll berikutnya, maks ~100 ms).
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for MockServerHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Jalankan mock server pada `host:port` (port 0 = bebas,
/// untuk tes). Error bila port dipakai.
pub fn start_mock_server(config: MockServerConfig, host: &str) -> Result<MockServerHandle, String> {
    let listener = TcpListener::bind((host, config.port)).map_err(|e| {
        format!(
            "mock {} gagal bind {host}:{}: {e}",
            config.name, config.port
        )
    })?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let log = Arc::new(Mutex::new(Vec::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let thread_log = Arc::clone(&log);
    let thread_stop = Arc::clone(&stop);
    let name = config.name.clone();
    let thread = std::thread::spawn(move || {
        while !thread_stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let config = config.clone();
                    let log = Arc::clone(&thread_log);
                    std::thread::spawn(move || handle_connection(stream, &config, &log));
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(_) => break,
            }
        }
    });
    Ok(MockServerHandle {
        name,
        port,
        log,
        stop,
        thread: Some(thread),
    })
}

fn handle_connection(
    mut stream: TcpStream,
    config: &MockServerConfig,
    log: &Arc<Mutex<Vec<MockLogEntry>>>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let Some(request) = read_request(&mut stream) else {
        return;
    };
    let matched = config.match_route(&request);
    let (status, headers, body, delay_ms, route_name) = match matched {
        Some(route) => (
            route.response.status,
            route.response.headers.clone(),
            route.response.body.clone(),
            route.response.delay_ms,
            route.name.clone(),
        ),
        None => (
            404,
            vec![Header::new("Content-Type", "application/json")],
            format!(
                "{{\"error\":\"tidak ada route mock untuk {} {}\"}}",
                request.method, request.path
            ),
            0,
            String::new(),
        ),
    };
    if delay_ms > 0 {
        std::thread::sleep(Duration::from_millis(delay_ms.min(60_000)));
    }
    if let Ok(mut entries) = log.lock() {
        entries.push(MockLogEntry {
            at: crate::now_timestamp(),
            method: request.method.clone(),
            path: request.path.clone(),
            matched_route: route_name,
            status,
        });
        if entries.len() > 500 {
            let excess = entries.len() - 500;
            entries.drain(..excess);
        }
    }
    let reason = reason_phrase(status);
    let mut response = format!("HTTP/1.1 {status} {reason}\r\n");
    let mut has_content_type = false;
    for header in &headers {
        if header.name.eq_ignore_ascii_case("content-length")
            || header.name.eq_ignore_ascii_case("connection")
        {
            continue;
        }
        if header.name.eq_ignore_ascii_case("content-type") {
            has_content_type = true;
        }
        let _ = write!(response, "{}: {}\r\n", header.name, header.value);
    }
    if !has_content_type {
        response.push_str("Content-Type: application/json\r\n");
    }
    let _ = write!(
        response,
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    if request.method != "HEAD" {
        let _ = stream.write_all(body.as_bytes());
    }
    let _ = stream.flush();
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        422 => "Unprocessable Entity",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Mock",
    }
}

/// Baca request HTTP/1.1: request line + header + body
/// (Content-Length; chunked di-decode sederhana).
fn read_request(stream: &mut TcpStream) -> Option<IncomingMockRequest> {
    let mut buffer: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(position) = find_subslice(&buffer, b"\r\n\r\n") {
            break position + 4;
        }
        if buffer.len() > 64 * 1024 {
            return None;
        }
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&buffer[..header_end]).into_owned();
    let mut lines = head.lines();
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_ascii_uppercase();
    let target = parts.next()?.to_string();
    let mut headers = Vec::new();
    let mut content_length = 0usize;
    let mut chunked = false;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            let name = name.trim().to_string();
            let value = value.trim().to_string();
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.parse().unwrap_or(0);
            }
            if name.eq_ignore_ascii_case("transfer-encoding")
                && value.to_ascii_lowercase().contains("chunked")
            {
                chunked = true;
            }
            headers.push(Header::new(name, value));
        }
    }
    let mut body_bytes = buffer[header_end..].to_vec();
    if chunked {
        // Baca sampai chunk penutup 0\r\n\r\n terlihat.
        while find_subslice(&body_bytes, b"\r\n0\r\n\r\n").is_none()
            && !body_bytes.starts_with(b"0\r\n\r\n")
            && body_bytes.len() < 4 * 1024 * 1024
        {
            let read = stream.read(&mut chunk).ok()?;
            if read == 0 {
                break;
            }
            body_bytes.extend_from_slice(&chunk[..read]);
        }
        body_bytes = decode_chunked(&body_bytes);
    } else {
        while body_bytes.len() < content_length && body_bytes.len() < 16 * 1024 * 1024 {
            let read = stream.read(&mut chunk).ok()?;
            if read == 0 {
                break;
            }
            body_bytes.extend_from_slice(&chunk[..read]);
        }
        body_bytes.truncate(content_length);
    }
    let (path, query_text) = match target.split_once('?') {
        Some((path, query)) => (path.to_string(), query.to_string()),
        None => (target, String::new()),
    };
    let query = query_text
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            KeyValue::new(percent_decode(key), percent_decode(value))
        })
        .collect();
    Some(IncomingMockRequest {
        method,
        path: percent_decode(&path),
        query,
        headers,
        body: String::from_utf8_lossy(&body_bytes).into_owned(),
    })
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn decode_chunked(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = bytes;
    while let Some(line_end) = find_subslice(rest, b"\r\n") {
        let size_text = String::from_utf8_lossy(&rest[..line_end]).into_owned();
        let size = usize::from_str_radix(size_text.trim().split(';').next().unwrap_or("0"), 16)
            .unwrap_or(0);
        if size == 0 {
            break;
        }
        let start = line_end + 2;
        let end = (start + size).min(rest.len());
        out.extend_from_slice(&rest[start..end]);
        if end + 2 > rest.len() {
            break;
        }
        rest = &rest[end + 2..];
    }
    out
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
            if let Ok(value) = u8::from_str_radix(hex, 16) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(if bytes[index] == b'+' {
            b' '
        } else {
            bytes[index]
        });
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::mock::{MockMatcher, MockResponseSpec, MockRoute};
    use domain::models::Method;

    fn config() -> MockServerConfig {
        MockServerConfig {
            name: "uji".to_string(),
            port: 0,
            source_collection: String::new(),
            routes: vec![MockRoute {
                name: "produk".to_string(),
                matcher: MockMatcher {
                    method: Some(Method::Get),
                    path: "/produk/{id}".to_string(),
                    ..MockMatcher::default()
                },
                response: MockResponseSpec {
                    status: 200,
                    headers: vec![Header::new("X-Mock", "ya")],
                    body: "{\"id\":42}".to_string(),
                    delay_ms: 0,
                },
            }],
        }
    }

    fn http_get(port: u16, path: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        stream
            .write_all(
                format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .expect("write");
        let mut response = String::new();
        stream.read_to_string(&mut response).expect("read");
        response
    }

    #[test]
    fn server_lokal_melayani_route_dan_404() {
        let server = start_mock_server(config(), "127.0.0.1").expect("start");
        let response = http_get(server.port, "/produk/42?mode=uji");
        assert!(response.contains("200 OK"), "{response}");
        assert!(response.contains("{\"id\":42}"), "{response}");
        assert!(response.contains("X-Mock: ya"), "{response}");
        let response = http_get(server.port, "/tidak-ada");
        assert!(response.contains("404"), "{response}");
        let log = server.log();
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].matched_route, "produk");
        assert_eq!(log[1].status, 404);
        server.stop();
    }
}
