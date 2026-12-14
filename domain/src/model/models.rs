//! Model data: request, response, collection, environment, history,
//! auth, body, query params, dan settings.
//!
//! Pelajaran: enum dengan data membuat keadaan tidak valid mustahil
//! direpresentasikan — `Auth::Bearer` selalu punya token, body
//! GraphQL selalu punya query.

use serde::{Deserialize, Deserializer, Serialize};

use crate::model::actions::KeyBinding;
use crate::model::scripting::{ScriptMode, Variable};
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

/// Jenis request di editor: HTTP biasa, GraphQL, WebSocket, gRPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RequestKind {
    #[default]
    Http,
    GraphQl,
    WebSocket,
    Grpc,
}

impl RequestKind {
    pub fn all() -> [RequestKind; 4] {
        [
            RequestKind::Http,
            RequestKind::GraphQl,
            RequestKind::WebSocket,
            RequestKind::Grpc,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            RequestKind::Http => "HTTP",
            RequestKind::GraphQl => "GraphQL",
            RequestKind::WebSocket => "WebSocket",
            RequestKind::Grpc => "gRPC",
        }
    }

    #[must_use]
    pub fn next(self) -> RequestKind {
        let all = RequestKind::all();
        let index = all.iter().position(|kind| *kind == self).unwrap_or(0);
        all[(index + 1) % all.len()]
    }
}

impl fmt::Display for RequestKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label())
    }
}

/// Konfigurasi khusus request gRPC. Metadata memakai headers
/// request; data JSON memakai body JSON request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GrpcConfig {
    /// Path file .proto lokal (kosong bila memakai reflection).
    #[serde(default)]
    pub proto_path: String,
    /// Method `pkg.Service/Method`.
    #[serde(default)]
    pub method: String,
    /// Ambil skema dari server reflection, bukan file .proto.
    #[serde(default)]
    pub use_reflection: bool,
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

/// Grant `OAuth2` yang didukung (semua grant klasik Postman/Bruno).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OAuth2Grant {
    #[default]
    ClientCredentials,
    Password,
    AuthorizationCode,
    Implicit,
}

impl OAuth2Grant {
    pub fn label(self) -> &'static str {
        match self {
            OAuth2Grant::ClientCredentials => "client_credentials",
            OAuth2Grant::Password => "password",
            OAuth2Grant::AuthorizationCode => "authorization_code",
            OAuth2Grant::Implicit => "implicit",
        }
    }

    pub fn from_label(text: &str) -> OAuth2Grant {
        match text.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "password" => OAuth2Grant::Password,
            "authorization_code" | "auth_code" | "code" => OAuth2Grant::AuthorizationCode,
            "implicit" => OAuth2Grant::Implicit,
            _ => OAuth2Grant::ClientCredentials,
        }
    }
}

/// Autentikasi request, seperti tab Auth di Postman/Insomnia/Bruno.
/// `Inherit` berarti memakai auth collection (lihat resolusi di
/// `usecases::resolve_auth`); Digest/NTLM adalah challenge-response
/// yang dijalankan core, sisanya ditandatangani murni di domain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Auth {
    #[default]
    None,
    Inherit,
    Bearer {
        #[serde(default)]
        token: String,
    },
    Basic {
        #[serde(default)]
        username: String,
        #[serde(default)]
        password: String,
    },
    ApiKey {
        #[serde(default)]
        key: String,
        #[serde(default)]
        value: String,
        #[serde(default)]
        placement: ApiKeyPlacement,
    },
    Digest {
        #[serde(default)]
        username: String,
        #[serde(default)]
        password: String,
    },
    #[serde(rename = "oauth1")]
    OAuth1 {
        #[serde(default)]
        consumer_key: String,
        #[serde(default)]
        consumer_secret: String,
        #[serde(default)]
        token: String,
        #[serde(default)]
        token_secret: String,
    },
    #[serde(rename = "oauth2")]
    OAuth2 {
        #[serde(default)]
        grant: OAuth2Grant,
        #[serde(default)]
        token_url: String,
        #[serde(default)]
        auth_url: String,
        #[serde(default)]
        client_id: String,
        #[serde(default)]
        client_secret: String,
        #[serde(default)]
        username: String,
        #[serde(default)]
        password: String,
        #[serde(default)]
        scope: String,
        #[serde(default)]
        redirect_uri: String,
        #[serde(default)]
        access_token: String,
        #[serde(default)]
        refresh_token: String,
        /// Kode otorisasi hasil paste dari browser (grant auth-code);
        /// ditukar core menjadi token lalu token disimpan di token store.
        #[serde(default)]
        authorization_code: String,
    },
    #[serde(rename = "aws_sig_v4")]
    AwsSigV4 {
        #[serde(default)]
        access_key: String,
        #[serde(default)]
        secret_key: String,
        #[serde(default)]
        region: String,
        #[serde(default)]
        service: String,
        #[serde(default)]
        session_token: String,
    },
    Wsse {
        #[serde(default)]
        username: String,
        #[serde(default)]
        password: String,
    },
    EdgeGrid {
        #[serde(default)]
        client_token: String,
        #[serde(default)]
        client_secret: String,
        #[serde(default)]
        access_token: String,
    },
    Ntlm {
        #[serde(default)]
        username: String,
        #[serde(default)]
        password: String,
        #[serde(default)]
        domain: String,
    },
}

impl Auth {
    pub fn label(&self) -> &'static str {
        match self {
            Auth::None => "Tanpa auth",
            Auth::Inherit => "Inherit (collection)",
            Auth::Bearer { .. } => "Bearer",
            Auth::Basic { .. } => "Basic",
            Auth::ApiKey { .. } => "API Key",
            Auth::Digest { .. } => "Digest",
            Auth::OAuth1 { .. } => "OAuth 1.0",
            Auth::OAuth2 { .. } => "OAuth 2.0",
            Auth::AwsSigV4 { .. } => "AWS SigV4",
            Auth::Wsse { .. } => "WSSE",
            Auth::EdgeGrid { .. } => "Akamai EdgeGrid",
            Auth::Ntlm { .. } => "NTLM",
        }
    }

    /// Nama jenis stabil untuk editor/CLI (`type=...`).
    pub fn kind_name(&self) -> &'static str {
        match self {
            Auth::None => "none",
            Auth::Inherit => "inherit",
            Auth::Bearer { .. } => "bearer",
            Auth::Basic { .. } => "basic",
            Auth::ApiKey { .. } => "api_key",
            Auth::Digest { .. } => "digest",
            Auth::OAuth1 { .. } => "oauth1",
            Auth::OAuth2 { .. } => "oauth2",
            Auth::AwsSigV4 { .. } => "aws_sig_v4",
            Auth::Wsse { .. } => "wsse",
            Auth::EdgeGrid { .. } => "edgegrid",
            Auth::Ntlm { .. } => "ntlm",
        }
    }

    fn substituted_with(&self, resolver: &mut dyn FnMut(&str) -> Option<String>) -> Auth {
        let mut sub = |value: &String| substitute_with(value, resolver);
        match self {
            Auth::None => Auth::None,
            Auth::Inherit => Auth::Inherit,
            Auth::Bearer { token } => Auth::Bearer { token: sub(token) },
            Auth::Basic { username, password } => Auth::Basic {
                username: sub(username),
                password: sub(password),
            },
            Auth::ApiKey {
                key,
                value,
                placement,
            } => Auth::ApiKey {
                key: sub(key),
                value: sub(value),
                placement: *placement,
            },
            Auth::Digest { username, password } => Auth::Digest {
                username: sub(username),
                password: sub(password),
            },
            Auth::OAuth1 {
                consumer_key,
                consumer_secret,
                token,
                token_secret,
            } => Auth::OAuth1 {
                consumer_key: sub(consumer_key),
                consumer_secret: sub(consumer_secret),
                token: sub(token),
                token_secret: sub(token_secret),
            },
            Auth::OAuth2 {
                grant,
                token_url,
                auth_url,
                client_id,
                client_secret,
                username,
                password,
                scope,
                redirect_uri,
                access_token,
                refresh_token,
                authorization_code,
            } => Auth::OAuth2 {
                grant: *grant,
                token_url: sub(token_url),
                auth_url: sub(auth_url),
                client_id: sub(client_id),
                client_secret: sub(client_secret),
                username: sub(username),
                password: sub(password),
                scope: sub(scope),
                redirect_uri: sub(redirect_uri),
                access_token: sub(access_token),
                refresh_token: sub(refresh_token),
                authorization_code: sub(authorization_code),
            },
            Auth::AwsSigV4 {
                access_key,
                secret_key,
                region,
                service,
                session_token,
            } => Auth::AwsSigV4 {
                access_key: sub(access_key),
                secret_key: sub(secret_key),
                region: sub(region),
                service: sub(service),
                session_token: sub(session_token),
            },
            Auth::Wsse { username, password } => Auth::Wsse {
                username: sub(username),
                password: sub(password),
            },
            Auth::EdgeGrid {
                client_token,
                client_secret,
                access_token,
            } => Auth::EdgeGrid {
                client_token: sub(client_token),
                client_secret: sub(client_secret),
                access_token: sub(access_token),
            },
            Auth::Ntlm {
                username,
                password,
                domain,
            } => Auth::Ntlm {
                username: sub(username),
                password: sub(password),
                domain: sub(domain),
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
    /// Body XML mentah (content-type `text/xml`).
    Xml(String),
    /// Envelope SOAP + header `SOAPAction` (WSDL import batch 4).
    Soap {
        action: String,
        envelope: String,
    },
    /// Query SPARQL (content-type `application/sparql-query`).
    Sparql(String),
    /// File biner dari disk (content-type bisa dipilih).
    Binary {
        path: String,
        content_type: String,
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
            RequestBody::Xml(_) => "XML",
            RequestBody::Soap { .. } => "SOAP",
            RequestBody::Sparql(_) => "SPARQL",
            RequestBody::Binary { .. } => "Binary (file)",
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, RequestBody::None)
    }

    /// Teks body untuk editor (jenis terstruktur dirender key=value).
    pub fn editor_text(&self) -> String {
        match self {
            RequestBody::None => String::new(),
            RequestBody::Json(text)
            | RequestBody::Raw { text, .. }
            | RequestBody::Xml(text)
            | RequestBody::Sparql(text) => text.clone(),
            RequestBody::Binary { path, .. } => path.clone(),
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
            RequestBody::Soap { action, envelope } => {
                if action.trim().is_empty() {
                    envelope.clone()
                } else {
                    format!("SOAPAction: {action}\n---envelope---\n{envelope}")
                }
            }
        }
    }

    fn substituted_with(&self, resolver: &mut dyn FnMut(&str) -> Option<String>) -> RequestBody {
        match self {
            RequestBody::None => RequestBody::None,
            RequestBody::Json(text) => RequestBody::Json(substitute_with(text, resolver)),
            RequestBody::Raw { content_type, text } => RequestBody::Raw {
                content_type: content_type.clone(),
                text: substitute_with(text, resolver),
            },
            RequestBody::FormUrlEncoded(rows) => RequestBody::FormUrlEncoded(
                rows.iter()
                    .map(|r| KeyValue {
                        key: substitute_with(&r.key, resolver),
                        value: substitute_with(&r.value, resolver),
                        enabled: r.enabled,
                    })
                    .collect(),
            ),
            RequestBody::Multipart(fields) => RequestBody::Multipart(
                fields
                    .iter()
                    .map(|f| FormField {
                        name: substitute_with(&f.name, resolver),
                        value: match &f.value {
                            FormValue::Text { value } => FormValue::Text {
                                value: substitute_with(value, resolver),
                            },
                            FormValue::File { path } => FormValue::File { path: path.clone() },
                        },
                        enabled: f.enabled,
                    })
                    .collect(),
            ),
            RequestBody::GraphQl { query, variables } => RequestBody::GraphQl {
                query: substitute_with(query, resolver),
                variables: substitute_with(variables, resolver),
            },
            RequestBody::Xml(text) => RequestBody::Xml(substitute_with(text, resolver)),
            RequestBody::Soap { action, envelope } => RequestBody::Soap {
                action: substitute_with(action, resolver),
                envelope: substitute_with(envelope, resolver),
            },
            RequestBody::Sparql(text) => RequestBody::Sparql(substitute_with(text, resolver)),
            RequestBody::Binary { path, content_type } => RequestBody::Binary {
                path: substitute_with(path, resolver),
                content_type: content_type.clone(),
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
            RequestBody::Xml(text) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", "xml")?;
                map.serialize_entry("text", text)?;
                map.end()
            }
            RequestBody::Soap { action, envelope } => {
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry("type", "soap")?;
                map.serialize_entry("action", action)?;
                map.serialize_entry("envelope", envelope)?;
                map.end()
            }
            RequestBody::Sparql(text) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", "sparql")?;
                map.serialize_entry("text", text)?;
                map.end()
            }
            RequestBody::Binary { path, content_type } => {
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry("type", "binary")?;
                map.serialize_entry("path", path)?;
                map.serialize_entry("content_type", content_type)?;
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
        Some("xml") => RequestBody::Xml(text("text")),
        Some("soap") => RequestBody::Soap {
            action: text("action"),
            envelope: text("envelope"),
        },
        Some("sparql") => RequestBody::Sparql(text("text")),
        Some("binary") => RequestBody::Binary {
            path: text("path"),
            content_type: {
                let ct = text("content_type");
                if ct.is_empty() {
                    "application/octet-stream".to_string()
                } else {
                    ct
                }
            },
        },
        _ => RequestBody::None,
    }
}

/// Header `SOAPAction` dengan nilai ter-quote sesuai SOAP 1.1
/// (action kosong menghasilkan `""`).
pub fn soap_action_header(action: &str) -> Header {
    let trimmed = action.trim();
    let value = if trimmed.starts_with('"') {
        trimmed.to_string()
    } else {
        format!("\"{trimmed}\"")
    };
    Header::new("SOAPAction", value)
}

/// Envelope SOAP 1.1 dasar dari isi body XML.
pub fn soap_envelope(body_xml: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <soap:Envelope xmlns:soap=\"http://schemas.xmlsoap.org/soap/envelope/\">\n\
         \x20 <soap:Body>\n{body_xml}\n  </soap:Body>\n</soap:Envelope>"
    )
}

/// Pengaturan per-request (menimpa Settings global bila diisi).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestSettings {
    /// Timeout detik; `None` = ikut global.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
    /// Maks redirect diikuti; `None` = 10 (atau 0 bila global mati).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_redirects: Option<u32>,
    /// Ikuti redirect; `None` = ikut global.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_redirects: Option<bool>,
    /// Teruskan header auth ke host lain saat redirect (default
    /// false = auth dibuang pada redirect lintas host, aman).
    #[serde(default, skip_serializing_if = "is_false")]
    pub follow_auth_redirect: bool,
    /// Percent-encode URL (spasi, non-ASCII) sebelum kirim.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub url_encoding: bool,
    /// Mode Server-Sent Events: request HTTP (kind `Http`) dibuka
    /// sebagai stream `text/event-stream`, bukan kirim-sekali.
    /// SSE sengaja mode, bukan `RequestKind` baru: ia HTTP GET
    /// biasa dengan header `Accept: text/event-stream`, jadi
    /// format koleksi/import lama tidak perlu varian kind baru.
    #[serde(default, skip_serializing_if = "is_false")]
    pub sse: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // tanda tangan serde skip_serializing_if
fn is_true(value: &bool) -> bool {
    *value
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}

impl RequestSettings {
    pub fn is_default(&self) -> bool {
        *self == RequestSettings::default()
    }
}

impl Default for RequestSettings {
    fn default() -> Self {
        Self {
            timeout_secs: None,
            max_redirects: None,
            follow_redirects: None,
            follow_auth_redirect: false,
            url_encoding: true,
            sse: false,
        }
    }
}

/// Contoh response tersimpan pada request (examples Bruno/Postman).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseExample {
    pub name: String,
    #[serde(default)]
    pub status: u16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Header>,
    #[serde(default)]
    pub body: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub saved_at: String,
}

impl ResponseExample {
    pub fn from_response(
        name: impl Into<String>,
        response: &ApiResponse,
        saved_at: String,
    ) -> Self {
        Self {
            name: name.into(),
            status: response.status,
            headers: response.headers.clone(),
            body: response.body.clone(),
            saved_at,
        }
    }

    pub fn to_response(&self) -> ApiResponse {
        ApiResponse {
            status: self.status,
            headers: self.headers.clone(),
            size_bytes: self.body.len(),
            body: self.body.clone(),
            duration_ms: 0,
            timing: None,
        }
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
    /// Script JS `bru.*` sebelum request dikirim (tab Script).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pre_request_script: String,
    /// Script JS `bru.*` sesudah response diterima (tab Script).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub post_response_script: String,
    /// Script test `test(...)`/`expect(...)` (tab Tests).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tests_script: String,
    /// Nama folder di collection (warisan script/variabel folder).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(default)]
    pub kind: RequestKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grpc: Option<GrpcConfig>,
    /// Tag request (filter sidebar + runner include/exclude).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Dokumentasi Markdown request.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub docs: String,
    /// Contoh response tersimpan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<ResponseExample>,
    /// Pengaturan per-request (timeout/redirect/encoding).
    #[serde(default, skip_serializing_if = "RequestSettings::is_default")]
    pub settings: RequestSettings,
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
            pre_request_script: String::new(),
            post_response_script: String::new(),
            tests_script: String::new(),
            folder: None,
            kind: RequestKind::Http,
            grpc: None,
            tags: Vec::new(),
            docs: String::new(),
            examples: Vec::new(),
            settings: RequestSettings::default(),
        }
    }

    /// Ganti placeholder `{{variabel}}` di URL, header, params, auth,
    /// dan body. Variabel tak dikenal dibiarkan agar kelihatan.
    #[must_use]
    pub fn with_environment(&self, env: &Environment) -> ApiRequest {
        self.with_resolver(&mut |name| env.variables.get(name).cloned())
    }

    /// Seperti `with_environment`, tetapi resolver bebas (scope
    /// berlapis + dynamic var + prompt variable dari scripting).
    /// Script/assertion/folder ikut terbawa apa adanya.
    #[must_use]
    pub fn with_resolver(&self, resolver: &mut dyn FnMut(&str) -> Option<String>) -> ApiRequest {
        ApiRequest {
            name: self.name.clone(),
            method: self.method,
            url: substitute_with(&self.url, resolver),
            headers: self
                .headers
                .iter()
                .map(|h| {
                    Header::new(
                        substitute_with(&h.name, resolver),
                        substitute_with(&h.value, resolver),
                    )
                })
                .collect(),
            query_params: self
                .query_params
                .iter()
                .map(|p| KeyValue {
                    key: substitute_with(&p.key, resolver),
                    value: substitute_with(&p.value, resolver),
                    enabled: p.enabled,
                })
                .collect(),
            auth: self.auth.substituted_with(resolver),
            body: self.body.substituted_with(resolver),
            assertions: self.assertions.clone(),
            pre_request_script: self.pre_request_script.clone(),
            post_response_script: self.post_response_script.clone(),
            tests_script: self.tests_script.clone(),
            folder: self.folder.clone(),
            kind: self.kind,
            grpc: self.grpc.as_ref().map(|grpc| GrpcConfig {
                proto_path: substitute_with(&grpc.proto_path, resolver),
                method: grpc.method.clone(),
                use_reflection: grpc.use_reflection,
            }),
            tags: self.tags.clone(),
            docs: self.docs.clone(),
            examples: self.examples.clone(),
            settings: self.settings.clone(),
        }
    }
}

pub(crate) fn substitute(input: &str, env: &Environment) -> String {
    substitute_with(input, &mut |name| env.variables.get(name).cloned())
}

/// Substitusi placeholder `{{nama}}` satu per satu (bukan
/// replace-semua) agar dynamic var menghasilkan nilai berbeda di
/// tiap kemunculan. Resolver menerima nama persis di dalam kurung
/// (termasuk `$randomUUID` dan `?prompt`); `None` berarti
/// placeholder dibiarkan apa adanya agar kelihatan.
pub fn substitute_with(input: &str, resolver: &mut dyn FnMut(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find("}}") {
            let name = after[..end].trim();
            if let Some(value) = resolver(name) {
                out.push_str(&value);
            } else {
                out.push_str("{{");
                out.push_str(&after[..end]);
                out.push_str("}}");
            }
            rest = &after[end + 2..];
        } else {
            out.push_str(&rest[start..]);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

/// Nama prompt variable `{{?nama}}` yang muncul di teks (unik,
/// urut kemunculan) — untuk diminta sekali sebelum run.
pub fn prompt_variables_in(input: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = input;
    while let Some(start) = rest.find("{{?") {
        let after = &rest[start + 3..];
        match after.find("}}") {
            Some(end) => {
                let name = after[..end].trim().to_string();
                if !name.is_empty() && !names.contains(&name) {
                    names.push(name);
                }
                rest = &after[end + 2..];
            }
            None => break,
        }
    }
    names
}

/// Rincian waktu satu pengiriman HTTP (tab Response > Timeline),
/// diukur mesin transport pada koneksi yang benar-benar dipakai.
///
/// Fase koneksi (`dns_ms`/`connect_ms`) adalah milik percobaan
/// terakhir (hop redirect / retry auth terakhir); `total_ms`
/// mencakup seluruh percobaan. `connect_ms` menggabungkan TCP +
/// handshake TLS (dan CONNECT proxy bila ada): reqwest tidak
/// mengekspos titik pisah TCP/TLS pada koneksinya, jadi keduanya
/// tidak dipecah agar angkanya tidak mengarang. Fase bernilai
/// `None` berarti tidak terjadi pada percobaan terakhir — mis.
/// koneksi dipakai ulang dari pool (redirect/auth), host berupa
/// IP langsung (tanpa DNS), atau DNS diselesaikan proxy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ResponseTiming {
    /// Resolusi DNS host tujuan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns_ms: Option<u128>,
    /// Pembentukan koneksi di luar DNS: TCP + TLS (+ proxy CONNECT).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connect_ms: Option<u128>,
    /// Menunggu byte pertama: request terkirim sampai header
    /// response diterima, di luar waktu pembentukan koneksi.
    #[serde(default)]
    pub ttfb_ms: u128,
    /// Membaca body response sampai selesai.
    #[serde(default)]
    pub download_ms: u128,
    /// Total seluruh pengiriman, sama dengan `duration_ms`.
    #[serde(default)]
    pub total_ms: u128,
    /// Jumlah percobaan HTTP (1 + redirect/retry auth).
    #[serde(default = "default_attempts")]
    pub attempts: u32,
}

fn default_attempts() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ApiResponse {
    #[serde(default)]
    pub status: u16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Header>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    #[serde(default)]
    pub duration_ms: u128,
    #[serde(default)]
    pub size_bytes: usize,
    /// Rincian fase waktu; `None` untuk response lama/contoh yang
    /// tidak diukur mesin transport.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing: Option<ResponseTiming>,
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

/// Folder di dalam collection: variabel + script/test yang
/// diwarisi request dengan `folder` = nama folder ini.
/// Urutan eksekusi pre-request: collection -> folder -> request;
/// post-response/tests/assertions: request -> folder -> collection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Folder {
    /// Path folder bersarang, mis. `Produk/Detail` (nama daun =
    /// segmen terakhir). Request menunjuk path ini di `folder`.
    pub name: String,
    /// Auth folder; `Inherit` (default) = ikut folder induk/
    /// collection, nilai lain menimpa untuk request di dalamnya.
    #[serde(
        default = "default_inherit_auth",
        skip_serializing_if = "is_inherit_auth"
    )]
    pub auth: Auth,
    /// Header yang diwarisi request di folder ini (request menang
    /// bila nama sama).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Header>,
    /// Dokumentasi Markdown folder.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub docs: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<Variable>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pre_request_script: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub post_response_script: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tests_script: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assertions: Vec<crate::assertions::Assertion>,
}

fn default_inherit_auth() -> Auth {
    Auth::Inherit
}

fn is_inherit_auth(auth: &Auth) -> bool {
    matches!(auth, Auth::Inherit)
}

/// Preset nilai bawaan request baru di collection (batch 7):
/// method/URL/header/body/auth awal yang dipakai saat membuat
/// request dari preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RequestPreset {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<Method>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Header>,
    #[serde(default)]
    pub auth: Auth,
    #[serde(default)]
    pub body: RequestBody,
}

impl RequestPreset {
    /// Buat request baru dari preset ini.
    pub fn to_request(&self) -> ApiRequest {
        let mut request = ApiRequest::new(
            if self.name.trim().is_empty() {
                "Request preset".to_string()
            } else {
                self.name.clone()
            },
            self.method.unwrap_or(Method::Get),
            self.url.clone(),
        );
        request.headers.clone_from(&self.headers);
        request.auth.clone_from(&self.auth);
        request.body.clone_from(&self.body);
        request
    }
}

/// Pengaturan protobuf collection (batch 7): path file .proto
/// yang dikenal collection + folder import tambahan. Request
/// gRPC tanpa `proto_path` memakai path pertama di sini.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ProtobufSettings {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proto_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub import_dirs: Vec<String>,
}

impl ProtobufSettings {
    pub fn is_empty(&self) -> bool {
        self.proto_paths.is_empty() && self.import_dirs.is_empty()
    }

    pub fn first_proto(&self) -> Option<&str> {
        self.proto_paths
            .iter()
            .map(|path| path.trim())
            .find(|path| !path.is_empty())
    }
}

/// Proxy khusus collection (batch 7); menimpa proxy global
/// untuk request collection ini bila terisi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CollectionProxy {
    #[serde(default)]
    pub mode: ProxyMode,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bypass: String,
    /// Sumber PAC khusus collection (path file / URL http).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pac_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Collection {
    pub name: String,
    /// Header tingkat collection, diwarisi semua request
    /// (folder/request menang bila nama sama).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Header>,
    /// Dokumentasi Markdown collection.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub docs: String,
    /// Auth tingkat collection; request `Auth::Inherit` memakainya.
    #[serde(default)]
    pub auth: Auth,
    /// Variabel scope collection (`bru.getCollectionVar`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<Variable>,
    /// Script tingkat collection, diwarisi semua request.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pre_request_script: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub post_response_script: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tests_script: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assertions: Vec<crate::assertions::Assertion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<Folder>,
    #[serde(default)]
    pub requests: Vec<ApiRequest>,
    /// Preset nilai bawaan request baru (batch 7).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<RequestPreset>,
    /// Path .proto collection untuk request gRPC (batch 7).
    #[serde(default, skip_serializing_if = "ProtobufSettings::is_empty")]
    pub protobuf: ProtobufSettings,
    /// Proxy khusus collection; `None` = ikut global (batch 7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<CollectionProxy>,
    /// Sertifikat klien mTLS khusus collection (batch 7),
    /// digabung di atas cert global (collection menang per host).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub client_certs: Vec<ClientCert>,
    /// CA kustom khusus collection; kosong = ikut global.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub custom_ca_path: String,
    /// Collection App HTML/JS (beta): dirender sebagai teks/
    /// preview + dibuka di browser sistem (GPUI tanpa webview).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub app_html: String,
    /// Sumber sinkronisasi `OpenAPI` collection ini (batch 7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub openapi: Option<crate::model::spec::OpenApiSync>,
}

impl Collection {
    /// Folder milik request (berdasarkan `request.folder`).
    pub fn folder_of(&self, request: &ApiRequest) -> Option<&Folder> {
        let name = request.folder.as_deref()?;
        self.folders.iter().find(|folder| folder.name == name)
    }

    /// Rantai folder request dari akar ke daun (`a`, `a/b`, ...)
    /// untuk inheritance variabel/script/auth/header bersarang.
    pub fn folder_chain(&self, request: &ApiRequest) -> Vec<&Folder> {
        let Some(path) = request.folder.as_deref() else {
            return Vec::new();
        };
        let mut chain = Vec::new();
        let mut prefix = String::new();
        for segment in path.split('/').filter(|segment| !segment.is_empty()) {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(segment);
            if let Some(folder) = self.folders.iter().find(|folder| folder.name == prefix) {
                chain.push(folder);
            }
        }
        chain
    }

    /// Auth efektif untuk `Auth::Inherit`: folder terdalam yang
    /// auth-nya bukan Inherit, selain itu auth collection.
    pub fn inherited_auth(&self, request: &ApiRequest) -> Auth {
        for folder in self.folder_chain(request).into_iter().rev() {
            if !matches!(folder.auth, Auth::Inherit) {
                return folder.auth.clone();
            }
        }
        self.auth.clone()
    }

    /// Header warisan collection -> folder akar..daun (yang lebih
    /// dalam menang per nama, urutan kemunculan pertama dipertahan).
    pub fn inherited_headers(&self, request: &ApiRequest) -> Vec<Header> {
        let mut out: Vec<Header> = Vec::new();
        let mut push = |headers: &[Header]| {
            for header in headers {
                if let Some(existing) = out
                    .iter_mut()
                    .find(|h| h.name.eq_ignore_ascii_case(&header.name))
                {
                    existing.value.clone_from(&header.value);
                } else {
                    out.push(header.clone());
                }
            }
        };
        push(&self.headers);
        for folder in self.folder_chain(request) {
            push(&folder.headers);
        }
        out
    }

    /// Settings efektif untuk request collection ini: proxy/
    /// certs/CA khusus collection menimpa global (batch 7).
    pub fn effective_settings(&self, global: &Settings) -> Settings {
        let mut settings = global.clone();
        if let Some(proxy) = &self.proxy {
            settings.proxy_mode = proxy.mode;
            settings.proxy_url.clone_from(&proxy.url);
            settings.proxy_bypass.clone_from(&proxy.bypass);
            settings.proxy_pac_url.clone_from(&proxy.pac_url);
        }
        for cert in &self.client_certs {
            settings
                .client_certs
                .retain(|existing| !existing.host.eq_ignore_ascii_case(&cert.host));
            settings.client_certs.push(cert.clone());
        }
        if !self.custom_ca_path.trim().is_empty() {
            settings.custom_ca_path.clone_from(&self.custom_ca_path);
        }
        settings
    }

    /// Request baru dari preset bernama (atau preset pertama).
    pub fn request_from_preset(&self, name: Option<&str>) -> Option<ApiRequest> {
        let preset = match name {
            Some(name) => self
                .presets
                .iter()
                .find(|preset| preset.name.eq_ignore_ascii_case(name))?,
            None => self.presets.first()?,
        };
        Some(preset.to_request())
    }

    /// Semua tag unik di collection (urut abjad).
    pub fn all_tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = Vec::new();
        for request in &self.requests {
            for tag in &request.tags {
                if !tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                    tags.push(tag.clone());
                }
            }
        }
        tags.sort_by_key(|tag| tag.to_ascii_lowercase());
        tags
    }
}

/// Nama daun path folder (`a/b` -> `b`).
pub fn folder_leaf(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Path induk folder (`a/b` -> `a`, `a` -> None).
pub fn folder_parent(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(parent, _)| parent)
}

/// Scope environment (batch 7): `workspace` hanya di workspace
/// pemiliknya, `global` tersedia di semua workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EnvScope {
    #[default]
    Workspace,
    Global,
}

impl EnvScope {
    pub fn label(self) -> &'static str {
        match self {
            EnvScope::Workspace => "workspace",
            EnvScope::Global => "global",
        }
    }

    pub fn from_label(text: &str) -> EnvScope {
        if text.trim().eq_ignore_ascii_case("global") {
            EnvScope::Global
        } else {
            EnvScope::Workspace
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Environment {
    pub name: String,
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Nama variabel secret: nilainya dimask di UI/log.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secrets: Vec<String>,
    #[serde(default, skip_serializing_if = "is_workspace_scope")]
    pub scope: EnvScope,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // tanda tangan serde skip_serializing_if
fn is_workspace_scope(scope: &EnvScope) -> bool {
    *scope == EnvScope::Workspace
}

impl Environment {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            variables: BTreeMap::new(),
            secrets: Vec::new(),
            scope: EnvScope::Workspace,
        }
    }
}

/// Batas body response yang disimpan per entri riwayat (byte).
/// Body lebih besar dipotong di batas karakter terdekat dan diberi
/// penanda [`HISTORY_BODY_TRUNCATION_MARKER`]; `size_bytes` response
/// tetap ukuran aslinya. 64 KiB cukup untuk kebanyakan JSON dan
/// menjaga `history.yaml` (maks 200 entri, ditulis ulang tiap
/// append) tidak membengkak tanpa batas.
pub const HISTORY_RESPONSE_BODY_MAX_BYTES: usize = 64 * 1024;

/// Penanda yang ditempel di akhir body response riwayat yang
/// dipotong karena melewati [`HISTORY_RESPONSE_BODY_MAX_BYTES`].
pub const HISTORY_BODY_TRUNCATION_MARKER: &str =
    "\n… [body dipotong untuk riwayat; kirim ulang untuk response penuh]";

/// Satu entri riwayat pengiriman: request yang dikirim + response
/// penuhnya (status/headers/body/timing), agar klik riwayat bisa
/// memulihkan keduanya ke workbench tanpa kirim ulang.
///
/// `status`/`duration_ms` dipertahankan sebagai ringkasan daftar
/// (dan kompatibilitas file lama); `response` adalah salinan penuh
/// yang body-nya sudah dibatasi [`HISTORY_RESPONSE_BODY_MAX_BYTES`].
/// File riwayat lama tanpa `response` tetap terbaca
/// (`response: None`) dan dipulihkan sebagai ringkasan saja.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub at: String,
    pub request: ApiRequest,
    pub status: u16,
    pub duration_ms: u128,
    /// Response penuh tercatat; `None` hanya untuk entri lama
    /// (sebelum response disimpan) atau entri buatan manual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<ApiResponse>,
    /// Body di `response` dipotong oleh batas riwayat.
    #[serde(default, skip_serializing_if = "is_false")]
    pub response_body_truncated: bool,
}

impl HistoryEntry {
    pub fn new(at: String, request: ApiRequest, response: &ApiResponse) -> Self {
        let mut entry = Self {
            at,
            request,
            status: response.status,
            duration_ms: response.duration_ms,
            response: Some(response.clone()),
            response_body_truncated: false,
        };
        entry.cap_response_body(HISTORY_RESPONSE_BODY_MAX_BYTES);
        entry
    }

    /// Potong body response tersimpan sampai `max_bytes` (di batas
    /// karakter UTF-8) + penanda pemotongan. Idempoten untuk batas
    /// yang sama; mengembalikan `true` bila pemotongan terjadi.
    /// Dipakai `new()` dan storage (entri literal lama yang body-nya
    /// belum dibatasi ikut dirapikan saat append berikutnya).
    pub fn cap_response_body(&mut self, max_bytes: usize) -> bool {
        let Some(response) = &mut self.response else {
            return false;
        };
        if response.body.len() <= max_bytes {
            return false;
        }
        let mut cut = max_bytes;
        while cut > 0 && !response.body.is_char_boundary(cut) {
            cut -= 1;
        }
        response.body.truncate(cut);
        response.body.push_str(HISTORY_BODY_TRUNCATION_MARKER);
        self.response_body_truncated = true;
        true
    }

    /// Response untuk dipulihkan ke workbench saat entri diklik:
    /// response penuh tersimpan bila ada, selain itu ringkasan
    /// status+durasi entri lama (body/headers memang tidak pernah
    /// disimpan untuk entri tersebut).
    #[must_use]
    pub fn restored_response(&self) -> ApiResponse {
        self.response.clone().unwrap_or_else(|| ApiResponse {
            status: self.status,
            headers: Vec::new(),
            body: format!(
                "(dari riwayat {})\nStatus {} · {} ms\n\
                 Body/headers response tidak disimpan di riwayat lama; \
                 kirim ulang untuk melihat response penuh.",
                self.at, self.status, self.duration_ms
            ),
            duration_ms: self.duration_ms,
            size_bytes: 0,
            timing: None,
        })
    }
}

/// Mode proxy global.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    /// Tanpa proxy sama sekali (abaikan env sistem).
    #[default]
    Off,
    /// Proxy manual dari `proxy_url` (http/https/socks5) + bypass.
    Manual,
    /// Ikuti proxy sistem dari env `HTTP_PROXY/HTTPS_PROXY/NO_PROXY`.
    System,
    /// Proxy Auto-Config: evaluasi `FindProxyForURL` subset dasar
    /// dari `proxy_pac_url` (path file lokal / URL http) per request.
    Pac,
}

impl ProxyMode {
    pub fn label(self) -> &'static str {
        match self {
            ProxyMode::Off => "off",
            ProxyMode::Manual => "manual",
            ProxyMode::System => "system",
            ProxyMode::Pac => "pac",
        }
    }

    #[must_use]
    pub fn next(self) -> ProxyMode {
        match self {
            ProxyMode::Off => ProxyMode::Manual,
            ProxyMode::Manual => ProxyMode::System,
            ProxyMode::System => ProxyMode::Pac,
            ProxyMode::Pac => ProxyMode::Off,
        }
    }
}

/// Sertifikat klien mTLS untuk satu host (persis atau `*.domain`).
/// File PEM (cert+key, key boleh terenkripsi PKCS#8) atau PKCS#12
/// (`.p12`/`.pfx`, modern PBES2-AES maupun legacy).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ClientCert {
    pub host: String,
    pub cert_path: String,
    #[serde(default)]
    pub passphrase: String,
}

impl ClientCert {
    /// Apakah entri ini berlaku untuk `host` request.
    pub fn matches_host(&self, host: &str) -> bool {
        let pattern = self.host.trim().to_ascii_lowercase();
        let host = host.to_ascii_lowercase();
        if pattern == "*" || pattern == host {
            return true;
        }
        match pattern.strip_prefix("*.") {
            Some(suffix) => host == suffix || host.ends_with(&format!(".{suffix}")),
            None => false,
        }
    }
}

/// Satu-satunya style tema v2: Hutan Malam. Nilai lama di
/// settings.yaml diterima sebagai alias agar data v1 tetap terbuka.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeStyle {
    #[default]
    #[serde(
        alias = "material3",
        alias = "glass",
        alias = "brutalist",
        alias = "soft",
        alias = "terminal",
        alias = "minimal-light"
    )]
    HutanMalam,
}

impl ThemeStyle {
    pub fn all() -> [ThemeStyle; 1] {
        [ThemeStyle::HutanMalam]
    }

    pub fn slug(self) -> &'static str {
        "hutan-malam"
    }

    pub fn label(self) -> &'static str {
        "Hutan Malam"
    }

    pub fn from_slug(_text: &str) -> Option<ThemeStyle> {
        Some(ThemeStyle::HutanMalam)
    }
}

/// Pengaturan global yang persisten di disk.
#[allow(clippy::struct_excessive_bools)] // toggle preferences memang bool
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
    #[serde(default)]
    pub proxy_mode: ProxyMode,
    #[serde(default)]
    pub proxy_url: String,
    /// Daftar bypass proxy dipisah koma, mis. `localhost,*.internal`.
    #[serde(default)]
    pub proxy_bypass: String,
    /// Sumber PAC (mode `pac`): path file `.pac` lokal atau URL
    /// `http://...` yang diambil per request.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub proxy_pac_url: String,
    /// Path file PEM CA kustom tambahan (boleh bundle banyak CA).
    #[serde(default)]
    pub custom_ca_path: String,
    #[serde(default)]
    pub client_certs: Vec<ClientCert>,
    #[serde(default = "default_true")]
    pub cookies_enabled: bool,
    /// Mode sandbox script: safe (default) / developer (akses
    /// file/env proses hanya lewat `bru.*`, lihat docs/SCRIPTING.md).
    #[serde(default)]
    pub script_mode: ScriptMode,
    /// Batas waktu satu script (detik), interrupt `QuickJS`.
    #[serde(default = "default_script_timeout")]
    pub script_timeout_secs: u64,
    /// Variabel scope global (`bru.getGlobalVar`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub global_variables: Vec<Variable>,
    /// Nilai prompt variable `{{?nama}}` yang diisi di GUI Settings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prompt_variables: Vec<Variable>,
    /// Style tema komponen (kontrak `ThemeStyle` pkg/ui); diganti
    /// live dari Settings, tersimpan di settings.yaml.
    #[serde(default)]
    pub theme_style: ThemeStyle,
    /// Palet warna aksen opsional (nama preset / hex `#RRGGBB`);
    /// `None` memakai warna aksen bawaan style aktif.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_palette: Option<String>,
    /// Keybinding kustom (menimpa bawaan per aksi; kosong =
    /// semua bawaan). Diedit di Preferences > Keybindings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keybindings: Vec<KeyBinding>,
    /// Auto-save tab kotor berkala (Preferences > General).
    #[serde(default)]
    pub auto_save: bool,
    #[serde(default = "default_auto_save_delay")]
    pub auto_save_delay_secs: u64,
    /// Ukuran font dasar UI (Preferences > Display).
    #[serde(default = "default_font_size")]
    pub font_size: u16,
    /// Zoom UI persen 50..=200 (Ctrl+= / Ctrl+-); menskala tema
    /// live (tipografi + densitas) bersama `font_size`.
    #[serde(default = "default_zoom")]
    pub zoom_percent: u16,
    /// Lebar drawer sidebar hasil drag splitter (px, persisten).
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: u16,
    /// Tinggi panel response hasil drag splitter (px, persisten).
    #[serde(default = "default_response_height")]
    pub response_height: u16,
    /// Dialog onboarding pertama sudah ditutup.
    #[serde(default)]
    pub onboarding_done: bool,
    #[serde(default = "default_true")]
    pub notifications_enabled: bool,
    /// Cek rilis GitHub saat aplikasi dibuka (hanya notifikasi,
    /// tidak pernah memasang diam-diam).
    #[serde(default = "default_true")]
    pub check_updates_on_start: bool,
    /// Endpoint AI `OpenAI`-compatible (asisten AI batch 7).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ai_endpoint: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ai_model: String,
    /// API key AI: hanya di settings.yaml lokal, dimask di
    /// UI/log, tidak pernah ikut export.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ai_api_key: String,
    /// Toggle fitur beta (Preferences > Beta).
    #[serde(default = "default_true")]
    pub beta_mock_server: bool,
    #[serde(default)]
    pub beta_ai_assistant: bool,
    #[serde(default)]
    pub beta_collection_apps: bool,
}

fn default_auto_save_delay() -> u64 {
    30
}

fn default_font_size() -> u16 {
    14
}

fn default_zoom() -> u16 {
    100
}

fn default_sidebar_width() -> u16 {
    300
}

fn default_response_height() -> u16 {
    320
}

fn default_script_timeout() -> u64 {
    10
}

fn default_timeout() -> u64 {
    30
}

impl Settings {
    /// Konfigurasi penyedia AI dari field settings.
    pub fn ai_provider(&self) -> crate::model::ai::AiProvider {
        crate::model::ai::AiProvider {
            endpoint: self.ai_endpoint.clone(),
            model: self.ai_model.clone(),
            api_key: self.ai_api_key.clone(),
        }
    }

    /// Salinan aman-export/log: API key AI dikosongkan.
    #[must_use]
    pub fn redacted(&self) -> Settings {
        let mut settings = self.clone();
        settings.ai_api_key.clear();
        settings
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            timeout_secs: default_timeout(),
            follow_redirects: true,
            verify_tls: true,
            active_environment: None,
            proxy_mode: ProxyMode::Off,
            proxy_url: String::new(),
            proxy_bypass: String::new(),
            proxy_pac_url: String::new(),
            custom_ca_path: String::new(),
            client_certs: Vec::new(),
            cookies_enabled: true,
            script_mode: ScriptMode::Safe,
            script_timeout_secs: default_script_timeout(),
            global_variables: Vec::new(),
            prompt_variables: Vec::new(),
            theme_style: ThemeStyle::HutanMalam,
            accent_palette: None,
            keybindings: Vec::new(),
            auto_save: false,
            auto_save_delay_secs: default_auto_save_delay(),
            font_size: default_font_size(),
            zoom_percent: default_zoom(),
            sidebar_width: default_sidebar_width(),
            response_height: default_response_height(),
            onboarding_done: false,
            notifications_enabled: true,
            check_updates_on_start: true,
            ai_endpoint: String::new(),
            ai_model: String::new(),
            ai_api_key: String::new(),
            beta_mock_server: true,
            beta_ai_assistant: true,
            beta_collection_apps: true,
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
    fn body_xml_soap_dan_kind_roundtrip() {
        let mut req = ApiRequest::new("soap", Method::Post, "https://a.b/soap");
        req.kind = RequestKind::Grpc;
        req.grpc = Some(GrpcConfig {
            proto_path: "echo.proto".to_string(),
            method: "pkg.Echo/Echo".to_string(),
            use_reflection: false,
        });
        req.body = RequestBody::Soap {
            action: "urn:Echo".to_string(),
            envelope: soap_envelope("<Echo/>"),
        };
        assert_eq!(soap_action_header("urn:Echo").value, "\"urn:Echo\"");
        assert_eq!(soap_action_header("\"urn:Echo\"").value, "\"urn:Echo\"");
        assert!(req.body.editor_text().contains("SOAPAction: urn:Echo"));
        let text = serde_json::to_string(&req).expect("serialisasi");
        let back: ApiRequest = serde_json::from_str(&text).expect("deserialisasi");
        assert_eq!(back, req);

        let xml = RequestBody::Xml("<a/>".to_string());
        assert_eq!(xml.label(), "XML");
        assert_eq!(RequestKind::Http.next(), RequestKind::GraphQl);
    }

    #[test]
    fn mode_sse_roundtrip_dan_default_mati() {
        // SSE adalah mode di atas HTTP: flag tersimpan hanya bila
        // menyala, request lama tanpa flag terbaca mati.
        let mut req = ApiRequest::new("events", Method::Get, "https://a.b/events");
        req.settings.sse = true;
        let text = serde_json::to_string(&req).expect("serialisasi");
        assert!(text.contains("\"sse\":true"));
        let back: ApiRequest = serde_json::from_str(&text).expect("deserialisasi");
        assert!(back.settings.sse);
        assert_eq!(back.kind, RequestKind::Http);

        let plain = ApiRequest::new("biasa", Method::Get, "https://a.b");
        let text = serde_json::to_string(&plain).expect("serialisasi");
        assert!(!text.contains("\"sse\""));
        let back: ApiRequest = serde_json::from_str(&text).expect("deserialisasi");
        assert!(!back.settings.sse);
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

    #[test]
    fn theme_style_settings_roundtrip_dan_default_lama() {
        for style in ThemeStyle::all() {
            assert_eq!(ThemeStyle::from_slug(style.slug()), Some(style));
            let settings = Settings {
                theme_style: style,
                ..Settings::default()
            };
            let text = serde_json::to_string(&settings).expect("serialisasi settings");
            assert!(text.contains(&format!("\"theme_style\":\"{}\"", style.slug())));
            let back: Settings = serde_json::from_str(&text).expect("deserialisasi settings");
            assert_eq!(back.theme_style, style);
        }
        // settings.yaml lama tanpa theme_style -> Material 3.
        let lama: Settings = serde_json::from_str("{}").expect("settings kosong");
        assert_eq!(lama.theme_style, ThemeStyle::HutanMalam);
        assert_eq!(
            ThemeStyle::from_slug("tidak-ada"),
            Some(ThemeStyle::HutanMalam)
        );
    }

    #[test]
    fn history_menyimpan_response_penuh() {
        let response = ApiResponse {
            status: 201,
            headers: vec![Header::new("content-type", "application/json")],
            body: "{\"ok\":true}".to_string(),
            duration_ms: 42,
            size_bytes: 11,
            timing: Some(ResponseTiming {
                dns_ms: Some(3),
                connect_ms: Some(9),
                ttfb_ms: 25,
                download_ms: 5,
                total_ms: 42,
                attempts: 1,
            }),
        };
        let entry = HistoryEntry::new(
            "2026-12-14 01:00:00".to_string(),
            ApiRequest::new("buat", Method::Post, "https://a.b/buat"),
            &response,
        );
        assert_eq!(entry.status, 201);
        assert_eq!(entry.duration_ms, 42);
        assert!(!entry.response_body_truncated);
        assert_eq!(entry.restored_response(), response);
        let text = serde_json::to_string(&entry).expect("serialisasi history");
        let back: HistoryEntry = serde_json::from_str(&text).expect("deserialisasi history");
        assert_eq!(back, entry);
    }

    #[test]
    fn history_lama_tanpa_response_tetap_terbaca() {
        // Bentuk history.yaml sebelum response penuh disimpan:
        // hanya at/request/status/duration_ms.
        let lama: HistoryEntry = serde_json::from_str(
            r#"{"at":"2026-12-14 01:00:00","request":{"name":"ambil","method":"GET","url":"https://a.b"},"status":200,"duration_ms":42}"#,
        )
        .expect("history lama");
        assert_eq!(lama.response, None);
        assert!(!lama.response_body_truncated);
        let restored = lama.restored_response();
        assert_eq!(restored.status, 200);
        assert_eq!(restored.duration_ms, 42);
        assert_eq!(restored.headers, Vec::new());
        assert!(restored.body.contains("riwayat lama"), "{}", restored.body);
    }

    #[test]
    fn history_body_besar_dipotong_dengan_penanda() {
        // Karakter multi-byte di sekitar batas: potongan harus di
        // batas karakter, bukan memecah UTF-8.
        let body = "é".repeat(HISTORY_RESPONSE_BODY_MAX_BYTES);
        let response = ApiResponse {
            status: 200,
            headers: Vec::new(),
            body,
            duration_ms: 7,
            size_bytes: HISTORY_RESPONSE_BODY_MAX_BYTES * 2,
            timing: None,
        };
        let entry = HistoryEntry::new(
            "t".to_string(),
            ApiRequest::new("besar", Method::Get, "https://a.b/besar"),
            &response,
        );
        assert!(entry.response_body_truncated);
        let stored = entry.response.expect("response tersimpan");
        assert!(stored.body.ends_with(HISTORY_BODY_TRUNCATION_MARKER));
        assert!(
            stored.body.len()
                <= HISTORY_RESPONSE_BODY_MAX_BYTES + HISTORY_BODY_TRUNCATION_MARKER.len()
        );
        // Ukuran asli tetap tercatat walau body dipotong.
        assert_eq!(stored.size_bytes, HISTORY_RESPONSE_BODY_MAX_BYTES * 2);
    }
}
