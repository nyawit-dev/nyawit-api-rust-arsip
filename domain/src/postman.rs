//! Import/export Postman Collection v2.1.
//!
//! Folder bersarang diratakan menjadi nama `Folder / Request`.
//! Auth bearer/basic/apikey, body raw/urlencoded/formdata/graphql,
//! dan query params dari URL object ikut terbawa.

use serde_json::{json, Value};

use crate::encoding::split_query;
use crate::models::{
    ApiKeyPlacement, ApiRequest, Auth, Collection, FormField, Header, KeyValue, Method,
    OAuth2Grant, RequestBody,
};

pub fn import_postman(text: &str) -> Result<Collection, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("JSON tidak valid: {e}"))?;
    let name = root
        .pointer("/info/name")
        .and_then(Value::as_str)
        .unwrap_or("Import Postman")
        .to_string();
    let mut requests = Vec::new();
    if let Some(items) = root.get("item").and_then(Value::as_array) {
        for item in items {
            collect_item(item, "", &mut requests);
        }
    }
    if requests.is_empty() {
        return Err("tidak ada request di collection Postman ini".to_string());
    }
    let auth = parse_auth(root.get("auth"));
    Ok(Collection {
        name,
        auth,
        requests,
    })
}

fn collect_item(item: &Value, prefix: &str, out: &mut Vec<ApiRequest>) {
    let name = item
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("request");
    let full_name = if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix} / {name}")
    };
    if let Some(children) = item.get("item").and_then(Value::as_array) {
        for child in children {
            collect_item(child, &full_name, out);
        }
        return;
    }
    if let Some(request) = item.get("request") {
        out.push(parse_request(&full_name, request));
    }
}

fn parse_request(name: &str, request: &Value) -> ApiRequest {
    // Request bisa string URL polos di format lama.
    if let Some(url) = request.as_str() {
        return ApiRequest::new(name, Method::Get, url);
    }
    let method = request
        .get("method")
        .and_then(Value::as_str)
        .and_then(|m| m.parse::<Method>().ok())
        .unwrap_or(Method::Get);
    let (url, query_params) = parse_url(request.get("url"));
    let mut api = ApiRequest::new(name, method, url);
    api.query_params = query_params;
    if let Some(headers) = request.get("header").and_then(Value::as_array) {
        for header in headers {
            if header.get("disabled").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            if let (Some(k), Some(v)) = (
                header.get("key").and_then(Value::as_str),
                header.get("value").and_then(Value::as_str),
            ) {
                api.headers.push(Header::new(k, v));
            }
        }
    }
    api.auth = parse_auth(request.get("auth"));
    api.body = parse_body(request.get("body"));
    api
}

fn parse_url(url: Option<&Value>) -> (String, Vec<KeyValue>) {
    match url {
        Some(Value::String(raw)) => {
            let (base, params) = split_query(raw);
            (base, params)
        }
        Some(Value::Object(map)) => {
            let raw = map
                .get("raw")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let (base, mut params) = split_query(&raw);
            if let Some(query) = map.get("query").and_then(Value::as_array) {
                params = query
                    .iter()
                    .filter_map(|q| {
                        let key = q.get("key").and_then(Value::as_str)?;
                        Some(KeyValue {
                            key: key.to_string(),
                            value: q
                                .get("value")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string(),
                            enabled: q.get("disabled").and_then(Value::as_bool) != Some(true),
                        })
                    })
                    .collect();
            }
            (base, params)
        }
        _ => (String::new(), Vec::new()),
    }
}

fn auth_value(auth: &Value, kind: &str, key: &str) -> Option<String> {
    auth.get(kind)?
        .as_array()?
        .iter()
        .find(|entry| entry.get("key").and_then(Value::as_str) == Some(key))?
        .get("value")?
        .as_str()
        .map(str::to_string)
}

fn parse_auth(auth: Option<&Value>) -> Auth {
    let Some(auth) = auth else { return Auth::None };
    let value = |kind: &str, key: &str| auth_value(auth, kind, key).unwrap_or_default();
    match auth.get("type").and_then(Value::as_str) {
        Some("inherit") => Auth::Inherit,
        Some("bearer") => Auth::Bearer {
            token: value("bearer", "token"),
        },
        Some("basic") => Auth::Basic {
            username: value("basic", "username"),
            password: value("basic", "password"),
        },
        Some("apikey") => Auth::ApiKey {
            key: value("apikey", "key"),
            value: value("apikey", "value"),
            placement: if value("apikey", "in") == "query" {
                ApiKeyPlacement::Query
            } else {
                ApiKeyPlacement::Header
            },
        },
        Some("digest") => Auth::Digest {
            username: value("digest", "username"),
            password: value("digest", "password"),
        },
        Some("oauth1") => Auth::OAuth1 {
            consumer_key: value("oauth1", "consumerKey"),
            consumer_secret: value("oauth1", "consumerSecret"),
            token: value("oauth1", "token"),
            token_secret: value("oauth1", "tokenSecret"),
        },
        Some("oauth2") => Auth::OAuth2 {
            grant: OAuth2Grant::from_label(&value("oauth2", "grant_type")),
            token_url: value("oauth2", "accessTokenUrl"),
            auth_url: value("oauth2", "authUrl"),
            client_id: value("oauth2", "clientId"),
            client_secret: value("oauth2", "clientSecret"),
            username: value("oauth2", "username"),
            password: value("oauth2", "password"),
            scope: value("oauth2", "scope"),
            redirect_uri: value("oauth2", "redirect_uri"),
            access_token: value("oauth2", "accessToken"),
            refresh_token: value("oauth2", "refreshToken"),
            authorization_code: String::new(),
        },
        Some("awsv4") => Auth::AwsSigV4 {
            access_key: value("awsv4", "accessKey"),
            secret_key: value("awsv4", "secretKey"),
            region: value("awsv4", "region"),
            service: value("awsv4", "service"),
            session_token: value("awsv4", "sessionToken"),
        },
        Some("ntlm") => Auth::Ntlm {
            username: value("ntlm", "username"),
            password: value("ntlm", "password"),
            domain: value("ntlm", "domain"),
        },
        Some("edgegrid") => Auth::EdgeGrid {
            client_token: value("edgegrid", "clientToken"),
            client_secret: value("edgegrid", "clientSecret"),
            access_token: value("edgegrid", "accessToken"),
        },
        _ => Auth::None,
    }
}

fn parse_body(body: Option<&Value>) -> RequestBody {
    let Some(body) = body else {
        return RequestBody::None;
    };
    match body.get("mode").and_then(Value::as_str) {
        Some("raw") => {
            let raw = body
                .get("raw")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let language = body
                .pointer("/options/raw/language")
                .and_then(Value::as_str)
                .unwrap_or("");
            if language == "xml" {
                RequestBody::Xml(raw)
            } else if language == "json" || serde_json::from_str::<Value>(&raw).is_ok() {
                RequestBody::Json(raw)
            } else {
                RequestBody::Raw {
                    content_type: "text/plain".to_string(),
                    text: raw,
                }
            }
        }
        Some("urlencoded") => RequestBody::FormUrlEncoded(parse_kv_array(body.get("urlencoded"))),
        Some("formdata") => {
            let fields = body
                .get("formdata")
                .and_then(Value::as_array)
                .map_or_default(|items| {
                    items
                        .iter()
                        .filter_map(|item| {
                            let key = item.get("key").and_then(Value::as_str)?;
                            let enabled =
                                item.get("disabled").and_then(Value::as_bool) != Some(true);
                            let mut field =
                                if item.get("type").and_then(Value::as_str) == Some("file") {
                                    let path =
                                        item.get("src").and_then(Value::as_str).unwrap_or_default();
                                    FormField::file(key, path)
                                } else {
                                    FormField::text(
                                        key,
                                        item.get("value")
                                            .and_then(Value::as_str)
                                            .unwrap_or_default(),
                                    )
                                };
                            field.enabled = enabled;
                            Some(field)
                        })
                        .collect()
                });
            RequestBody::Multipart(fields)
        }
        Some("graphql") => {
            let graphql = body.get("graphql");
            RequestBody::GraphQl {
                query: graphql
                    .and_then(|g| g.get("query"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                variables: graphql
                    .and_then(|g| g.get("variables"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            }
        }
        _ => RequestBody::None,
    }
}

fn parse_kv_array(value: Option<&Value>) -> Vec<KeyValue> {
    value.and_then(Value::as_array).map_or_default(|items| {
        items
            .iter()
            .filter_map(|item| {
                Some(KeyValue {
                    key: item.get("key").and_then(Value::as_str)?.to_string(),
                    value: item
                        .get("value")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    enabled: item.get("disabled").and_then(Value::as_bool) != Some(true),
                })
            })
            .collect::<Vec<KeyValue>>()
    })
}

/// Export collection kita ke format Postman v2.1.
#[must_use]
pub fn export_postman(collection: &Collection) -> String {
    let items: Vec<Value> = collection.requests.iter().map(export_request).collect();
    let mut root = json!({
        "info": {
            "name": collection.name,
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": items
    });
    if let Some(auth) = export_auth(&collection.auth) {
        root["auth"] = auth;
    }
    serde_json::to_string_pretty(&root).unwrap_or_default()
}

fn auth_entries(pairs: &[(&str, &str)]) -> Value {
    Value::Array(
        pairs
            .iter()
            .map(|(key, value)| json!({ "key": key, "value": value, "type": "string" }))
            .collect(),
    )
}

#[allow(clippy::too_many_lines)]
fn export_auth(auth: &Auth) -> Option<Value> {
    Some(match auth {
        Auth::None => return None,
        Auth::Inherit => json!({ "type": "inherit" }),
        Auth::Bearer { token } => json!({
            "type": "bearer",
            "bearer": auth_entries(&[("token", token)])
        }),
        Auth::Basic { username, password } => json!({
            "type": "basic",
            "basic": auth_entries(&[("username", username), ("password", password)])
        }),
        Auth::ApiKey {
            key,
            value,
            placement,
        } => json!({
            "type": "apikey",
            "apikey": auth_entries(&[
                ("key", key),
                ("value", value),
                ("in", if *placement == ApiKeyPlacement::Query { "query" } else { "header" }),
            ])
        }),
        Auth::Digest { username, password } => json!({
            "type": "digest",
            "digest": auth_entries(&[("username", username), ("password", password)])
        }),
        Auth::OAuth1 {
            consumer_key,
            consumer_secret,
            token,
            token_secret,
        } => json!({
            "type": "oauth1",
            "oauth1": auth_entries(&[
                ("consumerKey", consumer_key),
                ("consumerSecret", consumer_secret),
                ("token", token),
                ("tokenSecret", token_secret),
            ])
        }),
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
            ..
        } => json!({
            "type": "oauth2",
            "oauth2": auth_entries(&[
                ("grant_type", grant.label()),
                ("accessTokenUrl", token_url),
                ("authUrl", auth_url),
                ("clientId", client_id),
                ("clientSecret", client_secret),
                ("username", username),
                ("password", password),
                ("scope", scope),
                ("redirect_uri", redirect_uri),
                ("accessToken", access_token),
                ("refreshToken", refresh_token),
            ])
        }),
        Auth::AwsSigV4 {
            access_key,
            secret_key,
            region,
            service,
            session_token,
        } => json!({
            "type": "awsv4",
            "awsv4": auth_entries(&[
                ("accessKey", access_key),
                ("secretKey", secret_key),
                ("region", region),
                ("service", service),
                ("sessionToken", session_token),
            ])
        }),
        Auth::Wsse { username, password } => json!({
            "type": "wsse",
            "wsse": auth_entries(&[("username", username), ("password", password)])
        }),
        Auth::EdgeGrid {
            client_token,
            client_secret,
            access_token,
        } => json!({
            "type": "edgegrid",
            "edgegrid": auth_entries(&[
                ("clientToken", client_token),
                ("clientSecret", client_secret),
                ("accessToken", access_token),
            ])
        }),
        Auth::Ntlm {
            username,
            password,
            domain,
        } => json!({
            "type": "ntlm",
            "ntlm": auth_entries(&[
                ("username", username),
                ("password", password),
                ("domain", domain),
            ])
        }),
    })
}

fn export_request(request: &ApiRequest) -> Value {
    let headers: Vec<Value> = request
        .headers
        .iter()
        .map(|h| json!({ "key": h.name, "value": h.value }))
        .collect();
    let query: Vec<Value> = request
        .query_params
        .iter()
        .map(|p| json!({ "key": p.key, "value": p.value, "disabled": !p.enabled }))
        .collect();
    let mut req = json!({
        "method": request.method.to_string(),
        "header": headers,
        "url": { "raw": request.url, "query": query }
    });
    if let Some(auth) = export_auth(&request.auth) {
        req["auth"] = auth;
    }
    match &request.body {
        RequestBody::None => {}
        RequestBody::Json(text) => {
            req["body"] = json!({
                "mode": "raw", "raw": text,
                "options": { "raw": { "language": "json" } }
            });
        }
        RequestBody::Raw { text, .. } => {
            req["body"] = json!({ "mode": "raw", "raw": text });
        }
        RequestBody::FormUrlEncoded(rows) => {
            req["body"] = json!({
                "mode": "urlencoded",
                "urlencoded": rows.iter().map(|r| json!({
                    "key": r.key, "value": r.value, "disabled": !r.enabled
                })).collect::<Vec<_>>()
            });
        }
        RequestBody::Multipart(fields) => {
            req["body"] = json!({
                "mode": "formdata",
                "formdata": fields.iter().map(|f| match &f.value {
                    crate::models::FormValue::Text { value } => json!({
                        "key": f.name, "value": value, "type": "text", "disabled": !f.enabled
                    }),
                    crate::models::FormValue::File { path } => json!({
                        "key": f.name, "src": path, "type": "file", "disabled": !f.enabled
                    }),
                }).collect::<Vec<_>>()
            });
        }
        RequestBody::GraphQl { query, variables } => {
            req["body"] = json!({
                "mode": "graphql",
                "graphql": { "query": query, "variables": variables }
            });
        }
        RequestBody::Xml(text) => {
            req["body"] = json!({
                "mode": "raw", "raw": text,
                "options": { "raw": { "language": "xml" } }
            });
        }
        RequestBody::Soap { envelope, .. } => {
            req["body"] = json!({
                "mode": "raw", "raw": envelope,
                "options": { "raw": { "language": "xml" } }
            });
        }
    }
    json!({ "name": request.name, "request": req })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTOH: &str = r#"{
      "info": { "name": "API Toko", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json" },
      "item": [
        { "name": "Produk", "item": [
          { "name": "Daftar", "request": {
              "method": "GET",
              "header": [{ "key": "Accept", "value": "application/json" }],
              "auth": { "type": "bearer", "bearer": [{ "key": "token", "value": "{{token}}", "type": "string" }] },
              "url": { "raw": "{{baseUrl}}/produk?page=1", "query": [{ "key": "page", "value": "1" }] }
          } }
        ] },
        { "name": "Login", "request": {
            "method": "POST",
            "body": { "mode": "urlencoded", "urlencoded": [
              { "key": "email", "value": "a@b.id" }, { "key": "password", "value": "x", "disabled": true }
            ] },
            "url": { "raw": "{{baseUrl}}/login" }
        } }
      ]
    }"#;

    #[test]
    fn import_postman_folder_auth_params() {
        let collection = import_postman(CONTOH).expect("import");
        assert_eq!(collection.name, "API Toko");
        assert_eq!(collection.requests.len(), 2);
        let daftar = &collection.requests[0];
        assert_eq!(daftar.name, "Produk / Daftar");
        assert_eq!(daftar.url, "{{baseUrl}}/produk");
        assert_eq!(daftar.query_params[0].key, "page");
        assert_eq!(
            daftar.auth,
            Auth::Bearer {
                token: "{{token}}".to_string()
            }
        );
        let login = &collection.requests[1];
        match &login.body {
            RequestBody::FormUrlEncoded(rows) => {
                assert_eq!(rows.len(), 2);
                assert!(!rows[1].enabled);
            }
            other => panic!("body salah: {other:?}"),
        }
    }

    #[test]
    fn export_lalu_import_lagi() {
        let collection = import_postman(CONTOH).expect("import");
        let exported = export_postman(&collection);
        let back = import_postman(&exported).expect("import ulang");
        assert_eq!(back.requests.len(), 2);
        assert_eq!(back.requests[0].auth, collection.requests[0].auth);
        assert_eq!(back.requests[1].body, collection.requests[1].body);
    }
}
