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
    }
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
