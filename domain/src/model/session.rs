//! Sesi GUI persisten: tab terbuka (snapshot request), tab
//! tertutup untuk dibuka lagi, collection terakhir dibuka
//! (recent), dan konfigurasi runner tersimpan. Disimpan sebagai
//! `session.yaml` di folder data.

use serde::{Deserialize, Serialize};

use crate::models::ApiRequest;
use crate::service::runner::RunnerConfig;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SessionState {
    /// Snapshot request tiap tab terbuka.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<ApiRequest>,
    #[serde(default)]
    pub active_tab: usize,
    /// Identitas stabil tiap tab (sejajar `tabs`), untuk
    /// buka-request idempoten + deep link.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tab_ids: Vec<String>,
    /// Asal tiap tab: "workspace\u{1f}collection\u{1f}request"
    /// atau kosong untuk tab baru/riwayat.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tab_origins: Vec<String>,
    /// Mode rail terakhir (id registry) untuk restore surface/panel.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub surface_mode: String,
    /// Sub-tab panel Semua terakhir (id `PanelRoute`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub panel_all_tab: String,
    /// Seksi Settings terakhir (id `PrefSection`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub settings_section: String,
    /// Tab tertutup terakhir (maks 10), untuk reopen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub closed_tabs: Vec<ApiRequest>,
    /// Nama collection terakhir dibuka/dipakai (terbaru dulu).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_collections: Vec<String>,
    /// Konfigurasi runner tersimpan pengguna.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runner_configs: Vec<RunnerConfig>,
}

impl SessionState {
    pub fn push_recent(&mut self, collection_name: &str) {
        if collection_name.trim().is_empty() {
            return;
        }
        self.recent_collections
            .retain(|name| name != collection_name);
        self.recent_collections
            .insert(0, collection_name.to_string());
        self.recent_collections.truncate(10);
    }

    pub fn record_closed(&mut self, request: ApiRequest) {
        self.closed_tabs.push(request);
        if self.closed_tabs.len() > 10 {
            let excess = self.closed_tabs.len() - 10;
            self.closed_tabs.drain(..excess);
        }
    }

    pub fn reopen_closed(&mut self) -> Option<ApiRequest> {
        self.closed_tabs.pop()
    }

    /// Simpan/ganti konfigurasi runner bernama sama.
    pub fn upsert_runner_config(&mut self, config: RunnerConfig) {
        if let Some(existing) = self
            .runner_configs
            .iter_mut()
            .find(|candidate| candidate.name == config.name)
        {
            *existing = config;
        } else {
            self.runner_configs.push(config);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Method;

    #[test]
    fn recent_reopen_dan_runner_config() {
        let mut session = SessionState::default();
        session.push_recent("A");
        session.push_recent("B");
        session.push_recent("A");
        assert_eq!(session.recent_collections, vec!["A", "B"]);
        session.record_closed(ApiRequest::new("x", Method::Get, "https://a.b"));
        assert_eq!(session.reopen_closed().expect("ada").name, "x");
        assert!(session.reopen_closed().is_none());
        let config = RunnerConfig {
            name: "smoke".to_string(),
            delay_ms: 5,
            ..RunnerConfig::default()
        };
        session.upsert_runner_config(config.clone());
        session.upsert_runner_config(RunnerConfig {
            delay_ms: 9,
            ..config
        });
        assert_eq!(session.runner_configs.len(), 1);
        assert_eq!(session.runner_configs[0].delay_ms, 9);
    }

    #[test]
    fn identitas_tab_bertahan_serde() {
        let session = SessionState {
            tab_ids: vec!["doc-3".to_string()],
            tab_origins: vec!["ws\u{1f}Koleksi\u{1f}Login".to_string()],
            ..SessionState::default()
        };
        let text = serde_json::to_string(&session).expect("json");
        let back: SessionState = serde_json::from_str(&text).expect("parse");
        assert_eq!(back.tab_ids, session.tab_ids);
        assert_eq!(back.tab_origins, session.tab_origins);
        // Sesi lama tanpa field identitas tetap terbaca.
        let lama: SessionState = serde_json::from_str("{\"active_tab\":0}").expect("lama");
        assert_eq!(lama.tab_ids.len(), 0);
    }
}
