//! `OpenCollection` YAML dasar (format terbuka Bruno): export
//! collection kita ke `opencollection.yaml` dan import kembali.
//! Bentuk dasar yang didukung: info, items bersarang
//! (folder/http/graphql), headers/params/body/auth/docs/tags/
//! examples/scripts. Import juga menerima varian Bruno
//! (`info.name` + `http.method/url` per item).

use domain::models::{
    ApiRequest, Auth, Collection, Folder, FormField, Header, KeyValue, Method, RequestBody,
    RequestKind, ResponseExample,
};
use serde_json::{json, Map, Value};

use crate::ImportedCollection;

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn headers_json(headers: &[Header]) -> Value {
    Value::Array(
        headers
            .iter()
            .map(|header| json!({ "name": header.name, "value": header.value }))
            .collect(),
    )
}

fn params_json(params: &[KeyValue]) -> Value {
    Value::Array(
        params
            .iter()
            .map(|param| {
                json!({
                    "name": param.key,
                    "value": param.value,
                    "type": "query",
                    "disabled": !param.enabled,
                })
            })
            .collect(),
    )
}

fn body_json(body: &RequestBody) -> Value {
    match body {
        RequestBody::None => json!({ "type": "none" }),
        RequestBody::Json(text) => json!({ "type": "json", "data": text }),
        RequestBody::Raw { content_type, text } => {
            json!({ "type": "raw", "contentType": content_type, "data": text })
        }
        RequestBody::FormUrlEncoded(rows) => json!({
            "type": "form-urlencoded",
            "data": rows.iter().map(|row| json!({
                "name": row.key, "value": row.value, "disabled": !row.enabled,
            })).collect::<Vec<_>>(),
        }),
        RequestBody::Multipart(fields) => json!({
            "type": "multipart-form",
            "data": fields.iter().map(|field| json!({
                "name": field.name,
                "value": match &field.value {
                    domain::models::FormValue::Text { value } => value.clone(),
                    domain::models::FormValue::File { path } => format!("@{path}"),
                },
                "disabled": !field.enabled,
            })).collect::<Vec<_>>(),
        }),
        RequestBody::GraphQl { query, variables } => {
            json!({ "type": "graphql", "query": query, "variables": variables })
        }
        RequestBody::Xml(text) => json!({ "type": "xml", "data": text }),
        RequestBody::Soap { action, envelope } => {
            json!({ "type": "soap", "action": action, "data": envelope })
        }
        RequestBody::Sparql(text) => json!({ "type": "sparql", "data": text }),
        RequestBody::Binary { path, content_type } => {
            json!({ "type": "binary", "path": path, "contentType": content_type })
        }
    }
}

fn request_item(request: &ApiRequest) -> Value {
    let kind = match request.kind {
        RequestKind::GraphQl => "graphql",
        RequestKind::WebSocket => "websocket",
        RequestKind::Grpc => "grpc",
        RequestKind::Http => "http",
    };
    let mut item = Map::new();
    item.insert("type".to_string(), json!(kind));
    item.insert("name".to_string(), json!(request.name));
    if !request.docs.is_empty() {
        item.insert("docs".to_string(), json!(request.docs));
    }
    if !request.tags.is_empty() {
        item.insert("tags".to_string(), json!(request.tags));
    }
    item.insert(
        "request".to_string(),
        json!({
            "method": request.method.to_string(),
            "url": request.url,
            "headers": headers_json(&request.headers),
            "params": params_json(&request.query_params),
            "body": body_json(&request.body),
            "auth": serde_json::to_value(&request.auth).unwrap_or(Value::Null),
        }),
    );
    if !request.pre_request_script.is_empty()
        || !request.post_response_script.is_empty()
        || !request.tests_script.is_empty()
    {
        item.insert(
            "scripts".to_string(),
            json!({
                "preRequest": request.pre_request_script,
                "postResponse": request.post_response_script,
                "tests": request.tests_script,
            }),
        );
    }
    if !request.examples.is_empty() {
        item.insert(
            "examples".to_string(),
            Value::Array(
                request
                    .examples
                    .iter()
                    .map(|example| {
                        json!({
                            "name": example.name,
                            "status": example.status,
                            "headers": headers_json(&example.headers),
                            "body": example.body,
                        })
                    })
                    .collect(),
            ),
        );
    }
    Value::Object(item)
}

/// Export collection ke YAML `OpenCollection` dasar.
pub fn export_opencollection(collection: &Collection) -> Result<String, String> {
    // Pohon folder: request tanpa folder di akar, sisanya
    // dikelompokkan per folder (bersarang lewat path).
    fn folder_items(collection: &Collection, prefix: &str) -> Vec<Value> {
        let mut items = Vec::new();
        for request in &collection.requests {
            let folder = request.folder.as_deref().unwrap_or_default();
            if folder == prefix {
                items.push(request_item(request));
            }
        }
        let mut children: Vec<String> = Vec::new();
        for folder in &collection.folders {
            let parent = domain::models::folder_parent(&folder.name).unwrap_or_default();
            if parent == prefix {
                children.push(folder.name.clone());
            }
        }
        // Folder dari path request yang tidak terdaftar.
        for request in &collection.requests {
            if let Some(folder) = &request.folder {
                let parent = domain::models::folder_parent(folder).unwrap_or_default();
                if parent == prefix && !children.contains(folder) {
                    children.push(folder.clone());
                }
            }
        }
        children.sort();
        children.dedup();
        for child in children {
            let folder = collection.folders.iter().find(|f| f.name == child);
            let mut item = Map::new();
            item.insert("type".to_string(), json!("folder"));
            item.insert(
                "name".to_string(),
                json!(domain::models::folder_leaf(&child)),
            );
            if let Some(folder) = folder {
                if !folder.docs.is_empty() {
                    item.insert("docs".to_string(), json!(folder.docs));
                }
            }
            item.insert(
                "items".to_string(),
                Value::Array(folder_items(collection, &child)),
            );
            items.push(Value::Object(item));
        }
        items
    }

    let mut root = Map::new();
    root.insert("opencollection".to_string(), json!("1.0.0"));
    root.insert(
        "info".to_string(),
        json!({ "name": collection.name, "docs": collection.docs }),
    );
    if !collection.variables.is_empty() {
        root.insert(
            "variables".to_string(),
            Value::Array(
                collection
                    .variables
                    .iter()
                    .map(|var| json!({ "name": var.name, "value": var.value }))
                    .collect(),
            ),
        );
    }
    root.insert(
        "items".to_string(),
        Value::Array(folder_items(collection, "")),
    );
    serde_yaml::to_string(&Value::Object(root))
        .map_err(|e| format!("gagal menulis OpenCollection: {e}"))
}

fn parse_headers(value: Option<&Value>) -> Vec<Header> {
    value.and_then(Value::as_array).map_or_default(|rows| {
        rows.iter()
            .filter(|row| row.get("disabled").and_then(Value::as_bool) != Some(true))
            .filter_map(|row| {
                let name = text(row, "name");
                if name.is_empty() {
                    None
                } else {
                    Some(Header::new(name, text(row, "value")))
                }
            })
            .collect()
    })
}

fn parse_params(value: Option<&Value>) -> Vec<KeyValue> {
    value.and_then(Value::as_array).map_or_default(|rows| {
        rows.iter()
            .filter_map(|row| {
                let name = if text(row, "name").is_empty() {
                    text(row, "key")
                } else {
                    text(row, "name")
                };
                if name.is_empty() {
                    return None;
                }
                let mut param = KeyValue::new(name, text(row, "value"));
                param.enabled = row.get("disabled").and_then(Value::as_bool) != Some(true);
                Some(param)
            })
            .collect()
    })
}

fn parse_body(value: Option<&Value>) -> RequestBody {
    let Some(body) = value else {
        return RequestBody::None;
    };
    if let Some(text) = body.as_str() {
        return if text.trim().is_empty() {
            RequestBody::None
        } else {
            RequestBody::Json(text.to_string())
        };
    }
    match text(body, "type") {
        "json" => RequestBody::Json(text(body, "data").to_string()),
        "xml" => RequestBody::Xml(text(body, "data").to_string()),
        "sparql" => RequestBody::Sparql(text(body, "data").to_string()),
        "soap" => RequestBody::Soap {
            action: text(body, "action").to_string(),
            envelope: text(body, "data").to_string(),
        },
        "graphql" => RequestBody::GraphQl {
            query: text(body, "query").to_string(),
            variables: text(body, "variables").to_string(),
        },
        "form-urlencoded" | "form" => RequestBody::FormUrlEncoded(parse_params(body.get("data"))),
        "multipart-form" | "multipart" => RequestBody::Multipart(
            parse_params(body.get("data"))
                .into_iter()
                .map(|row| {
                    let mut field = if let Some(path) = row.value.strip_prefix('@') {
                        FormField::file(row.key, path)
                    } else {
                        FormField::text(row.key, row.value)
                    };
                    field.enabled = row.enabled;
                    field
                })
                .collect(),
        ),
        "binary" => RequestBody::Binary {
            path: text(body, "path").to_string(),
            content_type: {
                let ct = text(body, "contentType");
                if ct.is_empty() {
                    "application/octet-stream".to_string()
                } else {
                    ct.to_string()
                }
            },
        },
        "raw" | "text" => RequestBody::Raw {
            content_type: {
                let ct = text(body, "contentType");
                if ct.is_empty() {
                    "text/plain".to_string()
                } else {
                    ct.to_string()
                }
            },
            text: text(body, "data").to_string(),
        },
        _ => RequestBody::None,
    }
}

fn parse_auth(value: Option<&Value>) -> Auth {
    let Some(value) = value else {
        return Auth::None;
    };
    if let Ok(auth) = serde_json::from_value::<Auth>(value.clone()) {
        return auth;
    }
    // Varian Bruno: {type: bearer, token: ...} dsb.
    match text(value, "type") {
        "bearer" => Auth::Bearer {
            token: text(value, "token").to_string(),
        },
        "basic" => Auth::Basic {
            username: text(value, "username").to_string(),
            password: text(value, "password").to_string(),
        },
        "api-key" | "apikey" => Auth::ApiKey {
            key: text(value, "key").to_string(),
            value: text(value, "value").to_string(),
            placement: domain::models::ApiKeyPlacement::Header,
        },
        "inherit" => Auth::Inherit,
        _ => Auth::None,
    }
}

fn collect_items(items: &[Value], folder_path: &str, collection: &mut Collection) {
    for item in items {
        let kind = text(item, "type");
        let name = {
            let direct = text(item, "name");
            if direct.is_empty() {
                item.pointer("/info/name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            } else {
                direct
            }
        };
        let children = item.get("items").and_then(Value::as_array);
        if kind == "folder" || (kind.is_empty() && children.is_some()) {
            let path = if folder_path.is_empty() {
                name.to_string()
            } else {
                format!("{folder_path}/{name}")
            };
            if !collection.folders.iter().any(|f| f.name == path) {
                collection.folders.push(Folder {
                    name: path.clone(),
                    docs: text(item, "docs").to_string(),
                    ..Folder::default()
                });
            }
            if let Some(children) = children {
                collect_items(children, &path, collection);
            }
            continue;
        }
        // Request: bentuk kita (request.*) atau Bruno (http.*).
        let request_value = item
            .get("request")
            .or_else(|| item.get("http"))
            .or_else(|| item.get("graphql"))
            .cloned()
            .unwrap_or(Value::Null);
        let method = text(&request_value, "method")
            .parse::<Method>()
            .unwrap_or(Method::Get);
        let mut request = ApiRequest::new(
            if name.is_empty() { "request" } else { name },
            method,
            text(&request_value, "url"),
        );
        request.headers = parse_headers(request_value.get("headers"));
        request.query_params = parse_params(request_value.get("params"));
        request.body = parse_body(request_value.get("body"));
        request.auth = parse_auth(request_value.get("auth").or_else(|| item.get("auth")));
        request.docs = text(item, "docs").to_string();
        request.tags = item
            .get("tags")
            .and_then(Value::as_array)
            .map_or_default(|tags| {
                tags.iter()
                    .filter_map(|tag| tag.as_str().map(str::to_string))
                    .collect()
            });
        request.kind = match kind {
            "graphql" => RequestKind::GraphQl,
            "websocket" => RequestKind::WebSocket,
            "grpc" => RequestKind::Grpc,
            _ => RequestKind::Http,
        };
        if !folder_path.is_empty() {
            request.folder = Some(folder_path.to_string());
        }
        if let Some(scripts) = item.get("scripts") {
            request.pre_request_script = text(scripts, "preRequest").to_string();
            request.post_response_script = text(scripts, "postResponse").to_string();
            request.tests_script = text(scripts, "tests").to_string();
        }
        if let Some(examples) = item.get("examples").and_then(Value::as_array) {
            request.examples = examples
                .iter()
                .map(|example| ResponseExample {
                    name: text(example, "name").to_string(),
                    status: example.get("status").and_then(Value::as_u64).unwrap_or(200) as u16,
                    headers: parse_headers(example.get("headers")),
                    body: text(example, "body").to_string(),
                    saved_at: String::new(),
                })
                .collect();
        }
        collection.requests.push(request);
    }
}

/// Import YAML `OpenCollection`.
pub fn import_opencollection(text_input: &str) -> Result<ImportedCollection, String> {
    let root: Value =
        serde_yaml::from_str(text_input).map_err(|e| format!("OpenCollection tidak valid: {e}"))?;
    if root.get("opencollection").is_none() && root.get("items").is_none() {
        return Err("bukan dokumen OpenCollection (opencollection/items tidak ada)".to_string());
    }
    let name = root
        .pointer("/info/name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .unwrap_or("Import OpenCollection")
        .to_string();
    let mut collection = Collection {
        name,
        docs: root
            .pointer("/info/docs")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        ..Collection::default()
    };
    if let Some(variables) = root.get("variables").and_then(Value::as_array) {
        collection.variables = variables
            .iter()
            .filter_map(|var| {
                let name = text(var, "name");
                if name.is_empty() {
                    None
                } else {
                    Some(domain::scripting::Variable {
                        name: name.to_string(),
                        value: text(var, "value").to_string(),
                        secret: false,
                        enabled: true,
                    })
                }
            })
            .collect();
    }
    let items = root
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    collect_items(&items, "", &mut collection);
    if collection.requests.is_empty() {
        return Err("OpenCollection tanpa request".to_string());
    }
    Ok(ImportedCollection {
        collection,
        environments: Vec::new(),
        format: crate::ImportFormat::OpenCollection,
        warnings: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_opencollection() {
        let mut request = ApiRequest::new("daftar", Method::Get, "{{baseUrl}}/produk");
        request.folder = Some("Produk/Detail".to_string());
        request.tags = vec!["smoke".to_string()];
        request.examples.push(ResponseExample {
            name: "ok".to_string(),
            status: 200,
            headers: Vec::new(),
            body: "[]".to_string(),
            saved_at: String::new(),
        });
        let collection = Collection {
            name: "Toko".to_string(),
            docs: "API toko".to_string(),
            folders: vec![
                Folder {
                    name: "Produk".to_string(),
                    ..Folder::default()
                },
                Folder {
                    name: "Produk/Detail".to_string(),
                    ..Folder::default()
                },
            ],
            requests: vec![request],
            ..Collection::default()
        };
        let yaml = export_opencollection(&collection).expect("export");
        assert!(yaml.contains("opencollection:"), "{yaml}");
        let imported = import_opencollection(&yaml).expect("import");
        assert_eq!(imported.collection.name, "Toko");
        assert_eq!(imported.collection.requests.len(), 1);
        assert_eq!(
            imported.collection.requests[0].folder.as_deref(),
            Some("Produk/Detail")
        );
        assert_eq!(imported.collection.requests[0].examples.len(), 1);
    }
}
