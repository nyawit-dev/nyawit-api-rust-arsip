//! Import Insomnia (export JSON v4: `{_type: "export",
//! resources: [...]}` berisi workspace, `request_group`, request,
//! environment). Export Insomnia v5 (YAML) belum didukung dan
//! dicatat di PARITY.

use std::collections::BTreeMap;

use domain::encoding::split_query;
use domain::models::{
    ApiKeyPlacement, ApiRequest, Auth, Collection, Environment, Folder, FormField, Header,
    KeyValue, Method, OAuth2Grant, RequestBody,
};
use serde_json::Value;

use crate::ImportedCollection;

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn enabled_rows(value: Option<&Value>, key_name: &str) -> Vec<KeyValue> {
    value.and_then(Value::as_array).map_or_default(|rows| {
        rows.iter()
            .filter(|row| !text(row, key_name).is_empty())
            .map(|row| KeyValue {
                key: text(row, key_name).to_string(),
                value: text(row, "value").to_string(),
                enabled: !row
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            })
            .collect()
    })
}

fn parse_auth(auth: Option<&Value>) -> Auth {
    let Some(auth) = auth else { return Auth::None };
    if auth
        .get("disabled")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return Auth::None;
    }
    let get = |key: &str| text(auth, key).to_string();
    match text(auth, "type") {
        "bearer" => Auth::Bearer {
            token: get("token"),
        },
        "basic" => Auth::Basic {
            username: get("username"),
            password: get("password"),
        },
        "apikey" => Auth::ApiKey {
            key: get("key"),
            value: get("value"),
            placement: if get("addTo").contains("query") {
                ApiKeyPlacement::Query
            } else {
                ApiKeyPlacement::Header
            },
        },
        "digest" => Auth::Digest {
            username: get("username"),
            password: get("password"),
        },
        "ntlm" => Auth::Ntlm {
            username: get("username"),
            password: get("password"),
            domain: get("domain"),
        },
        "oauth2" => Auth::OAuth2 {
            grant: OAuth2Grant::from_label(&get("grantType")),
            token_url: get("accessTokenUrl"),
            auth_url: get("authorizationUrl"),
            client_id: get("clientId"),
            client_secret: get("clientSecret"),
            username: get("username"),
            password: get("password"),
            scope: get("scope"),
            redirect_uri: get("redirectUrl"),
            access_token: get("accessToken"),
            refresh_token: get("refreshToken"),
            authorization_code: String::new(),
        },
        "awsv4" | "aws" => Auth::AwsSigV4 {
            access_key: get("accessKeyId"),
            secret_key: get("secretAccessKey"),
            region: get("region"),
            service: get("service"),
            session_token: get("sessionToken"),
        },
        _ => Auth::None,
    }
}

fn parse_body(body: Option<&Value>) -> RequestBody {
    let Some(body) = body else {
        return RequestBody::None;
    };
    let mime = text(body, "mimeType");
    let body_text = text(body, "text").to_string();
    let params = body.get("params").and_then(Value::as_array);
    match mime {
        "application/json" => {
            if body_text.trim().is_empty() {
                RequestBody::None
            } else {
                RequestBody::Json(body_text)
            }
        }
        "application/x-www-form-urlencoded" => {
            RequestBody::FormUrlEncoded(enabled_rows(body.get("params"), "name"))
        }
        "multipart/form-data" => RequestBody::Multipart(params.map_or_default(|rows| {
            rows.iter()
                .filter(|row| !text(row, "name").is_empty())
                .map(|row| {
                    let mut field = if text(row, "type") == "file" {
                        FormField::file(text(row, "name"), text(row, "fileName"))
                    } else {
                        FormField::text(text(row, "name"), text(row, "value"))
                    };
                    field.enabled = !row
                        .get("disabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    field
                })
                .collect()
        })),
        "application/graphql" => {
            // Insomnia menyimpan {query, variables} sebagai JSON di text.
            if let Ok(value) = serde_json::from_str::<Value>(&body_text) {
                RequestBody::GraphQl {
                    query: text(&value, "query").to_string(),
                    variables: value.get("variables").map_or_default(|vars| match vars {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    }),
                }
            } else {
                RequestBody::GraphQl {
                    query: body_text,
                    variables: String::new(),
                }
            }
        }
        "text/xml" | "application/xml" => RequestBody::Xml(body_text),
        "" => RequestBody::None,
        other => RequestBody::Raw {
            content_type: other.to_string(),
            text: body_text,
        },
    }
}

/// Rantai folder `Induk / Anak` dari parentId `request_group`.
fn folder_chain(parent_id: &str, groups: &BTreeMap<String, (String, String)>) -> Option<String> {
    let mut names = Vec::new();
    let mut current = parent_id.to_string();
    while let Some((name, parent)) = groups.get(&current) {
        names.push(name.clone());
        if parent.is_empty() || parent == &current {
            break;
        }
        current = parent.clone();
    }
    if names.is_empty() {
        None
    } else {
        names.reverse();
        Some(names.join(" / "))
    }
}

/// Import export Insomnia v4 menjadi collection + environments.
#[allow(clippy::too_many_lines)]
pub fn import_insomnia(text_input: &str) -> Result<ImportedCollection, String> {
    let root: Value =
        serde_json::from_str(text_input).map_err(|e| format!("JSON Insomnia tidak valid: {e}"))?;
    let resources = root
        .get("resources")
        .and_then(Value::as_array)
        .ok_or("bukan export Insomnia (resources tidak ada)")?;
    let mut collection = Collection {
        name: "Import Insomnia".to_string(),
        ..Collection::default()
    };
    let mut groups: BTreeMap<String, (String, String)> = BTreeMap::new();
    for resource in resources {
        match text(resource, "_type") {
            "workspace" => {
                let name = text(resource, "name");
                if !name.is_empty() {
                    collection.name = name.to_string();
                }
            }
            "request_group" => {
                groups.insert(
                    text(resource, "_id").to_string(),
                    (
                        text(resource, "name").to_string(),
                        text(resource, "parentId").to_string(),
                    ),
                );
            }
            _ => {}
        }
    }
    let mut environments = Vec::new();
    for resource in resources {
        match text(resource, "_type") {
            "request" => {
                let (url, mut query_params) = split_query(text(resource, "url"));
                for param in enabled_rows(resource.get("parameters"), "name") {
                    if let Some(existing) = query_params.iter_mut().find(|p| p.key == param.key) {
                        *existing = param;
                    } else {
                        query_params.push(param);
                    }
                }
                let headers = resource
                    .get("headers")
                    .and_then(Value::as_array)
                    .map_or_default(|rows| {
                        rows.iter()
                            .filter(|row| {
                                !text(row, "name").is_empty()
                                    && !row
                                        .get("disabled")
                                        .and_then(Value::as_bool)
                                        .unwrap_or(false)
                            })
                            .map(|row| Header::new(text(row, "name"), text(row, "value")))
                            .collect()
                    });
                let folder = folder_chain(text(resource, "parentId"), &groups);
                let mut request = ApiRequest {
                    name: {
                        let name = text(resource, "name");
                        if name.is_empty() {
                            "request".to_string()
                        } else {
                            name.to_string()
                        }
                    },
                    method: text(resource, "method")
                        .parse::<Method>()
                        .unwrap_or(Method::Get),
                    url,
                    headers,
                    query_params,
                    auth: parse_auth(resource.get("authentication")),
                    body: parse_body(resource.get("body")),
                    folder: folder.clone(),
                    ..ApiRequest::new("", Method::Get, "")
                };
                if matches!(request.body, RequestBody::GraphQl { .. }) {
                    request.kind = domain::models::RequestKind::GraphQl;
                }
                if let Some(folder_name) = folder {
                    if !collection.folders.iter().any(|f| f.name == folder_name) {
                        collection.folders.push(Folder {
                            name: folder_name,
                            ..Folder::default()
                        });
                    }
                }
                collection.requests.push(request);
            }
            "environment" => {
                let mut env = Environment::new({
                    let name = text(resource, "name");
                    if name.is_empty() {
                        "environment".to_string()
                    } else {
                        name.to_string()
                    }
                });
                if let Some(data) = resource.get("data").and_then(Value::as_object) {
                    for (key, value) in data {
                        env.variables.insert(
                            key.clone(),
                            match value {
                                Value::String(s) => s.clone(),
                                other => other.to_string(),
                            },
                        );
                    }
                }
                environments.push(env);
            }
            _ => {}
        }
    }
    if collection.requests.is_empty() && environments.is_empty() {
        return Err("tidak ada request/environment di export Insomnia ini".to_string());
    }
    Ok(ImportedCollection {
        collection,
        environments,
        format: crate::ImportFormat::Insomnia,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTOH: &str = r#"{
      "_type": "export", "__export_format": 4,
      "resources": [
        {"_id": "wrk_1", "_type": "workspace", "name": "API Toko Insomnia"},
        {"_id": "fld_1", "_type": "request_group", "parentId": "wrk_1", "name": "Produk"},
        {"_id": "req_1", "_type": "request", "parentId": "fld_1", "name": "Daftar",
         "method": "GET", "url": "{{ baseUrl }}/produk",
         "headers": [{"name": "Accept", "value": "application/json"}],
         "parameters": [{"name": "page", "value": "1"}],
         "authentication": {"type": "bearer", "token": "{{ token }}"},
         "body": {}},
        {"_id": "req_2", "_type": "request", "parentId": "wrk_1", "name": "Login",
         "method": "POST", "url": "{{ baseUrl }}/login",
         "body": {"mimeType": "application/json", "text": "{\"email\":\"a@b.id\"}"}},
        {"_id": "env_1", "_type": "environment", "parentId": "wrk_1", "name": "lokal",
         "data": {"baseUrl": "http://localhost:3000", "port": 3000}}
      ]
    }"#;

    #[test]
    fn import_insomnia_v4() {
        let imported = import_insomnia(CONTOH).expect("import insomnia");
        assert_eq!(imported.collection.name, "API Toko Insomnia");
        assert_eq!(imported.collection.requests.len(), 2);
        let daftar = &imported.collection.requests[0];
        assert_eq!(daftar.folder.as_deref(), Some("Produk"));
        assert_eq!(daftar.query_params[0].key, "page");
        assert!(matches!(daftar.auth, Auth::Bearer { .. }));
        assert!(matches!(
            imported.collection.requests[1].body,
            RequestBody::Json(_)
        ));
        assert_eq!(imported.environments.len(), 1);
        assert_eq!(
            imported.environments[0]
                .variables
                .get("baseUrl")
                .map(String::as_str),
            Some("http://localhost:3000")
        );
    }
}
