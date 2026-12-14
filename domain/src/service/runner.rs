//! Perencanaan runner collection + reporter hasil + data file.
//!
//! Murni: memilih/mengurutkan request (pilihan eksplisit, tag
//! include/exclude, folder, tests-only), mengembang iterasi data
//! file CSV/JSON, dan merender laporan JSON/JUnit/HTML. Eksekusi
//! HTTP/script tetap di core (`ScriptedRunner`).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::models::{ApiRequest, Collection};
use crate::scripting::TestResult;
use crate::service::tree::request_has_tag;

/// Token pembatalan runner: klon berbagi bendera yang sama, jadi
/// tombol Stop di GUI bisa membatalkan run yang berjalan di thread
/// latar. Dicek di antara request (dan sebelum pengiriman satu
/// request); request yang sudah terlanjur terkirim ke jaringan
/// diselesaikan dulu (pengirim sinkron tidak bisa diinterupsi
/// dengan aman), sesudah itu tidak ada request berikutnya.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl CancellationToken {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Minta pembatalan; idempoten dan aman dari thread mana pun.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Konfigurasi runner tersimpan (GUI + CLI memakai bentuk sama).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RunnerConfig {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub collection_name: String,
    /// Nama request terpilih dalam urutan jalan; kosong = semua.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selected: Vec<String>,
    /// Batasi ke folder ini (termasuk turunan); kosong = semua.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    #[serde(default)]
    pub delay_ms: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub include_tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_tags: Vec<String>,
    /// Berhenti pada kegagalan pertama.
    #[serde(default)]
    pub bail: bool,
    /// Hanya request yang punya tests/assertions (termasuk warisan).
    #[serde(default)]
    pub tests_only: bool,
    /// Path data file CSV/JSON (iterasi per baris).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub data_file: String,
}

/// Satu langkah rencana: request + iterasi + variabel data baris.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedRun {
    pub request: ApiRequest,
    pub iteration: usize,
    pub data: Vec<(String, String)>,
}

fn has_tests(collection: &Collection, request: &ApiRequest) -> bool {
    if !request.tests_script.trim().is_empty() || !request.assertions.is_empty() {
        return true;
    }
    if !collection.tests_script.trim().is_empty() || !collection.assertions.is_empty() {
        return true;
    }
    collection
        .folder_chain(request)
        .into_iter()
        .any(|folder| !folder.tests_script.trim().is_empty() || !folder.assertions.is_empty())
}

fn in_folder(request: &ApiRequest, folder: &str) -> bool {
    if folder.trim().is_empty() {
        return true;
    }
    request.folder.as_deref().is_some_and(|candidate| {
        candidate == folder
            || candidate
                .strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// Susun rencana jalan: urutan = `selected` bila diisi (nama tak
/// dikenal dilewati), selain itu urutan collection; lalu filter
/// folder/tag/tests-only; lalu kembang per baris data (tanpa data
/// = 1 iterasi).
pub fn plan_runs(
    collection: &Collection,
    config: &RunnerConfig,
    data_rows: &[BTreeMap<String, String>],
) -> Vec<PlannedRun> {
    let ordered: Vec<&ApiRequest> = if config.selected.is_empty() {
        collection.requests.iter().collect()
    } else {
        config
            .selected
            .iter()
            .filter_map(|name| {
                collection
                    .requests
                    .iter()
                    .find(|request| &request.name == name)
            })
            .collect()
    };
    let filtered: Vec<&ApiRequest> = ordered
        .into_iter()
        .filter(|request| in_folder(request, &config.folder))
        .filter(|request| {
            config.include_tags.is_empty()
                || config
                    .include_tags
                    .iter()
                    .any(|tag| request_has_tag(request, tag))
        })
        .filter(|request| {
            !config
                .exclude_tags
                .iter()
                .any(|tag| request_has_tag(request, tag))
        })
        .filter(|request| !config.tests_only || has_tests(collection, request))
        .collect();
    let rows: Vec<BTreeMap<String, String>> = if data_rows.is_empty() {
        vec![BTreeMap::new()]
    } else {
        data_rows.to_vec()
    };
    let mut plan = Vec::new();
    for (iteration, row) in rows.iter().enumerate() {
        for request in &filtered {
            plan.push(PlannedRun {
                request: (*request).clone(),
                iteration,
                data: row.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            });
        }
    }
    plan
}

/// Parse data file: JSON array-of-object atau CSV berheader.
/// Nilai non-string JSON di-stringify (angka/bool), null = kosong.
pub fn parse_data_file(text: &str, json: bool) -> Result<Vec<BTreeMap<String, String>>, String> {
    if json {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("data JSON tidak valid: {e}"))?;
        let array = value.as_array().ok_or("data JSON harus array of object")?;
        let mut rows = Vec::new();
        for item in array {
            let object = item.as_object().ok_or("data JSON harus array of object")?;
            rows.push(
                object
                    .iter()
                    .map(|(key, value)| {
                        let text = match value {
                            serde_json::Value::String(text) => text.clone(),
                            serde_json::Value::Null => String::new(),
                            other => other.to_string(),
                        };
                        (key.clone(), text)
                    })
                    .collect(),
            );
        }
        Ok(rows)
    } else {
        parse_csv(text)
    }
}

/// CSV sederhana: header baris pertama, field ter-quote `"` dengan
/// `""` sebagai escape, pemisah koma.
pub fn parse_csv(text: &str) -> Result<Vec<BTreeMap<String, String>>, String> {
    let mut records: Vec<Vec<String>> = Vec::new();
    let mut field = String::new();
    let mut record: Vec<String> = Vec::new();
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(ch);
            }
        } else {
            match ch {
                '"' if field.is_empty() => quoted = true,
                ',' => record.push(std::mem::take(&mut field)),
                '\n' => {
                    record.push(std::mem::take(&mut field));
                    records.push(std::mem::take(&mut record));
                }
                '\r' => {}
                _ => field.push(ch),
            }
        }
    }
    if quoted {
        return Err("CSV: quote tidak tertutup".to_string());
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    let mut records = records
        .into_iter()
        .filter(|record| record.iter().any(|field| !field.trim().is_empty()));
    let headers = records.next().ok_or("CSV kosong")?;
    Ok(records
        .map(|record| {
            headers
                .iter()
                .enumerate()
                .map(|(i, header)| {
                    (
                        header.trim().to_string(),
                        record.get(i).cloned().unwrap_or_default(),
                    )
                })
                .collect()
        })
        .collect())
}

/// Hasil satu langkah runner untuk laporan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunRecord {
    pub name: String,
    pub method: String,
    pub url: String,
    pub iteration: usize,
    pub status: Option<u16>,
    pub duration_ms: u128,
    pub passed: bool,
    pub skipped: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<TestResult>,
}

/// Laporan satu run collection (reporter json/junit/html).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RunReport {
    pub collection: String,
    pub records: Vec<RunRecord>,
    /// Run dihentikan lewat [`CancellationToken`] sebelum semua
    /// langkah rencana jalan; `records` adalah hasil parsialnya.
    #[serde(default, skip_serializing_if = "is_false")]
    pub cancelled: bool,
    /// Jumlah langkah rencana awal (0 = tidak diketahui, laporan
    /// lama); bersama `records.len()` memberi hitungan parsial
    /// "x dari y" untuk run yang dihentikan.
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub planned_total: usize,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // tanda tangan serde skip_serializing_if
fn is_zero_usize(value: &usize) -> bool {
    *value == 0
}

#[allow(clippy::trivially_copy_pass_by_ref)] // tanda tangan serde skip_serializing_if
fn is_false(value: &bool) -> bool {
    !*value
}

impl RunReport {
    pub fn total(&self) -> usize {
        self.records.len()
    }

    pub fn passed(&self) -> usize {
        self.records.iter().filter(|record| record.passed).count()
    }

    pub fn failed(&self) -> usize {
        self.records
            .iter()
            .filter(|record| !record.passed && !record.skipped)
            .count()
    }

    pub fn skipped(&self) -> usize {
        self.records.iter().filter(|record| record.skipped).count()
    }

    pub fn tests_passed(&self) -> usize {
        self.records
            .iter()
            .flat_map(|record| &record.tests)
            .filter(|test| test.passed)
            .count()
    }

    pub fn tests_total(&self) -> usize {
        self.records.iter().map(|record| record.tests.len()).sum()
    }

    pub fn all_passed(&self) -> bool {
        self.failed() == 0
    }

    pub fn summary_line(&self) -> String {
        let base = format!(
            "{}: {}/{} request lulus, {} gagal, {} dilewati; test {}/{}",
            self.collection,
            self.passed(),
            self.total(),
            self.failed(),
            self.skipped(),
            self.tests_passed(),
            self.tests_total()
        );
        if self.cancelled {
            // Hasil parsial tetap dilaporkan apa adanya, ditambah
            // berapa langkah yang sempat jalan dari rencana awal.
            if self.planned_total > 0 {
                format!(
                    "{base} — dihentikan ({} dari {} langkah jalan)",
                    self.total(),
                    self.planned_total
                )
            } else {
                format!("{base} — dihentikan")
            }
        } else {
            base
        }
    }

    pub fn to_json(&self) -> String {
        #[derive(Serialize)]
        struct Out<'a> {
            collection: &'a str,
            total: usize,
            planned_total: usize,
            cancelled: bool,
            passed: usize,
            failed: usize,
            skipped: usize,
            tests_passed: usize,
            tests_total: usize,
            records: &'a [RunRecord],
        }
        serde_json::to_string_pretty(&Out {
            collection: &self.collection,
            total: self.total(),
            planned_total: self.planned_total,
            cancelled: self.cancelled,
            passed: self.passed(),
            failed: self.failed(),
            skipped: self.skipped(),
            tests_passed: self.tests_passed(),
            tests_total: self.tests_total(),
            records: &self.records,
        })
        .unwrap_or_else(|_| "{}".to_string())
    }

    /// `JUnit` XML: satu testcase per request, test gagal/error
    /// menjadi failure, skipped menjadi skipped.
    pub fn to_junit(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
        let _ = writeln!(
            out,
            "<testsuites tests=\"{}\" failures=\"{}\" skipped=\"{}\">",
            self.total(),
            self.failed(),
            self.skipped()
        );
        let _ = writeln!(
            out,
            "  <testsuite name=\"{}\" tests=\"{}\" failures=\"{}\" skipped=\"{}\">",
            xml_escape(&self.collection),
            self.total(),
            self.failed(),
            self.skipped()
        );
        for record in &self.records {
            let _ = writeln!(
                out,
                "    <testcase classname=\"{}\" name=\"{} [iterasi {}]\" time=\"{:.3}\">",
                xml_escape(&self.collection),
                xml_escape(&record.name),
                record.iteration + 1,
                f64::from(u32::try_from(record.duration_ms).unwrap_or(u32::MAX)) / 1000.0
            );
            if record.skipped {
                out.push_str("      <skipped/>\n");
            } else if !record.passed {
                let detail = record
                    .error
                    .clone()
                    .or_else(|| {
                        record
                            .tests
                            .iter()
                            .find(|test| !test.passed)
                            .map(|test| format!("{}: {}", test.name, test.detail))
                    })
                    .unwrap_or_else(|| "gagal".to_string());
                let _ = writeln!(
                    out,
                    "      <failure message=\"{}\">{}</failure>",
                    xml_escape(&detail),
                    xml_escape(&format!(
                        "{} {} status={:?}",
                        record.method, record.url, record.status
                    ))
                );
            }
            out.push_str("    </testcase>\n");
        }
        out.push_str("  </testsuite>\n</testsuites>\n");
        out
    }

    /// HTML mandiri (tanpa aset eksternal) untuk dibagikan.
    pub fn to_html(&self) -> String {
        let mut rows = String::new();
        for record in &self.records {
            let (class, label) = if record.skipped {
                ("skip", "DILEWATI")
            } else if record.passed {
                ("pass", "LULUS")
            } else {
                ("fail", "GAGAL")
            };
            let mut tests = String::new();
            for test in &record.tests {
                let _ = write!(
                    tests,
                    "<li class=\"{}\">{ } {}</li>",
                    if test.passed { "pass" } else { "fail" },
                    if test.passed { "✓" } else { "✗" },
                    xml_escape(&test.name)
                );
            }
            let _ = write!(
                rows,
                "<tr><td>{}</td><td>{} {}</td><td>{}</td><td>{} ms</td>\
                 <td class=\"{class}\">{label}</td><td><ul>{tests}</ul>{}</td></tr>",
                record.iteration + 1,
                xml_escape(&record.method),
                xml_escape(&record.name),
                record
                    .status
                    .map_or_else(|| "-".to_string(), |s| s.to_string()),
                record.duration_ms,
                record.error.as_deref().map_or_else(String::new, |error| {
                    format!("<div class=\"fail\">{}</div>", xml_escape(error))
                })
            );
        }
        format!(
            "<!DOCTYPE html>\n<html lang=\"id\"><head><meta charset=\"utf-8\">\
             <title>Laporan runner {}</title><style>\
             body{{font-family:system-ui,sans-serif;margin:2rem;background:#0b1114;color:#e6f2f2}}\
             table{{border-collapse:collapse;width:100%}}td,th{{border:1px solid #2a3a40;padding:.4rem .6rem;text-align:left;vertical-align:top}}\
             .pass{{color:#7ee2a8}}.fail{{color:#ff9d9d}}.skip{{color:#e8c97a}}ul{{margin:0;padding-left:1rem}}\
             </style></head><body><h1>Runner: {}</h1><p>{}</p>\
             <table><tr><th>Iterasi</th><th>Request</th><th>Status</th><th>Waktu</th><th>Hasil</th><th>Test</th></tr>{rows}</table>\
             </body></html>\n",
            xml_escape(&self.collection),
            xml_escape(&self.collection),
            xml_escape(&self.summary_line())
        )
    }
}

pub fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Method;

    fn sample() -> Collection {
        let mut collection = Collection {
            name: "Toko".to_string(),
            ..Collection::default()
        };
        for (name, tags, tests) in [
            ("satu", vec!["smoke"], true),
            ("dua", vec!["reg"], false),
            ("tiga", vec!["smoke", "lambat"], true),
        ] {
            let mut request = ApiRequest::new(name, Method::Get, format!("https://a.b/{name}"));
            request.tags = tags.into_iter().map(str::to_string).collect();
            if tests {
                request.tests_script = "test('ok', () => {});".to_string();
            }
            collection.requests.push(request);
        }
        collection
    }

    #[test]
    fn urutan_pilihan_dan_filter_tag() {
        let collection = sample();
        let config = RunnerConfig {
            selected: vec!["tiga".to_string(), "satu".to_string(), "dua".to_string()],
            include_tags: vec!["smoke".to_string()],
            exclude_tags: vec!["lambat".to_string()],
            ..RunnerConfig::default()
        };
        let plan = plan_runs(&collection, &config, &[]);
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].request.name, "satu");
        let tests_only = RunnerConfig {
            tests_only: true,
            ..RunnerConfig::default()
        };
        let plan = plan_runs(&collection, &tests_only, &[]);
        assert_eq!(
            plan.iter()
                .map(|p| p.request.name.as_str())
                .collect::<Vec<_>>(),
            vec!["satu", "tiga"]
        );
    }

    #[test]
    fn data_file_csv_json_iterasi() {
        let rows = parse_data_file("id,nama\n1,\"a, b\"\n2,c\n", false).expect("csv");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["nama"], "a, b");
        let rows = parse_data_file(r#"[{"id":1,"aktif":true}]"#, true).expect("json");
        assert_eq!(rows[0]["id"], "1");
        assert_eq!(rows[0]["aktif"], "true");
        let plan = plan_runs(&sample(), &RunnerConfig::default(), &rows);
        assert_eq!(plan.len(), 3);
        assert_eq!(
            plan[0].data,
            vec![
                ("aktif".to_string(), "true".to_string()),
                ("id".to_string(), "1".to_string())
            ]
        );
        let rows2 = parse_data_file("id\n1\n2\n", false).expect("csv2");
        assert_eq!(
            plan_runs(&sample(), &RunnerConfig::default(), &rows2).len(),
            6
        );
    }

    #[test]
    fn reporter_json_junit_html() {
        let report = RunReport {
            collection: "Toko <x>".to_string(),
            records: vec![
                RunRecord {
                    name: "satu".to_string(),
                    method: "GET".to_string(),
                    url: "https://a.b/1".to_string(),
                    iteration: 0,
                    status: Some(200),
                    duration_ms: 12,
                    passed: true,
                    skipped: false,
                    error: None,
                    tests: vec![TestResult::pass("ok")],
                },
                RunRecord {
                    name: "dua".to_string(),
                    method: "GET".to_string(),
                    url: "https://a.b/2".to_string(),
                    iteration: 0,
                    status: Some(500),
                    duration_ms: 3,
                    passed: false,
                    skipped: false,
                    error: None,
                    tests: vec![TestResult {
                        name: "status".to_string(),
                        passed: false,
                        detail: "500".to_string(),
                    }],
                },
            ],
            ..RunReport::default()
        };
        assert!(report.to_json().contains("\"failed\": 1"));
        assert!(report.to_json().contains("\"cancelled\": false"));
        let junit = report.to_junit();
        assert!(junit.contains("failures=\"1\""));
        assert!(junit.contains("Toko &lt;x&gt;"));
        assert!(junit.contains("<failure"));
        let html = report.to_html();
        assert!(html.contains("GAGAL") && html.contains("LULUS"));
        assert!(!report.all_passed());
        assert!(!report.summary_line().contains("dihentikan"));
    }

    #[test]
    fn token_pembatalan_berbagi_antar_klon() {
        let token = CancellationToken::new();
        let clone = token.clone();
        assert!(!token.is_cancelled());
        clone.cancel();
        assert!(token.is_cancelled());
        // Idempoten: cancel kedua tidak mengubah apa pun.
        token.cancel();
        assert!(clone.is_cancelled());
    }

    #[test]
    fn laporan_dihentikan_menampilkan_hasil_parsial() {
        let report = RunReport {
            collection: "Toko".to_string(),
            records: vec![RunRecord {
                name: "satu".to_string(),
                method: "GET".to_string(),
                url: "https://a.b/1".to_string(),
                iteration: 0,
                status: Some(200),
                duration_ms: 5,
                passed: true,
                skipped: false,
                error: None,
                tests: Vec::new(),
            }],
            cancelled: true,
            planned_total: 4,
        };
        let summary = report.summary_line();
        assert!(
            summary.contains("dihentikan (1 dari 4 langkah jalan)"),
            "{summary}"
        );
        assert!(report.to_json().contains("\"cancelled\": true"));
        assert!(report.to_json().contains("\"planned_total\": 4"));
        // Laporan lama tanpa field cancelled/planned_total tetap
        // terbaca (serde default).
        let lama: RunReport =
            serde_json::from_str(r#"{"collection":"Toko","records":[]}"#).expect("laporan lama");
        assert!(!lama.cancelled);
        assert_eq!(lama.planned_total, 0);
    }
}
