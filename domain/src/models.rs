//! Model data: request, response, collection, environment, history.
//!
//! Pelajaran: `#[derive(...)]` membuatkan implementasi trait otomatis
//! (Clone, Serialize, Deserialize). Enum `Method` membuat method HTTP
//! yang tidak valid mustahil direpresentasikan.

use serde::{Deserialize, Serialize};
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
}

impl Method {
    pub fn all() -> [Method; 5] {
        [
            Method::Get,
            Method::Post,
            Method::Put,
            Method::Patch,
            Method::Delete,
        ]
    }

    #[must_use]
    pub fn next(self) -> Method {
        // Ownership: `self` diambil by value karena Method itu Copy,
        // jadi pemanggil tetap bisa memakai variabel aslinya.
        match self {
            Method::Get => Method::Post,
            Method::Post => Method::Put,
            Method::Put => Method::Patch,
            Method::Patch => Method::Delete,
            Method::Delete => Method::Get,
        }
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiRequest {
    pub name: String,
    pub method: Method,
    pub url: String,
    #[serde(default)]
    pub headers: Vec<Header>,
    #[serde(default)]
    pub body: Option<String>,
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
            body: None,
            assertions: Vec::new(),
        }
    }

    /// Ganti placeholder `{{variabel}}` di URL, header, dan body
    /// memakai nilai dari environment. Variabel yang tidak ditemukan
    /// dibiarkan apa adanya supaya kelihatan saat debugging.
    ///
    /// Borrowing: `&self` dan `&Environment` hanya dipinjam (tidak
    /// diambil kepemilikannya), hasilnya request baru yang dimiliki
    /// pemanggil.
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
            body: self.body.as_ref().map(|b| substitute(b, env)),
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

    /// Body dirapikan kalau JSON valid, selain itu apa adanya.
    pub fn pretty_body(&self) -> String {
        match serde_json::from_str::<serde_json::Value>(&self.body) {
            Ok(value) => serde_json::to_string_pretty(&value).unwrap_or_else(|_| self.body.clone()),
            Err(_) => self.body.clone(),
        }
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
    /// `at` diberikan pemanggil: domain murni tidak membaca jam sistem,
    /// jadi mudah dites dan tidak bergantung library waktu.
    pub fn new(at: String, request: ApiRequest, response: &ApiResponse) -> Self {
        Self {
            at,
            request,
            status: response.status,
            duration_ms: response.duration_ms,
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
        req.headers
            .push(Header::new("Authorization", "Bearer {{token}}"));
        req.body = Some("{\"x\":\"{{tidakAda}}\"}".to_string());

        let hasil = req.with_environment(&env);
        assert_eq!(hasil.url, "http://localhost:3000/users/1");
        assert_eq!(hasil.headers[0].value, "Bearer rahasia");
        assert_eq!(hasil.body.as_deref(), Some("{\"x\":\"{{tidakAda}}\"}"));
        // Request asli tidak berubah karena hanya dipinjam.
        assert_eq!(req.url, "{{baseUrl}}/users/1");
    }

    #[test]
    fn method_dari_string() {
        assert_eq!("post".parse::<Method>(), Ok(Method::Post));
        assert!("FETCH".parse::<Method>().is_err());
    }
}
