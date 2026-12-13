//! Model mock server (beta): route dari response examples
//! collection atau operasi `OpenAPI`, matcher
//! method/path/header/query/body, dan response
//! status/header/body/delay. Murni tanpa I/O — server HTTP-nya
//! di `core::service::mock_server`, GUI di `pkg/feature/mock`.

use serde::{Deserialize, Serialize};

use super::models::{Collection, Header, KeyValue, Method};

/// Syarat request masuk agar route cocok. Field kosong = bebas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MockMatcher {
    /// Method wajib; `None` = semua method.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<Method>,
    /// Path pola: segmen `{nama}` cocok satu segmen apa pun,
    /// `*` di akhir cocok sisa path. Mis. `/produk/{id}`.
    pub path: String,
    /// Header wajib ada dengan nilai persis (nama tak peka huruf).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Header>,
    /// Query param wajib ada dengan nilai persis.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub query: Vec<KeyValue>,
    /// Substring yang wajib ada di body request.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body_contains: String,
}

/// Response yang dikembalikan route yang cocok.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockResponseSpec {
    #[serde(default = "default_status")]
    pub status: u16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Header>,
    #[serde(default)]
    pub body: String,
    /// Tunda response sekian milidetik (simulasi latensi).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub delay_ms: u64,
}

fn default_status() -> u16 {
    200
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(value: &u64) -> bool {
    *value == 0
}

impl Default for MockResponseSpec {
    fn default() -> Self {
        Self {
            status: 200,
            headers: Vec::new(),
            body: String::new(),
            delay_ms: 0,
        }
    }
}

/// Satu route mock: matcher + response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockRoute {
    pub name: String,
    pub matcher: MockMatcher,
    pub response: MockResponseSpec,
}

impl MockRoute {
    pub fn new(name: impl Into<String>, method: Method, path: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            matcher: MockMatcher {
                method: Some(method),
                path: path.into(),
                ..MockMatcher::default()
            },
            response: MockResponseSpec::default(),
        }
    }
}

/// Konfigurasi satu mock server tersimpan (`mocks.yaml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockServerConfig {
    pub name: String,
    #[serde(default = "default_port")]
    pub port: u16,
    /// Collection sumber route (untuk dashboard/refresh).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_collection: String,
    #[serde(default)]
    pub routes: Vec<MockRoute>,
}

fn default_port() -> u16 {
    4010
}

impl Default for MockServerConfig {
    fn default() -> Self {
        Self {
            name: "Mock baru".to_string(),
            port: default_port(),
            source_collection: String::new(),
            routes: Vec::new(),
        }
    }
}

impl MockServerConfig {
    /// Route pertama yang cocok dengan request masuk.
    pub fn match_route(&self, request: &IncomingMockRequest) -> Option<&MockRoute> {
        self.routes
            .iter()
            .find(|route| matcher_matches(&route.matcher, request))
    }
}

/// Request HTTP masuk yang sudah di-parse server (core).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IncomingMockRequest {
    pub method: String,
    pub path: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<Header>,
    pub body: String,
}

/// Satu baris log request mock (dashboard GUI + CLI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockLogEntry {
    pub at: String,
    pub method: String,
    pub path: String,
    /// Nama route yang cocok; kosong = tidak ada (404).
    pub matched_route: String,
    pub status: u16,
}

/// Apakah matcher cocok dengan request masuk?
pub fn matcher_matches(matcher: &MockMatcher, request: &IncomingMockRequest) -> bool {
    if let Some(method) = matcher.method {
        if !method.to_string().eq_ignore_ascii_case(&request.method) {
            return false;
        }
    }
    if !path_matches(&matcher.path, &request.path) {
        return false;
    }
    for wanted in &matcher.headers {
        let found = request.headers.iter().any(|header| {
            header.name.eq_ignore_ascii_case(&wanted.name)
                && header.value.trim() == wanted.value.trim()
        });
        if !found {
            return false;
        }
    }
    for wanted in &matcher.query {
        if !wanted.enabled {
            continue;
        }
        let found = request
            .query
            .iter()
            .any(|param| param.key == wanted.key && param.value == wanted.value);
        if !found {
            return false;
        }
    }
    matcher.body_contains.is_empty() || request.body.contains(&matcher.body_contains)
}

/// Cocokkan pola path: `{nama}` = satu segmen, `*` akhir = sisa.
pub fn path_matches(pattern: &str, path: &str) -> bool {
    let pattern = pattern.trim();
    if pattern.is_empty() || pattern == "*" {
        return true;
    }
    let pattern_segments: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let path_segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    for (index, segment) in pattern_segments.iter().enumerate() {
        if *segment == "*" {
            return true;
        }
        let Some(actual) = path_segments.get(index) else {
            return false;
        };
        if segment.starts_with('{') && segment.ends_with('}') {
            continue;
        }
        // Placeholder gaya kita {{var}} juga satu segmen bebas.
        if segment.starts_with("{{") && segment.ends_with("}}") {
            continue;
        }
        if segment != actual {
            return false;
        }
    }
    pattern_segments.len() == path_segments.len()
}

/// Path dari URL request collection: buang origin + query,
/// `{{var}}` dipertahankan sebagai segmen pola.
pub fn path_from_url(url: &str) -> String {
    let without_query = url.split(['?', '#']).next().unwrap_or(url);
    let path = match without_query.find("://") {
        Some(index) => {
            let rest = &without_query[index + 3..];
            match rest.find('/') {
                Some(slash) => &rest[slash..],
                None => "/",
            }
        }
        None => {
            // URL diawali {{baseUrl}}/path: ambil dari '/' pertama
            // sesudah placeholder.
            match without_query.find("}}") {
                Some(end) => {
                    let rest = &without_query[end + 2..];
                    if rest.starts_with('/') {
                        rest
                    } else {
                        "/"
                    }
                }
                None => without_query,
            }
        }
    };
    if path.is_empty() {
        "/".to_string()
    } else if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    }
}

/// Buat mock dari response examples collection: tiap example
/// menjadi route (method+path dari request-nya, status/header/
/// body dari example). Request tanpa example dilewati; bila
/// tidak ada example sama sekali, tiap request HTTP menjadi
/// route 200 JSON kosong agar server tetap berguna.
pub fn mock_from_collection(collection: &Collection, port: u16) -> MockServerConfig {
    let mut routes = Vec::new();
    for request in &collection.requests {
        for example in &request.examples {
            routes.push(MockRoute {
                name: format!("{} — {}", request.name, example.name),
                matcher: MockMatcher {
                    method: Some(request.method),
                    path: path_from_url(&request.url),
                    query: request
                        .query_params
                        .iter()
                        .filter(|param| param.enabled)
                        .cloned()
                        .collect(),
                    ..MockMatcher::default()
                },
                response: MockResponseSpec {
                    status: if example.status == 0 {
                        200
                    } else {
                        example.status
                    },
                    headers: example.headers.clone(),
                    body: example.body.clone(),
                    delay_ms: 0,
                },
            });
        }
    }
    if routes.is_empty() {
        for request in &collection.requests {
            routes.push(MockRoute {
                name: request.name.clone(),
                matcher: MockMatcher {
                    method: Some(request.method),
                    path: path_from_url(&request.url),
                    ..MockMatcher::default()
                },
                response: MockResponseSpec {
                    status: 200,
                    headers: vec![Header::new("Content-Type", "application/json")],
                    body: "{}".to_string(),
                    delay_ms: 0,
                },
            });
        }
    }
    MockServerConfig {
        name: format!("Mock {}", collection.name),
        port,
        source_collection: collection.name.clone(),
        routes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ApiRequest, ResponseExample};

    fn incoming(method: &str, path: &str) -> IncomingMockRequest {
        IncomingMockRequest {
            method: method.to_string(),
            path: path.to_string(),
            ..IncomingMockRequest::default()
        }
    }

    #[test]
    fn pola_path_template_dan_wildcard() {
        assert!(path_matches("/produk/{id}", "/produk/42"));
        assert!(!path_matches("/produk/{id}", "/produk/42/detail"));
        assert!(path_matches("/produk/*", "/produk/42/detail"));
        assert!(path_matches("/produk/{{id}}", "/produk/42"));
        assert!(path_matches("/", "/"));
        assert!(!path_matches("/produk", "/kategori"));
    }

    #[test]
    fn matcher_method_header_query_body() {
        let matcher = MockMatcher {
            method: Some(Method::Post),
            path: "/login".to_string(),
            headers: vec![Header::new("X-App", "nyawit")],
            query: vec![KeyValue::new("mode", "uji")],
            body_contains: "\"nama\"".to_string(),
        };
        let mut request = incoming("POST", "/login");
        request.headers.push(Header::new("x-app", "nyawit"));
        request.query.push(KeyValue::new("mode", "uji"));
        request.body = "{\"nama\":\"a\"}".to_string();
        assert!(matcher_matches(&matcher, &request));
        request.method = "GET".to_string();
        assert!(!matcher_matches(&matcher, &request));
        request.method = "POST".to_string();
        request.body = "{}".to_string();
        assert!(!matcher_matches(&matcher, &request));
    }

    #[test]
    fn mock_dari_examples_collection() {
        let mut request = ApiRequest::new("daftar", Method::Get, "{{baseUrl}}/produk?hal=1");
        request.examples.push(ResponseExample {
            name: "ok".to_string(),
            status: 200,
            headers: vec![Header::new("Content-Type", "application/json")],
            body: "[]".to_string(),
            saved_at: String::new(),
        });
        let collection = Collection {
            name: "Toko".to_string(),
            requests: vec![request],
            ..Collection::default()
        };
        let mock = mock_from_collection(&collection, 4010);
        assert_eq!(mock.routes.len(), 1);
        assert_eq!(mock.routes[0].matcher.path, "/produk");
        assert_eq!(mock.routes[0].response.body, "[]");
        assert!(mock.match_route(&incoming("GET", "/produk")).is_some());
        assert!(mock.match_route(&incoming("POST", "/produk")).is_none());
    }

    #[test]
    fn path_dari_url() {
        assert_eq!(path_from_url("https://a.b/produk/1?x=2"), "/produk/1");
        assert_eq!(path_from_url("{{baseUrl}}/produk"), "/produk");
        assert_eq!(path_from_url("https://a.b"), "/");
    }
}
