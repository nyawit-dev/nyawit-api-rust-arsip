//! Model sinkronisasi `OpenAPI` (batch 7): sumber spec tersimpan
//! di collection, snapshot endpoint terakhir, dan diff ringkas
//! saat memeriksa pembaruan. Parsing dokumen spec ada di
//! `pkg/migration` (butuh YAML); diff murni di sini.

use serde::{Deserialize, Serialize};

/// Satu endpoint dari dokumen `OpenAPI`/Swagger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecEndpoint {
    pub method: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub operation_id: String,
}

impl SpecEndpoint {
    pub fn key(&self) -> String {
        format!("{} {}", self.method.to_ascii_uppercase(), self.path)
    }

    pub fn label(&self) -> String {
        if self.summary.is_empty() {
            self.key()
        } else {
            format!("{} — {}", self.key(), self.summary)
        }
    }
}

/// Konfigurasi sinkronisasi `OpenAPI` satu collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct OpenApiSync {
    /// URL `http(s)://...` atau path file spec.
    #[serde(default)]
    pub source: String,
    /// Waktu sinkron terakhir (teks dari pemanggil).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub last_synced: String,
    /// Snapshot endpoint saat sinkron terakhir (dasar diff).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub endpoints: Vec<SpecEndpoint>,
}

impl OpenApiSync {
    pub fn is_url(&self) -> bool {
        let source = self.source.trim();
        source.starts_with("http://") || source.starts_with("https://")
    }
}

/// Diff endpoint lama vs baru.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpecDiff {
    pub added: Vec<SpecEndpoint>,
    pub removed: Vec<SpecEndpoint>,
    /// Endpoint sama method+path tetapi summary/operationId berubah.
    pub changed: Vec<SpecEndpoint>,
}

impl SpecDiff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }

    pub fn summary(&self) -> String {
        if self.is_empty() {
            "spec tidak berubah".to_string()
        } else {
            format!(
                "+{} endpoint baru, -{} hilang, ~{} berubah",
                self.added.len(),
                self.removed.len(),
                self.changed.len()
            )
        }
    }

    /// Baris rincian diff untuk GUI/CLI.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![self.summary()];
        for endpoint in &self.added {
            lines.push(format!("+ {}", endpoint.label()));
        }
        for endpoint in &self.removed {
            lines.push(format!("- {}", endpoint.label()));
        }
        for endpoint in &self.changed {
            lines.push(format!("~ {}", endpoint.label()));
        }
        lines
    }
}

/// Bandingkan snapshot lama dengan endpoint spec terbaru.
pub fn diff_endpoints(old: &[SpecEndpoint], new: &[SpecEndpoint]) -> SpecDiff {
    let mut diff = SpecDiff::default();
    for endpoint in new {
        match old
            .iter()
            .find(|candidate| candidate.key() == endpoint.key())
        {
            None => diff.added.push(endpoint.clone()),
            Some(previous)
                if previous.summary != endpoint.summary
                    || previous.operation_id != endpoint.operation_id =>
            {
                diff.changed.push(endpoint.clone());
            }
            Some(_) => {}
        }
    }
    for endpoint in old {
        if !new
            .iter()
            .any(|candidate| candidate.key() == endpoint.key())
        {
            diff.removed.push(endpoint.clone());
        }
    }
    diff
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint(method: &str, path: &str, summary: &str) -> SpecEndpoint {
        SpecEndpoint {
            method: method.to_string(),
            path: path.to_string(),
            summary: summary.to_string(),
            operation_id: String::new(),
        }
    }

    #[test]
    fn diff_endpoint_baru_hilang_berubah() {
        let old = vec![
            endpoint("GET", "/produk", "Daftar produk"),
            endpoint("DELETE", "/produk/{id}", "Hapus"),
            endpoint("GET", "/lama", "Lama"),
        ];
        let new = vec![
            endpoint("GET", "/produk", "Daftar produk v2"),
            endpoint("POST", "/produk", "Buat produk"),
            endpoint("DELETE", "/produk/{id}", "Hapus"),
        ];
        let diff = diff_endpoints(&old, &new);
        assert_eq!(diff.added.len(), 1);
        assert_eq!(diff.removed.len(), 1);
        assert_eq!(diff.changed.len(), 1);
        assert!(diff.summary().contains("+1"));
        assert!(diff
            .lines()
            .iter()
            .any(|line| line.starts_with("- GET /lama")));
        assert!(diff_endpoints(&old, &old).is_empty());
        assert!(OpenApiSync {
            source: "https://a.b/openapi.yaml".to_string(),
            ..OpenApiSync::default()
        }
        .is_url());
    }
}
