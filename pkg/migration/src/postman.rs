//! Import/export Postman Collection v2.1 + environment Postman.
//!
//! Dipindah dari `domain/src/service/postman.rs` ke `pkg/migration`
//! (batch migrasi+YAML v0.8.0): konverter format bukan aturan
//! bisnis domain; crate ini hanya bergantung model domain.
//!
//! Folder bersarang diratakan menjadi nama `Folder / Request`.
//! Auth bearer/basic/apikey, body raw/urlencoded/formdata/graphql,
//! dan query params dari URL object ikut terbawa.

use serde_json::{json, Value};

use crate::postman_script::translate_postman_script;
use domain::encoding::split_query;
use domain::models::{
    ApiKeyPlacement, ApiRequest, Auth, Collection, Environment, Folder, FormField, Header,
    KeyValue, Method, OAuth2Grant, RequestBody, ResponseExample,
};
use domain::scripting::Variable;

pub fn import_postman(text: &str) -> Result<Collection, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("JSON tidak valid: {e}"))?;
    let name = root
        .pointer("/info/name")
        .and_then(Value::as_str)
        .unwrap_or("Import Postman")
        .to_string();
    let mut requests = Vec::new();
    let mut folders = Vec::new();
    if let Some(items) = root.get("item").and_then(Value::as_array) {
        for item in items {
            collect_item(item, "", &mut requests, &mut folders);
        }
    }
    if requests.is_empty() {
        return Err("tidak ada request di collection Postman ini".to_string());
    }
    let auth = parse_auth(root.get("auth"));
    let (pre_request_script, tests_script) = parse_events(root.get("event"));
    let mut collection = Collection {
        name,
        docs: description_text(root.pointer("/info/description")),
        auth,
        variables: parse_variables(root.get("variable")),
        pre_request_script,
        tests_script,
        folders,
        requests,
        ..Collection::default()
    };
    let paths: Vec<String> = collection
        .folders
        .iter()
        .map(|folder| folder.name.clone())
        .chain(
            collection
                .requests
                .iter()
                .filter_map(|request| request.folder.clone()),
        )
        .collect();
    for path in paths {
        collection.ensure_folder(&path);
    }
    Ok(collection)
}

/// Deskripsi Postman: string atau `{content, format}`.
fn description_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(object) => object
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        None => String::new(),
    }
}

fn collect_item(item: &Value, prefix: &str, out: &mut Vec<ApiRequest>, folders: &mut Vec<Folder>) {
    let name = item
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("request");
    let folder_path = if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}/{name}")
    };
    let full_name = if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{} / {name}", prefix.replace('/', " / "))
    };
    if let Some(children) = item.get("item").and_then(Value::as_array) {
        // Folder Postman bersarang -> path folder kita; auth/docs/
        // script/variabelnya diwarisi request di dalamnya.
        let (pre_request_script, tests_script) = parse_events(item.get("event"));
        folders.push(Folder {
            name: folder_path.clone(),
            auth: item
                .get("auth")
                .map_or(Auth::Inherit, |auth| parse_auth(Some(auth))),
            docs: description_text(item.get("description")),
            variables: parse_variables(item.get("variable")),
            pre_request_script,
            tests_script,
            ..Folder::default()
        });
        for child in children {
            collect_item(child, &folder_path, out, folders);
        }
        return;
    }
    if let Some(request) = item.get("request") {
        let mut api = parse_request(&full_name, request);
        let (pre_request_script, tests_script) = parse_events(item.get("event"));
        api.pre_request_script = pre_request_script;
        api.tests_script = tests_script;
        api.docs = description_text(
            item.get("description")
                .or_else(|| request.get("description")),
        );
        api.examples = parse_examples(item.get("response"));
        if !prefix.is_empty() {
            api.folder = Some(prefix.to_string());
        }
        out.push(api);
    }
}

/// Saved response Postman (`response` array) -> examples kita.
fn parse_examples(response: Option<&Value>) -> Vec<ResponseExample> {
    response.and_then(Value::as_array).map_or_default(|items| {
        items
            .iter()
            .map(|item| ResponseExample {
                name: item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("example")
                    .to_string(),
                status: item
                    .get("code")
                    .and_then(Value::as_u64)
                    .and_then(|code| u16::try_from(code).ok())
                    .unwrap_or(0),
                headers: item
                    .get("header")
                    .and_then(Value::as_array)
                    .map_or_default(|headers| {
                        headers
                            .iter()
                            .filter_map(|header| {
                                Some(Header::new(
                                    header.get("key")?.as_str()?,
                                    header
                                        .get("value")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default(),
                                ))
                            })
                            .collect()
                    }),
                body: item
                    .get("body")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                saved_at: String::new(),
            })
            .collect()
    })
}

/// Event Postman `prerequest`/`test` -> (pre-request, tests),
/// diterjemahkan `pm.*` -> `bru.*`.
fn parse_events(event: Option<&Value>) -> (String, String) {
    let mut pre = String::new();
    let mut tests = String::new();
    if let Some(events) = event.and_then(Value::as_array) {
        for entry in events {
            let script = entry
                .pointer("/script/exec")
                .and_then(Value::as_array)
                .map(|lines| {
                    lines
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .or_else(|| {
                    entry
                        .pointer("/script/exec")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .unwrap_or_default();
            if script.trim().is_empty() {
                continue;
            }
            let translated = translate_postman_script(&script);
            match entry.get("listen").and_then(Value::as_str) {
                Some("prerequest") => pre = translated,
                Some("test") => tests = translated,
                _ => {}
            }
        }
    }
    (pre, tests)
}

/// Variabel collection/folder Postman (`variable` array).
fn parse_variables(variable: Option<&Value>) -> Vec<Variable> {
    variable.and_then(Value::as_array).map_or_default(|items| {
        items
            .iter()
            .filter_map(|item| {
                let key = item.get("key").and_then(Value::as_str)?;
                Some(Variable {
                    name: key.to_string(),
                    value: item
                        .get("value")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    secret: item.get("type").and_then(Value::as_str) == Some("secret"),
                    enabled: item.get("disabled").and_then(Value::as_bool) != Some(true),
                })
            })
            .collect()
    })
}

/// Event Postman dari script kita (apa adanya `bru.*`; translasi
/// balik ke `pm.*` tidak dilakukan, lihat docs/SCRIPTING.md).
fn export_events(pre: &str, tests: &str) -> Value {
    let mut events = Vec::new();
    for (listen, script) in [("prerequest", pre), ("test", tests)] {
        if !script.trim().is_empty() {
            events.push(json!({
                "listen": listen,
                "script": { "type": "text/javascript", "exec": script.lines().collect::<Vec<_>>() }
            }));
        }
    }
    Value::Array(events)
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
    if !collection.docs.is_empty() {
        root["info"]["description"] = json!(collection.docs);
    }
    if let Some(auth) = export_auth(&collection.auth) {
        root["auth"] = auth;
    }
    let events = export_events(&collection.pre_request_script, &collection.tests_script);
    if events.as_array().is_some_and(|items| !items.is_empty()) {
        root["event"] = events;
    }
    if !collection.variables.is_empty() {
        root["variable"] = Value::Array(
            collection
                .variables
                .iter()
                .map(|var| {
                    json!({
                        "key": var.name,
                        "value": var.value,
                        "type": if var.secret { "secret" } else { "string" },
                        "disabled": !var.enabled
                    })
                })
                .collect(),
        );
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

#[allow(clippy::too_many_lines)]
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
        RequestBody::Raw { text, .. } | RequestBody::Sparql(text) => {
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
                    domain::models::FormValue::Text { value } => json!({
                        "key": f.name, "value": value, "type": "text", "disabled": !f.enabled
                    }),
                    domain::models::FormValue::File { path } => json!({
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
        RequestBody::Binary { path, .. } => {
            req["body"] = json!({ "mode": "file", "file": { "src": path } });
        }
    }
    if !request.docs.is_empty() {
        req["description"] = json!(request.docs);
    }
    let mut item = json!({ "name": request.name, "request": req });
    if !request.examples.is_empty() {
        item["response"] = Value::Array(
            request
                .examples
                .iter()
                .map(|example| {
                    json!({
                        "name": example.name,
                        "code": example.status,
                        "header": example.headers.iter()
                            .map(|h| json!({ "key": h.name, "value": h.value }))
                            .collect::<Vec<_>>(),
                        "body": example.body
                    })
                })
                .collect(),
        );
    }
    let events = export_events(&request.pre_request_script, &request.tests_script);
    if events.as_array().is_some_and(|items| !items.is_empty()) {
        item["event"] = events;
    }
    item
}

/// Apakah JSON ini environment Postman (bukan collection)?
#[must_use]
pub fn is_postman_environment(value: &Value) -> bool {
    value.get("_postman_variable_scope").is_some()
        || (value.get("values").is_some_and(Value::is_array) && value.get("item").is_none())
}

/// Import environment Postman (`values: [{key, value, enabled,
/// type: secret}]`) menjadi environment kita.
pub fn import_postman_environment(text: &str) -> Result<Environment, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("JSON tidak valid: {e}"))?;
    let mut env = Environment::new(
        root.get("name")
            .and_then(Value::as_str)
            .unwrap_or("Import Postman"),
    );
    if let Some(values) = root.get("values").and_then(Value::as_array) {
        for entry in values {
            let Some(key) = entry.get("key").and_then(Value::as_str) else {
                continue;
            };
            if key.is_empty()
                || !entry
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(true)
            {
                continue;
            }
            let value = entry.get("value").map_or_default(|value| match value {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            });
            if entry.get("type").and_then(Value::as_str) == Some("secret") {
                env.secrets.push(key.to_string());
            }
            env.variables.insert(key.to_string(), value);
        }
    }
    Ok(env)
}

/// Export environment kita ke format environment Postman.
#[must_use]
pub fn export_postman_environment(env: &Environment) -> String {
    let values: Vec<Value> = env
        .variables
        .iter()
        .map(|(key, value)| {
            json!({
                "key": key,
                "value": value,
                "type": if env.secrets.contains(key) { "secret" } else { "default" },
                "enabled": true
            })
        })
        .collect();
    serde_json::to_string_pretty(&json!({
        "name": env.name,
        "values": values,
        "_postman_variable_scope": "environment"
    }))
    .unwrap_or_default()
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
    fn import_event_script_dan_variabel() {
        let text = r#"{
          "info": { "name": "Scripted" },
          "variable": [{ "key": "baseUrl", "value": "https://a.b" },
                       { "key": "token", "value": "x", "type": "secret" }],
          "event": [{ "listen": "prerequest", "script": { "exec": ["pm.environment.set('a', 1);"] } }],
          "item": [{ "name": "Folder", "event": [{ "listen": "test", "script": { "exec": ["pm.test('f', () => {});"] } }],
                     "item": [{ "name": "Satu", "request": { "method": "GET", "url": "{{baseUrl}}/satu" },
                                "event": [{ "listen": "test", "script": { "exec": ["pm.response.to.have.status(200);"] } }] }] }]
        }"#;
        let collection = import_postman(text).expect("import");
        assert_eq!(collection.variables.len(), 2);
        assert!(collection.variables[1].secret);
        assert!(collection.pre_request_script.contains("bru.setEnvVar"));
        assert_eq!(collection.folders.len(), 1);
        assert!(collection.folders[0].tests_script.contains("test('f'"));
        let request = &collection.requests[0];
        assert_eq!(request.folder.as_deref(), Some("Folder"));
        assert!(request
            .tests_script
            .contains("expect(res.status).to.equal(200)"));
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
