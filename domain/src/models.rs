//! Model data: request, response, collection, environment, history,
//! auth, body, query params, dan settings.
//!
//! Pelajaran: enum dengan data membuat keadaan tidak valid mustahil
//! direpresentasikan — `Auth::Bearer` selalu punya token, body
//! GraphQL selalu punya query.

use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
}

impl Method {
    pub fn all() -> [Method; 7] {
        [
            Method::Get,
            Method::Post,
            Method::Put,
            Method::Patch,
            Method::Delete,
            Method::Head,
            Method::Options,
        ]
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
            Method::Head => "HEAD",
            Method::Options => "OPTIONS",
        };
        write!(f, "{s}")
    }
}

impl FromStr for Method {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_uppercase().as_str() {
            "GET" => Ok(Method::Get),
            "POST" => Ok(Method::Post),
            "PUT" => Ok(Method::Put),
            "PATCH" => Ok(Method::Patch),
            "DELETE" => Ok(Method::Delete),
            "HEAD" => Ok(Method::Head),
            "OPTIONS" => Ok(Method::Options),
            other => Err(format!("method tidak dikenal: {other}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    pub name: String,
    pub value: String,
}

impl Header {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Pasangan kunci-nilai yang bisa dimatikan (query params, form).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

impl KeyValue {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            enabled: true,
        }
    }
}

/// Di mana API key diletakkan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ApiKeyPlacement {
    #[default]
    Header,
    Query,
}

/// Autentikasi request, seperti tab Auth di Postman/Insomnia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Auth {
    #[default]
    None,
    Bearer {
        token: String,
    },
    Basic {
        username: String,
        password: String,
    },
    ApiKey {
        key: String,
        value: String,
        #[serde(default)]
        placement: ApiKeyPlacement,
    },
}

impl Auth {
    pub fn label(&self) -> &'static str {
        match self {
            Auth::None => "Tanpa auth",
            Auth::Bearer { .. } => "Bearer",
            Auth::Basic { .. } => "Basic",
            Auth::ApiKey { .. } => "API Key",
        }
    }

    fn substituted(&self, env: &Environment) -> Auth {
        match self {
            Auth::None => Auth::None,
            Auth::Bearer { token } => Auth::Bearer {
                token: substitute(token, env),
            },
            Auth::Basic { username, password } => Auth::Basic {
                username: substitute(username, env),
                password: substitute(password, env),
            },
            Auth::ApiKey {
                key,
                value,
                placement,
            } => Auth::ApiKey {
                key: substitute(key, env),
                value: substitute(value, env),
                placement: *placement,
            },
        }
    }
}

/// Satu field multipart: teks atau file dari disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FormValue {
    Text { value: String },
    File { path: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormField {
    pub name: String,
    pub value: FormValue,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl FormField {
    pub fn text(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: FormValue::Text {
                value: value.into(),
            },
            enabled: true,
        }
    }

    pub fn file(name: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: FormValue::File { path: path.into() },
            enabled: true,
        }
    }
}

/// Body request. Format lama (string JSON polos / null) tetap bisa
/// dibaca supaya collection v0.1 tidak rusak.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RequestBody {
    #[default]
    None,
    Json(String),
    Raw {
        content_type: String,
        text: String,
    },
    FormUrlEncoded(Vec<KeyValue>),
    Multipart(Vec<FormField>),
    GraphQl {
        query: String,
        variables: String,
    },
}

impl RequestBody {
    pub fn label(&self) -> &'static str {
        match self {
            RequestBody::None => "Tanpa body",
            RequestBody::Json(_) => "JSON",
            RequestBody::Raw { .. } => "Raw",
            RequestBody::FormUrlEncoded(_) => "Form URL-encoded",
            RequestBody::Multipart(_) => "Multipart",
            RequestBody::GraphQl { .. } => "GraphQL",
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, RequestBody::None)
    }

    /// Teks body untuk editor (jenis terstruktur dirender key=value).
    pub fn editor_text(&self) -> String {
        match self {
            RequestBody::None => String::new(),
            RequestBody::Json(text) | RequestBody::Raw { text, .. } => text.clone(),
            RequestBody::FormUrlEncoded(rows) => rows
                .iter()
                .map(|r| format!("{}={}", r.key, r.value))
                .collect::<Vec<_>>()
                .join("\n"),
            RequestBody::Multipart(fields) => fields
                .iter()
                .map(|f| match &f.value {
                    FormValue::Text { value } => format!("{}={}", f.name, value),
                    FormValue::File { path } => format!("{}=@{}", f.name, path),
                })
                .collect::<Vec<_>>()
                .join("\n"),
            RequestBody::GraphQl { query, variables } => {
                if variables.trim().is_empty() {
                    query.clone()
                } else {
                    format!("{query}\n---variables---\n{variables}")
                }
            }
        }
    }

    fn substituted(&self, env: &Environment) -> RequestBody {
        match self {
            RequestBody::None => RequestBody::None,
            RequestBody::Json(text) => RequestBody::Json(substitute(text, env)),
            RequestBody::Raw { content_type, text } => RequestBody::Raw {
                content_type: content_type.clone(),
                text: substitute(text, env),
            },
            RequestBody::FormUrlEncoded(rows) => RequestBody::FormUrlEncoded(
                rows.iter()
                    .map(|r| KeyValue {
                        key: substitute(&r.key, env),
                        value: substitute(&r.value, env),
                        enabled: r.enabled,
                    })
                    .collect(),
            ),
            RequestBody::Multipart(fields) => RequestBody::Multipart(
                fields
                    .iter()
                    .map(|f| FormField {
                        name: substitute(&f.name, env),
                        value: match &f.value {
                            FormValue::Text { value } => FormValue::Text {
                                value: substitute(value, env),
                            },
                            FormValue::File { path } => FormValue::File { path: path.clone() },
                        },
                        enabled: f.enabled,
                    })
                    .collect(),
            ),
            RequestBody::GraphQl { query, variables } => RequestBody::GraphQl {
                query: substitute(query, env),
                variables: substitute(variables, env),
            },
        }
    }
}

impl Serialize for RequestBody {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        match self {
            RequestBody::None => serializer.serialize_none(),
            RequestBody::Json(text) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", "json")?;
                map.serialize_entry("text", text)?;
                map.end()
            }
            RequestBody::Raw { content_type, text } => {
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry("type", "raw")?;
                map.serialize_entry("content_type", content_type)?;
                map.serialize_entry("text", text)?;
                map.end()
            }
            RequestBody::FormUrlEncoded(rows) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", "form_urlencoded")?;
                map.serialize_entry("fields", rows)?;
                map.end()
            }
            RequestBody::Multipart(fields) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", "multipart")?;
                map.serialize_entry("fields", fields)?;
                map.end()
            }
            RequestBody::GraphQl { query, variables } => {
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry("type", "graphql")?;
                map.serialize_entry("query", query)?;
                map.serialize_entry("variables", variables)?;
                map.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for RequestBody {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Option::<serde_json::Value>::deserialize(deserializer)?;
        Ok(match value {
            None | Some(serde_json::Value::Null) => RequestBody::None,
            Some(serde_json::Value::String(text)) => {
                if text.trim().is_empty() {
                    RequestBody::None
                } else {
                    RequestBody::Json(text)
                }
            }
            Some(serde_json::Value::Object(map)) => parse_body_object(&map),
            Some(_) => RequestBody::default(),
        })
    }
}

fn parse_body_object(map: &serde_json::Map<String, serde_json::Value>) -> RequestBody {
    let text = |key: &str| {
        map.get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    match map.get("type").and_then(serde_json::Value::as_str) {
        Some("json") => RequestBody::Json(text("text")),
        Some("raw") => RequestBody::Raw {
            content_type: {
                let ct = text("content_type");
                if ct.is_empty() {
                    "text/plain".to_string()
                } else {
                    ct
                }
            },
            text: text("text"),
        },
        Some("form_urlencoded") => RequestBody::FormUrlEncoded(
            map.get("fields")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default(),
        ),
        Some("multipart") => RequestBody::Multipart(
            map.get("fields")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default(),
        ),
        Some("graphql") => RequestBody::GraphQl {
            query: text("query"),
            variables: text("variables"),
        },
        _ => RequestBody::None,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiRequest {
    pub name: String,
    pub method: Method,
    pub url: String,
    #[serde(default)]
    pub headers: Vec<Header>,
    #[serde(default)]
    pub query_params: Vec<KeyValue>,
    #[serde(default)]
    pub auth: Auth,
    #[serde(default)]
    pub body: RequestBody,
    #[serde(default)]
    pub assertions: Vec<crate::assertions::Assertion>,
}

impl ApiRequest {
    pub fn new(name: impl Into<String>, method: Method, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            method,
            url: url.into(),
            headers: Vec::new(),
            query_params: Vec::new(),
            auth: Auth::None,
            body: RequestBody::None,
            assertions: Vec::new(),
        }
    }

    /// Ganti placeholder `{{variabel}}` di URL, header, params, auth,
    /// dan body. Variabel tak dikenal dibiarkan agar kelihatan.
    #[must_use]
    pub fn with_environment(&self, env: &Environment) -> ApiRequest {
        ApiRequest {
            name: self.name.clone(),
            method: self.method,
            url: substitute(&self.url, env),
            headers: self
                .headers
                .iter()
                .map(|h| Header::new(substitute(&h.name, env), substitute(&h.value, env)))
                .collect(),
            query_params: self
                .query_params
                .iter()
                .map(|p| KeyValue {
                    key: substitute(&p.key, env),
                    value: substitute(&p.value, env),
                    enabled: p.enabled,
                })
                .collect(),
            auth: self.auth.substituted(env),
            body: self.body.substituted(env),
            assertions: self.assertions.clone(),
        }
    }
}

fn substitute(input: &str, env: &Environment) -> String {
    let mut out = input.to_string();
    for (key, value) in &env.variables {
        out = out.replace(&format!("{{{{{key}}}}}"), value);
    }
    out
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiResponse {
    pub status: u16,
    pub headers: Vec<Header>,
    pub body: String,
    pub duration_ms: u128,
    pub size_bytes: usize,
}

impl ApiResponse {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn pretty_body(&self) -> String {
        match serde_json::from_str::<serde_json::Value>(&self.body) {
            Ok(value) => serde_json::to_string_pretty(&value).unwrap_or_else(|_| self.body.clone()),
            Err(_) => self.body.clone(),
        }
    }

    pub fn is_json(&self) -> bool {
        serde_json::from_str::<serde_json::Value>(&self.body).is_ok()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub name: String,
    #[serde(default)]
    pub requests: Vec<ApiRequest>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Environment {
    pub name: String,
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
}

impl Environment {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            variables: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub at: String,
    pub request: ApiRequest,
    pub status: u16,
    pub duration_ms: u128,
}

impl HistoryEntry {
    pub fn new(at: String, request: ApiRequest, response: &ApiResponse) -> Self {
        Self {
            at,
            request,
            status: response.status,
            duration_ms: response.duration_ms,
        }
    }
}

/// Pengaturan global yang persisten di disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
    #[serde(default = "default_true")]
    pub follow_redirects: bool,
    #[serde(default = "default_true")]
    pub verify_tls: bool,
    #[serde(default)]
    pub active_environment: Option<String>,
}

fn default_timeout() -> u64 {
    30
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            timeout_secs: default_timeout(),
            follow_redirects: true,
            verify_tls: true,
            active_environment: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitusi_variabel_environment() {
        let mut env = Environment::new("lokal");
        env.variables
            .insert("baseUrl".to_string(), "http://localhost:3000".to_string());
        env.variables
            .insert("token".to_string(), "rahasia".to_string());

        let mut req = ApiRequest::new("ambil user", Method::Get, "{{baseUrl}}/users/1");
        req.auth = Auth::Bearer {
            token: "{{token}}".to_string(),
        };
        req.body = RequestBody::Json("{\"x\":\"{{tidakAda}}\"}".to_string());

        let hasil = req.with_environment(&env);
        assert_eq!(hasil.url, "http://localhost:3000/users/1");
        assert_eq!(
            hasil.auth,
            Auth::Bearer {
                token: "rahasia".to_string()
            }
        );
        assert_eq!(
            hasil.body,
            RequestBody::Json("{\"x\":\"{{tidakAda}}\"}".to_string())
        );
        assert_eq!(req.url, "{{baseUrl}}/users/1");
    }

    #[test]
    fn method_dari_string() {
        assert_eq!("post".parse::<Method>(), Ok(Method::Post));
        assert_eq!("head".parse::<Method>(), Ok(Method::Head));
        assert!("FETCH".parse::<Method>().is_err());
    }

    #[test]
    fn body_format_lama_tetap_terbaca() {
        let lama: ApiRequest = serde_json::from_str(
            r#"{"name":"x","method":"POST","url":"https://a.b","body":"{\"a\":1}"}"#,
        )
        .expect("format lama");
        assert_eq!(lama.body, RequestBody::Json("{\"a\":1}".to_string()));
        let kosong: ApiRequest =
            serde_json::from_str(r#"{"name":"x","method":"GET","url":"https://a.b"}"#)
                .expect("tanpa body");
        assert_eq!(kosong.body, RequestBody::None);
        assert_eq!(kosong.auth, Auth::None);
    }

    #[test]
    fn body_baru_roundtrip() {
        let mut req = ApiRequest::new("gql", Method::Post, "https://a.b/graphql");
        req.body = RequestBody::GraphQl {
            query: "{ me { id } }".to_string(),
            variables: "{}".to_string(),
        };
        req.auth = Auth::ApiKey {
            key: "X-Key".to_string(),
            value: "abc".to_string(),
            placement: ApiKeyPlacement::Query,
        };
        let text = serde_json::to_string(&req).expect("serialisasi");
        let back: ApiRequest = serde_json::from_str(&text).expect("deserialisasi");
        assert_eq!(back, req);
    }
}
