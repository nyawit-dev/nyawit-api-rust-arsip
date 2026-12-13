//! Model WebSocket murni: konfigurasi koneksi, state, dan log pesan.
//!
//! Transport sungguhan (tokio-tungstenite) tinggal di core; domain
//! hanya menentukan header handshake (subset auth yang masuk akal
//! untuk upgrade HTTP) dan bentuk log yang ditampilkan GUI/CLI.

use serde::{Deserialize, Serialize};

use crate::auth::apply_auth;
use crate::models::{ApiRequest, Auth, Header, Method};

/// Konfigurasi satu koneksi WebSocket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WsConfig {
    pub url: String,
    #[serde(default)]
    pub headers: Vec<Header>,
    #[serde(default)]
    pub auth: Auth,
}

impl WsConfig {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            headers: Vec::new(),
            auth: Auth::None,
        }
    }

    /// Ambil konfigurasi dari request editor (URL, headers, auth).
    pub fn from_request(request: &ApiRequest) -> Self {
        Self {
            url: request.url.clone(),
            headers: request.headers.clone(),
            auth: request.auth.clone(),
        }
    }

    /// URL harus ws:// atau wss:// dan punya host.
    pub fn validate(&self) -> Result<(), String> {
        let rest = self
            .url
            .strip_prefix("ws://")
            .or_else(|| self.url.strip_prefix("wss://"))
            .ok_or_else(|| format!("URL WebSocket harus ws:// atau wss://: {}", self.url))?;
        if rest
            .split(['/', '?', '#'])
            .next()
            .unwrap_or_default()
            .is_empty()
        {
            return Err(format!("URL WebSocket tanpa host: {}", self.url));
        }
        Ok(())
    }

    /// Header handshake: header pengguna + auth subset
    /// (Bearer/Basic/API key/OAuth2 token). Auth challenge-response
    /// atau signing per-request (Digest/NTLM/OAuth1/AWS/WSSE/
    /// `EdgeGrid`) tidak berlaku untuk upgrade `WebSocket`.
    pub fn handshake_headers(&self) -> Result<Vec<Header>, String> {
        self.validate()?;
        match &self.auth {
            Auth::None
            | Auth::Inherit
            | Auth::Bearer { .. }
            | Auth::Basic { .. }
            | Auth::ApiKey { .. }
            | Auth::OAuth2 { .. } => {}
            other => {
                return Err(format!(
                    "auth {} tidak didukung untuk WebSocket (pakai Bearer/Basic/API key/OAuth2)",
                    other.label()
                ));
            }
        }
        let mut probe = ApiRequest::new("ws", Method::Get, self.url.clone());
        probe.auth = self.auth.clone();
        let applied = apply_auth(&probe);
        let mut headers = self.headers.clone();
        for header in applied.headers {
            if !headers
                .iter()
                .any(|h| h.name.eq_ignore_ascii_case(&header.name))
            {
                headers.push(header);
            }
        }
        Ok(headers)
    }

    /// URL akhir handshake (API key query ikut terbawa).
    pub fn handshake_url(&self) -> String {
        let mut probe = ApiRequest::new("ws", Method::Get, self.url.clone());
        probe.auth = self.auth.clone();
        apply_auth(&probe).url
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WsDirection {
    Sent,
    Received,
    System,
}

impl WsDirection {
    pub fn marker(self) -> &'static str {
        match self {
            WsDirection::Sent => ">>",
            WsDirection::Received => "<<",
            WsDirection::System => "--",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WsMessageKind {
    Text,
    Binary,
    Ping,
    Pong,
    Close,
    System,
}

impl WsMessageKind {
    pub fn label(self) -> &'static str {
        match self {
            WsMessageKind::Text => "text",
            WsMessageKind::Binary => "binary",
            WsMessageKind::Ping => "ping",
            WsMessageKind::Pong => "pong",
            WsMessageKind::Close => "close",
            WsMessageKind::System => "system",
        }
    }
}

/// Satu baris log pesan WebSocket. `at` diisi pemanggil (domain
/// tidak membaca jam).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WsLogEntry {
    pub direction: WsDirection,
    pub kind: WsMessageKind,
    pub text: String,
    #[serde(default)]
    pub at: String,
}

impl WsLogEntry {
    pub fn new(direction: WsDirection, kind: WsMessageKind, text: impl Into<String>) -> Self {
        Self {
            direction,
            kind,
            text: text.into(),
            at: String::new(),
        }
    }

    pub fn system(text: impl Into<String>) -> Self {
        Self::new(WsDirection::System, WsMessageKind::System, text)
    }

    pub fn render(&self) -> String {
        if self.at.is_empty() {
            format!(
                "{} [{}] {}",
                self.direction.marker(),
                self.kind.label(),
                self.text
            )
        } else {
            format!(
                "{} {} [{}] {}",
                self.at,
                self.direction.marker(),
                self.kind.label(),
                self.text
            )
        }
    }
}

/// Log pesan dengan batas jumlah entri agar sesi panjang tidak
/// membengkak di memori.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WsLog {
    pub entries: Vec<WsLogEntry>,
    #[serde(default = "default_log_cap")]
    pub cap: usize,
}

fn default_log_cap() -> usize {
    500
}

impl Default for WsLog {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            cap: default_log_cap(),
        }
    }
}

impl WsLog {
    pub fn push(&mut self, entry: WsLogEntry) {
        self.entries.push(entry);
        if self.cap > 0 && self.entries.len() > self.cap {
            let excess = self.entries.len() - self.cap;
            self.entries.drain(..excess);
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn render(&self) -> String {
        self.entries
            .iter()
            .map(WsLogEntry::render)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// State koneksi WebSocket untuk GUI/CLI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum WsState {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    Closing,
    Closed,
    Error {
        message: String,
    },
}

impl WsState {
    pub fn label(&self) -> String {
        match self {
            WsState::Disconnected => "terputus".to_string(),
            WsState::Connecting => "menghubungkan...".to_string(),
            WsState::Connected => "terhubung".to_string(),
            WsState::Closing => "menutup...".to_string(),
            WsState::Closed => "tertutup".to_string(),
            WsState::Error { message } => format!("error: {message}"),
        }
    }

    pub fn can_send(&self) -> bool {
        matches!(self, WsState::Connected)
    }

    pub fn can_connect(&self) -> bool {
        matches!(
            self,
            WsState::Disconnected | WsState::Closed | WsState::Error { .. }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ApiKeyPlacement;

    #[test]
    fn validasi_url_ws() {
        assert!(WsConfig::new("ws://localhost:9000/echo").validate().is_ok());
        assert!(WsConfig::new("wss://a.b/socket").validate().is_ok());
        assert!(WsConfig::new("https://a.b").validate().is_err());
        assert!(WsConfig::new("ws:///tanpa-host").validate().is_err());
    }

    #[test]
    fn header_handshake_auth_subset() {
        let mut config = WsConfig::new("ws://localhost:9000");
        config.headers.push(Header::new("X-App", "nyawit"));
        config.auth = Auth::Bearer {
            token: "abc".to_string(),
        };
        let headers = config.handshake_headers().expect("headers");
        assert!(headers
            .iter()
            .any(|h| h.name == "Authorization" && h.value == "Bearer abc"));
        assert!(headers.iter().any(|h| h.name == "X-App"));

        config.auth = Auth::ApiKey {
            key: "api_key".to_string(),
            value: "k".to_string(),
            placement: ApiKeyPlacement::Query,
        };
        assert_eq!(config.handshake_url(), "ws://localhost:9000?api_key=k");

        config.auth = Auth::Digest {
            username: "u".to_string(),
            password: "p".to_string(),
        };
        assert!(config.handshake_headers().is_err());
    }

    #[test]
    fn log_dibatasi_dan_dirender() {
        let mut log = WsLog {
            entries: Vec::new(),
            cap: 2,
        };
        log.push(WsLogEntry::system("terhubung"));
        log.push(WsLogEntry::new(
            WsDirection::Sent,
            WsMessageKind::Text,
            "halo",
        ));
        log.push(WsLogEntry::new(
            WsDirection::Received,
            WsMessageKind::Text,
            "halo juga",
        ));
        assert_eq!(log.entries.len(), 2);
        let rendered = log.render();
        assert!(rendered.contains(">> [text] halo"));
        assert!(rendered.contains("<< [text] halo juga"));
    }

    #[test]
    fn state_transisi_dasar() {
        assert!(WsState::Disconnected.can_connect());
        assert!(!WsState::Disconnected.can_send());
        assert!(WsState::Connected.can_send());
        assert!(!WsState::Connected.can_connect());
    }
}
