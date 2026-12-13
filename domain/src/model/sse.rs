//! Parser Server-Sent Events (text/event-stream) murni dan
//! inkremental: chunk jaringan boleh memotong di tengah baris
//! atau di tengah karakter UTF-8.
//!
//! Aturan mengikuti spesifikasi HTML: baris `field: value`,
//! baris kosong mengirim event, baris diawali `:` adalah komentar,
//! `data` multi-baris digabung `\n`, `id` bertahan antar event,
//! `retry` adalah angka milidetik.

use serde::{Deserialize, Serialize};

/// Satu event SSE yang sudah lengkap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SseEvent {
    /// Nama event (`event:`), `None` berarti "message".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    pub data: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_ms: Option<u64>,
}

impl SseEvent {
    pub fn name(&self) -> &str {
        self.event.as_deref().unwrap_or("message")
    }

    pub fn render(&self) -> String {
        use std::fmt::Write as _;
        let mut out = format!("[{}] {}", self.name(), self.data);
        if let Some(id) = &self.id {
            let _ = write!(out, " (id={id})");
        }
        if let Some(retry) = self.retry_ms {
            let _ = write!(out, " (retry={retry}ms)");
        }
        out
    }
}

/// Parser inkremental. `feed_bytes` mengembalikan event yang
/// selesai pada chunk itu; sisa baris parsial disimpan.
#[derive(Debug, Clone, Default)]
pub struct SseParser {
    buffer: Vec<u8>,
    data: String,
    event: Option<String>,
    last_id: Option<String>,
    retry_ms: Option<u64>,
    bom_stripped: bool,
}

impl SseParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn last_id(&self) -> Option<&str> {
        self.last_id.as_deref()
    }

    pub fn retry_ms(&self) -> Option<u64> {
        self.retry_ms
    }

    pub fn feed(&mut self, chunk: &str) -> Vec<SseEvent> {
        self.feed_bytes(chunk.as_bytes())
    }

    pub fn feed_bytes(&mut self, chunk: &[u8]) -> Vec<SseEvent> {
        self.buffer.extend_from_slice(chunk);
        if !self.bom_stripped {
            // BOM UTF-8 di awal stream dibuang (spesifikasi).
            if self.buffer.starts_with(&[0xef, 0xbb, 0xbf]) {
                self.buffer.drain(..3);
                self.bom_stripped = true;
            } else if self.buffer.len() >= 3 {
                self.bom_stripped = true;
            }
        }
        let mut events = Vec::new();
        while let Some(pos) = self.buffer.iter().position(|b| *b == b'\n') {
            let mut line: Vec<u8> = self.buffer.drain(..=pos).collect();
            line.pop(); // \n
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            let line = String::from_utf8_lossy(&line).into_owned();
            if let Some(event) = self.process_line(&line) {
                events.push(event);
            }
        }
        events
    }

    /// Akhir stream: baris terakhir tanpa newline tetap diproses,
    /// lalu event yang tertahan dikirim bila ada data.
    pub fn finish(&mut self) -> Vec<SseEvent> {
        let mut events = Vec::new();
        if !self.buffer.is_empty() {
            let line = String::from_utf8_lossy(&self.buffer).into_owned();
            self.buffer.clear();
            let line = line.trim_end_matches(['\r', '\n']).to_string();
            if let Some(event) = self.process_line(&line) {
                events.push(event);
            }
        }
        if let Some(event) = self.dispatch() {
            events.push(event);
        }
        events
    }

    fn process_line(&mut self, line: &str) -> Option<SseEvent> {
        if line.is_empty() {
            return self.dispatch();
        }
        if line.starts_with(':') {
            return None; // komentar / heartbeat
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };
        match field {
            "data" => {
                self.data.push_str(value);
                self.data.push('\n');
            }
            "event" => self.event = Some(value.to_string()),
            "id" => {
                if !value.contains('\0') {
                    self.last_id = Some(value.to_string());
                }
            }
            "retry" => {
                if let Ok(ms) = value.trim().parse::<u64>() {
                    self.retry_ms = Some(ms);
                }
            }
            _ => {}
        }
        None
    }

    fn dispatch(&mut self) -> Option<SseEvent> {
        let event = self.event.take();
        if self.data.is_empty() {
            return None;
        }
        let mut data = std::mem::take(&mut self.data);
        if data.ends_with('\n') {
            data.pop();
        }
        Some(SseEvent {
            event,
            data,
            id: self.last_id.clone(),
            retry_ms: self.retry_ms,
        })
    }
}

/// Parse seluruh teks SSE sekaligus (untuk tes / body tersimpan).
pub fn parse_sse(text: &str) -> Vec<SseEvent> {
    let mut parser = SseParser::new();
    let mut events = parser.feed(text);
    events.extend(parser.finish());
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_dasar_dan_multibaris() {
        let events = parse_sse(
            ": heartbeat\n\
             id: 1\n\
             event: pesan\n\
             data: baris satu\n\
             data: baris dua\n\
             \n\
             data: {\"ok\":true}\n\
             \n",
        );
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].name(), "pesan");
        assert_eq!(events[0].data, "baris satu\nbaris dua");
        assert_eq!(events[0].id.as_deref(), Some("1"));
        assert_eq!(events[1].name(), "message");
        // id bertahan ke event berikutnya (spesifikasi).
        assert_eq!(events[1].id.as_deref(), Some("1"));
    }

    #[test]
    fn chunk_memotong_baris_dan_utf8() {
        let mut parser = SseParser::new();
        assert_eq!(parser.feed("data: saw").len(), 0);
        assert_eq!(parser.feed("it \u{1f334}").len(), 0);
        let events = parser.feed("\n\n");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "sawit \u{1f334}");

        // Potongan di tengah byte UTF-8 tidak merusak data.
        let mut parser = SseParser::new();
        let bytes = "data: é\n\n".as_bytes();
        let split = bytes.len() - 4;
        assert_eq!(parser.feed_bytes(&bytes[..split]).len(), 0);
        let events = parser.feed_bytes(&bytes[split..]);
        assert_eq!(events[0].data, "é");
    }

    #[test]
    fn retry_crlf_dan_field_tanpa_nilai() {
        let events = parse_sse("retry: 2500\r\ndata\r\ndata: x\r\n\r\n");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "\nx");
        assert_eq!(events[0].retry_ms, Some(2500));
    }

    #[test]
    fn event_tanpa_data_tidak_dikirim() {
        let events = parse_sse("event: ping\n\nid: 9\n\ndata: isi\n");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "isi");
        assert_eq!(events[0].id.as_deref(), Some("9"));
    }
}
