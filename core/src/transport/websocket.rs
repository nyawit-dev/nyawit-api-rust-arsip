//! Klien WebSocket berbasis tokio-tungstenite (ws + wss rustls).
//!
//! Sesi dijalankan task tokio: perintah masuk lewat channel,
//! pesan keluar sebagai `WsLogEntry` lewat channel, sehingga GUI
//! (thread GPUI) dan CLI memakai jalur yang sama.

use std::time::Duration;

use domain::contract::{TransportError, WebSocketTransport};
use domain::websocket::{WsConfig, WsDirection, WsLogEntry, WsMessageKind};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

/// Perintah ke sesi WebSocket yang sedang berjalan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WsCommand {
    SendText(String),
    SendBinary(Vec<u8>),
    Ping,
    Close,
}

/// Pegangan sesi: kirim perintah tanpa perlu runtime di pemanggil.
#[derive(Debug, Clone)]
pub struct WsSessionHandle {
    tx: mpsc::UnboundedSender<WsCommand>,
}

impl WsSessionHandle {
    pub fn send_text(&self, text: impl Into<String>) -> Result<(), String> {
        self.tx
            .send(WsCommand::SendText(text.into()))
            .map_err(|_| "sesi WebSocket sudah berakhir".to_string())
    }

    pub fn send_binary(&self, bytes: Vec<u8>) -> Result<(), String> {
        self.tx
            .send(WsCommand::SendBinary(bytes))
            .map_err(|_| "sesi WebSocket sudah berakhir".to_string())
    }

    pub fn ping(&self) -> Result<(), String> {
        self.tx
            .send(WsCommand::Ping)
            .map_err(|_| "sesi WebSocket sudah berakhir".to_string())
    }

    pub fn close(&self) {
        let _ = self.tx.send(WsCommand::Close);
    }

    pub fn is_alive(&self) -> bool {
        !self.tx.is_closed()
    }
}

fn binary_preview(bytes: &[u8]) -> String {
    let hex: String = bytes
        .iter()
        .take(32)
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(" ");
    if bytes.len() > 32 {
        format!("<binary {} byte: {hex} ...>", bytes.len())
    } else {
        format!("<binary {} byte: {hex}>", bytes.len())
    }
}

/// Hubungkan dan mulai sesi. Mengembalikan handle perintah dan
/// penerima log (termasuk entri sistem terhubung/tertutup/error).
pub async fn connect_ws(
    config: &WsConfig,
) -> Result<(WsSessionHandle, mpsc::UnboundedReceiver<WsLogEntry>), String> {
    let headers = config.handshake_headers()?;
    let url = config.handshake_url();
    let mut request = url
        .as_str()
        .into_client_request()
        .map_err(|error| format!("URL WebSocket tidak valid: {error}"))?;
    for header in &headers {
        let name = header
            .name
            .parse::<tokio_tungstenite::tungstenite::http::HeaderName>()
            .map_err(|_| format!("nama header tidak valid: {}", header.name))?;
        let value = HeaderValue::from_str(&header.value)
            .map_err(|_| format!("nilai header {} tidak valid", header.name))?;
        request.headers_mut().insert(name, value);
    }
    let (stream, response) = tokio_tungstenite::connect_async(request)
        .await
        .map_err(|error| format!("gagal menghubungkan WebSocket: {error}"))?;
    let status = response.status().as_u16();

    let (command_tx, command_rx) = mpsc::unbounded_channel::<WsCommand>();
    let (log_tx, log_rx) = mpsc::unbounded_channel::<WsLogEntry>();
    let _ = log_tx.send(WsLogEntry::system(format!(
        "terhubung ke {url} (HTTP {status})"
    )));

    tokio::spawn(run_session(stream, command_rx, log_tx));

    Ok((WsSessionHandle { tx: command_tx }, log_rx))
}

/// Implementasi contract domain `WebSocketTransport` berbasis
/// tokio-tungstenite.
#[derive(Debug, Default, Clone, Copy)]
pub struct TungsteniteWebSocketTransport;

impl WebSocketTransport for TungsteniteWebSocketTransport {
    type Session = WsSessionHandle;
    type LogReceiver = mpsc::UnboundedReceiver<WsLogEntry>;

    async fn connect(
        &self,
        config: &WsConfig,
    ) -> Result<(Self::Session, Self::LogReceiver), TransportError> {
        connect_ws(config).await.map_err(TransportError)
    }
}

/// Loop sesi: perintah keluar dan pesan masuk bergantian.
async fn run_session(
    stream: tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    mut command_rx: mpsc::UnboundedReceiver<WsCommand>,
    log_tx: mpsc::UnboundedSender<WsLogEntry>,
) {
    let (mut sink, mut source) = stream.split();
    loop {
        tokio::select! {
            command = command_rx.recv() => {
                match command {
                    Some(WsCommand::SendText(text)) => {
                        let entry = WsLogEntry::new(
                            WsDirection::Sent,
                            WsMessageKind::Text,
                            text.clone(),
                        );
                        if sink.send(Message::Text(text.into())).await.is_err() {
                            let _ = log_tx.send(WsLogEntry::system("gagal mengirim pesan"));
                            break;
                        }
                        let _ = log_tx.send(entry);
                    }
                    Some(WsCommand::SendBinary(bytes)) => {
                        let entry = WsLogEntry::new(
                            WsDirection::Sent,
                            WsMessageKind::Binary,
                            binary_preview(&bytes),
                        );
                        if sink.send(Message::Binary(bytes.into())).await.is_err() {
                            let _ = log_tx.send(WsLogEntry::system("gagal mengirim binary"));
                            break;
                        }
                        let _ = log_tx.send(entry);
                    }
                    Some(WsCommand::Ping) => {
                        if sink.send(Message::Ping(Vec::new().into())).await.is_err() {
                            break;
                        }
                        let _ = log_tx.send(WsLogEntry::new(
                            WsDirection::Sent,
                            WsMessageKind::Ping,
                            "",
                        ));
                    }
                    Some(WsCommand::Close) | None => {
                        let _ = sink.send(Message::Close(None)).await;
                        let _ = log_tx.send(WsLogEntry::system("koneksi ditutup"));
                        break;
                    }
                }
            }
            incoming = source.next() => {
                let (reply, ended) = log_incoming(incoming, &log_tx);
                if let Some(reply) = reply {
                    let _ = sink.send(reply).await;
                }
                if ended {
                    break;
                }
            }
        }
    }
}

/// Catat pesan masuk ke log. Mengembalikan (balasan pong bila
/// perlu, apakah sesi berakhir).
fn log_incoming(
    incoming: Option<Result<Message, tokio_tungstenite::tungstenite::Error>>,
    log_tx: &mpsc::UnboundedSender<WsLogEntry>,
) -> (Option<Message>, bool) {
    match incoming {
        Some(Ok(Message::Text(text))) => {
            let _ = log_tx.send(WsLogEntry::new(
                WsDirection::Received,
                WsMessageKind::Text,
                text.to_string(),
            ));
            (None, false)
        }
        Some(Ok(Message::Binary(bytes))) => {
            let _ = log_tx.send(WsLogEntry::new(
                WsDirection::Received,
                WsMessageKind::Binary,
                binary_preview(&bytes),
            ));
            (None, false)
        }
        Some(Ok(Message::Ping(payload))) => {
            let _ = log_tx.send(WsLogEntry::new(
                WsDirection::Received,
                WsMessageKind::Ping,
                "",
            ));
            (Some(Message::Pong(payload)), false)
        }
        Some(Ok(Message::Pong(_))) => {
            let _ = log_tx.send(WsLogEntry::new(
                WsDirection::Received,
                WsMessageKind::Pong,
                "",
            ));
            (None, false)
        }
        Some(Ok(Message::Close(frame))) => {
            let detail = frame.map_or_else(
                || "server menutup koneksi".to_string(),
                |frame| format!("server menutup koneksi: {} {}", frame.code, frame.reason),
            );
            let _ = log_tx.send(WsLogEntry::new(
                WsDirection::Received,
                WsMessageKind::Close,
                detail,
            ));
            (None, true)
        }
        Some(Ok(Message::Frame(_))) => (None, false),
        Some(Err(error)) => {
            let _ = log_tx.send(WsLogEntry::system(format!("error: {error}")));
            (None, true)
        }
        None => {
            let _ = log_tx.send(WsLogEntry::system("koneksi berakhir"));
            (None, true)
        }
    }
}

/// Satu kali jalan untuk CLI/tes: hubungkan, kirim pesan, kumpulkan
/// balasan sampai `expect` pesan diterima atau timeout, lalu tutup.
pub async fn ws_roundtrip(
    config: &WsConfig,
    messages: &[String],
    expect: usize,
    timeout: Duration,
) -> Result<Vec<WsLogEntry>, String> {
    let (handle, mut log_rx) = connect_ws(config).await?;
    let mut entries = Vec::new();
    for message in messages {
        handle.send_text(message.clone())?;
    }
    let deadline = tokio::time::Instant::now() + timeout;
    let mut received = 0usize;
    while received < expect {
        match tokio::time::timeout_at(deadline, log_rx.recv()).await {
            Ok(Some(entry)) => {
                if entry.direction == WsDirection::Received && entry.kind == WsMessageKind::Text {
                    received += 1;
                }
                entries.push(entry);
            }
            Ok(None) => break,
            Err(_) => {
                handle.close();
                return Err(format!(
                    "timeout menunggu balasan WebSocket ({received}/{expect} diterima)"
                ));
            }
        }
    }
    handle.close();
    // Beri kesempatan entri penutup masuk, tanpa menunggu lama.
    if let Ok(Some(entry)) = tokio::time::timeout(Duration::from_millis(300), log_rx.recv()).await {
        entries.push(entry);
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    /// Server echo WebSocket lokal untuk tes integrasi.
    async fn echo_server() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let Ok(mut ws) = tokio_tungstenite::accept_async(tcp).await else {
                        return;
                    };
                    while let Some(Ok(message)) = ws.next().await {
                        match message {
                            Message::Text(text) => {
                                let _ =
                                    ws.send(Message::Text(format!("echo: {text}").into())).await;
                            }
                            Message::Ping(payload) => {
                                let _ = ws.send(Message::Pong(payload)).await;
                            }
                            Message::Close(_) => break,
                            _ => {}
                        }
                    }
                });
            }
        });
        format!("ws://{addr}/echo")
    }

    #[tokio::test]
    async fn echo_roundtrip_lokal() {
        let url = echo_server().await;
        let config = WsConfig::new(url);
        let entries = ws_roundtrip(
            &config,
            &["halo".to_string(), "sawit".to_string()],
            2,
            Duration::from_secs(5),
        )
        .await
        .expect("roundtrip");
        let texts: Vec<&str> = entries.iter().map(|e| e.text.as_str()).collect();
        assert!(texts.iter().any(|t| t.contains("terhubung")));
        assert!(texts.contains(&"echo: halo"));
        assert!(texts.contains(&"echo: sawit"));
    }

    #[tokio::test]
    async fn header_auth_terkirim_saat_handshake() {
        // Server menolak tanpa Authorization, menerima dengan Bearer.
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let callback = |request: &tokio_tungstenite::tungstenite::handshake::server::Request,
                                    response: tokio_tungstenite::tungstenite::handshake::server::Response| {
                        let authorized = request
                            .headers()
                            .get("authorization")
                            .is_some_and(|value| value == "Bearer rahasia");
                        if authorized {
                            Ok(response)
                        } else {
                            Err(tokio_tungstenite::tungstenite::http::Response::builder()
                                .status(401)
                                .body(Some("unauthorized".to_string()))
                                .expect("response"))
                        }
                    };
                    if let Ok(mut ws) = tokio_tungstenite::accept_hdr_async(tcp, callback).await {
                        while let Some(Ok(Message::Text(text))) = ws.next().await {
                            let _ = ws.send(Message::Text(text)).await;
                        }
                    }
                });
            }
        });
        let mut config = WsConfig::new(format!("ws://{addr}/"));
        assert!(connect_ws(&config).await.is_err());
        config.auth = domain::models::Auth::Bearer {
            token: "rahasia".to_string(),
        };
        let entries = ws_roundtrip(&config, &["ok".to_string()], 1, Duration::from_secs(5))
            .await
            .expect("dengan auth");
        assert!(entries.iter().any(|e| e.text == "ok"));
    }
}
