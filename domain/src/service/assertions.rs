//! Assertion: pemeriksaan otomatis atas response.
//!
//! Pelajaran: enum dengan data (algebraic data type) — setiap varian
//! membawa data yang berbeda, dan `match` memaksa semua varian
//! ditangani. Tambah varian baru = compiler menunjuk semua tempat
//! yang harus diperbarui.

use serde::{Deserialize, Serialize};

use crate::models::ApiResponse;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Assertion {
    Status {
        expected: u16,
    },
    BodyContains {
        text: String,
    },
    JsonPathEquals {
        path: String,
        expected: serde_json::Value,
    },
    HeaderEquals {
        name: String,
        expected: String,
    },
    HeaderContains {
        name: String,
        text: String,
    },
    JsonPathExists {
        path: String,
    },
    ResponseTimeBelow {
        // u64, bukan u128: enum bertag di-buffer serde
        // (ContentDeserializer) dan u128 tidak didukung di sana,
        // jadi assertion ini dulu tidak bisa dibaca balik dari
        // JSON/YAML sama sekali.
        max_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AssertionResult {
    pub description: String,
    pub passed: bool,
    pub detail: String,
}

pub fn check_assertions(assertions: &[Assertion], response: &ApiResponse) -> Vec<AssertionResult> {
    assertions
        .iter()
        .map(|assertion| check_one(assertion, response))
        .collect()
}

fn check_one(assertion: &Assertion, response: &ApiResponse) -> AssertionResult {
    match assertion {
        Assertion::Status { expected } => AssertionResult {
            description: format!("status == {expected}"),
            passed: response.status == *expected,
            detail: format!("status aktual {}", response.status),
        },
        Assertion::BodyContains { text } => AssertionResult {
            description: format!("body mengandung {text:?}"),
            passed: response.body.contains(text.as_str()),
            detail: if response.body.contains(text.as_str()) {
                "ditemukan".to_string()
            } else {
                "tidak ditemukan".to_string()
            },
        },
        Assertion::JsonPathEquals { path, expected } => {
            let actual = json_path(&response.body, path);
            AssertionResult {
                description: format!("json {path} == {expected}"),
                passed: actual.as_ref() == Some(expected),
                detail: match actual {
                    Some(value) => format!("aktual {value}"),
                    None => "path tidak ditemukan / body bukan JSON".to_string(),
                },
            }
        }
        Assertion::HeaderEquals { name, expected } => {
            let actual = header_value(response, name);
            AssertionResult {
                description: format!("header {name} == {expected:?}"),
                passed: actual.as_deref() == Some(expected.as_str()),
                detail: format!("aktual {:?}", actual.unwrap_or_default()),
            }
        }
        Assertion::HeaderContains { name, text } => {
            let actual = header_value(response, name).unwrap_or_default();
            AssertionResult {
                description: format!("header {name} mengandung {text:?}"),
                passed: actual.contains(text.as_str()),
                detail: format!("aktual {actual:?}"),
            }
        }
        Assertion::JsonPathExists { path } => AssertionResult {
            description: format!("json {path} ada"),
            passed: json_path(&response.body, path).is_some(),
            detail: String::new(),
        },
        Assertion::ResponseTimeBelow { max_ms } => AssertionResult {
            description: format!("response time < {max_ms} ms"),
            passed: response.duration_ms < u128::from(*max_ms),
            detail: format!("aktual {} ms", response.duration_ms),
        },
    }
}

fn header_value(response: &ApiResponse, name: &str) -> Option<String> {
    response
        .headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case(name))
        .map(|header| header.value.clone())
}

/// Format teks assertion no-code untuk tab Assertions editor,
/// satu per baris:
/// `status == 200`, `body contains teks`, `json data.id == 7`,
/// `json data.id exists`, `header Content-Type contains json`,
/// `header X-App == nyawit`, `time < 1000`.
/// Baris kosong/`#` diabaikan; baris tak dikenal dilewati.
pub fn assertions_from_lines(text: &str) -> Vec<Assertion> {
    text.lines().filter_map(parse_assertion_line).collect()
}

fn parse_assertion_line(line: &str) -> Option<Assertion> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    if let Some(rest) = line.strip_prefix("status ==") {
        return rest
            .trim()
            .parse::<u16>()
            .ok()
            .map(|expected| Assertion::Status { expected });
    }
    if let Some(rest) = line.strip_prefix("body contains ") {
        return Some(Assertion::BodyContains {
            text: rest.trim().to_string(),
        });
    }
    if let Some(rest) = line.strip_prefix("json ") {
        if let Some(path) = rest.strip_suffix(" exists") {
            return Some(Assertion::JsonPathExists {
                path: path.trim().to_string(),
            });
        }
        let (path, expected) = rest.split_once("==")?;
        let expected_text = expected.trim();
        let expected = serde_json::from_str(expected_text)
            .unwrap_or_else(|_| serde_json::Value::String(expected_text.to_string()));
        return Some(Assertion::JsonPathEquals {
            path: path.trim().to_string(),
            expected,
        });
    }
    if let Some(rest) = line.strip_prefix("header ") {
        if let Some((name, text)) = rest.split_once(" contains ") {
            return Some(Assertion::HeaderContains {
                name: name.trim().to_string(),
                text: text.trim().to_string(),
            });
        }
        let (name, expected) = rest.split_once("==")?;
        return Some(Assertion::HeaderEquals {
            name: name.trim().to_string(),
            expected: expected.trim().to_string(),
        });
    }
    if let Some(rest) = line.strip_prefix("time <") {
        return rest
            .trim()
            .trim_end_matches("ms")
            .trim()
            .parse::<u64>()
            .ok()
            .map(|max_ms| Assertion::ResponseTimeBelow { max_ms });
    }
    None
}

/// Kebalikan [`assertions_from_lines`] untuk memuat ke editor.
pub fn assertions_to_lines(assertions: &[Assertion]) -> String {
    assertions
        .iter()
        .map(|assertion| match assertion {
            Assertion::Status { expected } => format!("status == {expected}"),
            Assertion::BodyContains { text } => format!("body contains {text}"),
            Assertion::JsonPathEquals { path, expected } => {
                format!("json {path} == {expected}")
            }
            Assertion::HeaderEquals { name, expected } => {
                format!("header {name} == {expected}")
            }
            Assertion::HeaderContains { name, text } => {
                format!("header {name} contains {text}")
            }
            Assertion::JsonPathExists { path } => format!("json {path} exists"),
            Assertion::ResponseTimeBelow { max_ms } => format!("time < {max_ms}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Path sederhana dipisah titik: `data.user.id`, indeks array `items.0.nama`.
fn json_path(body: &str, path: &str) -> Option<serde_json::Value> {
    let root: serde_json::Value = serde_json::from_str(body).ok()?;
    let mut current = &root;
    for part in path.split('.') {
        current = match current {
            serde_json::Value::Object(map) => map.get(part)?,
            serde_json::Value::Array(items) => items.get(part.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(current.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response() -> ApiResponse {
        ApiResponse {
            status: 200,
            headers: Vec::new(),
            body: "{\"data\":{\"user\":{\"id\":7,\"nama\":\"Ringga\"}},\"items\":[{\"nama\":\"sawit\"}]}"
                .to_string(),
            duration_ms: 12,
            size_bytes: 64,
            timing: None,
        }
    }

    #[test]
    fn semua_assertion_lulus() {
        let assertions = vec![
            Assertion::Status { expected: 200 },
            Assertion::BodyContains {
                text: "Ringga".to_string(),
            },
            Assertion::JsonPathEquals {
                path: "data.user.id".to_string(),
                expected: serde_json::json!(7),
            },
            Assertion::JsonPathEquals {
                path: "items.0.nama".to_string(),
                expected: serde_json::json!("sawit"),
            },
        ];
        let results = check_assertions(&assertions, &response());
        assert!(results.iter().all(|r| r.passed), "{results:?}");
    }

    #[test]
    fn assertion_baru_dan_format_teks() {
        let mut resp = response();
        resp.headers.push(crate::models::Header::new(
            "Content-Type",
            "application/json",
        ));
        let assertions = assertions_from_lines(
            "status == 200\njson data.user.nama == \"Ringga\"\njson data.user.id exists\nheader Content-Type contains json\ntime < 1000\n# komentar\nbaris ngawur",
        );
        assert_eq!(assertions.len(), 5);
        let results = check_assertions(&assertions, &resp);
        assert!(results.iter().all(|r| r.passed), "{results:?}");
        let roundtrip = assertions_from_lines(&assertions_to_lines(&assertions));
        assert_eq!(roundtrip, assertions);
    }

    #[test]
    fn assertion_gagal_terdeteksi() {
        let assertions = vec![
            Assertion::Status { expected: 404 },
            Assertion::JsonPathEquals {
                path: "data.user.umur".to_string(),
                expected: serde_json::json!(30),
            },
        ];
        let results = check_assertions(&assertions, &response());
        assert!(results.iter().all(|r| !r.passed));
    }
}
