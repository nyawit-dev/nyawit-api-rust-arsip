//! Import `OpenAPI` 3 / Swagger 2 (JSON atau YAML) dan export
//! collection kita menjadi `OpenAPI` 3.0 (YAML).
//!
//! Import: tiap operasi path+method menjadi request; server/host
//! menjadi base URL; parameter query/header/path (`{id}` ->
//! `{{id}}` agar bisa diisi dari environment), requestBody
//! (contoh/schema skeleton), dan security scheme
//! (bearer/basic/apiKey/oauth2) ikut terbawa. Tag pertama operasi
//! menjadi folder.
//!
//! Export: kebalikannya secara wajar — origin URL bersama menjadi
//! `servers`, `{{var}}` di path menjadi `{var}`, auth menjadi
//! `securitySchemes`. Request gRPC/WebSocket dilewati (bukan HTTP
//! API), path+method duplikat yang terakhir menang.

use std::collections::BTreeMap;

use domain::mock::{MockMatcher, MockResponseSpec, MockRoute, MockServerConfig};
use domain::models::{
    ApiKeyPlacement, ApiRequest, Auth, Collection, Folder, FormField, Header, KeyValue, Method,
    OAuth2Grant, RequestBody, RequestKind, ResponseExample,
};
use serde_json::{json, Map, Value};

use domain::spec::{diff_endpoints, OpenApiSync, SpecDiff, SpecEndpoint};

use crate::ImportedCollection;

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Baca dokumen `OpenAPI` dari JSON atau YAML.
pub fn parse_openapi_document(text_input: &str) -> Result<Value, String> {
    if let Ok(value) = serde_json::from_str::<Value>(text_input) {
        return Ok(value);
    }
    serde_yaml::from_str::<Value>(text_input)
        .map_err(|e| format!("dokumen OpenAPI tidak valid: {e}"))
}

/// Selesaikan `$ref` lokal (`#/components/...`) satu tingkat
/// berulang dengan batas agar tidak berputar.
fn resolve<'a>(root: &'a Value, mut value: &'a Value) -> &'a Value {
    for _ in 0..8 {
        let Some(reference) = value.get("$ref").and_then(Value::as_str) else {
            return value;
        };
        let Some(pointer) = reference.strip_prefix('#') else {
            return value;
        };
        match root.pointer(pointer) {
            Some(target) => value = target,
            None => return value,
        }
    }
    value
}

/// Nilai contoh dari schema: example/default/enum, atau skeleton
/// dari properties/items/tipe.
fn schema_example(root: &Value, schema: &Value, depth: usize) -> Value {
    let schema = resolve(root, schema);
    if let Some(example) = schema.get("example") {
        return example.clone();
    }
    if let Some(default) = schema.get("default") {
        return default.clone();
    }
    if let Some(first) = schema
        .get("enum")
        .and_then(Value::as_array)
        .and_then(|values| values.first())
    {
        return first.clone();
    }
    if depth > 6 {
        return Value::Null;
    }
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        let mut object = Map::new();
        for (name, property) in properties {
            object.insert(name.clone(), schema_example(root, property, depth + 1));
        }
        return Value::Object(object);
    }
    match text(schema, "type") {
        "array" => Value::Array(vec![schema_example(
            root,
            schema.get("items").unwrap_or(&Value::Null),
            depth + 1,
        )]),
        "integer" | "number" => json!(0),
        "boolean" => json!(true),
        "object" => json!({}),
        _ => match text(schema, "format") {
            "date-time" => json!("2026-01-01T00:00:00Z"),
            "date" => json!("2026-01-01"),
            "email" => json!("a@b.id"),
            "uuid" => json!("00000000-0000-0000-0000-000000000000"),
            _ => json!("string"),
        },
    }
}

fn parameter_example(root: &Value, parameter: &Value) -> String {
    if let Some(example) = parameter.get("example") {
        return scalar(example);
    }
    if let Some(schema) = parameter.get("schema") {
        return scalar(&schema_example(root, schema, 0));
    }
    // Swagger 2: tipe langsung di parameter.
    scalar(&schema_example(root, parameter, 0))
}

fn scalar(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn base_url(root: &Value) -> String {
    if let Some(server) = root
        .get("servers")
        .and_then(Value::as_array)
        .and_then(|servers| servers.first())
    {
        let mut url = text(server, "url").to_string();
        if let Some(variables) = server.get("variables").and_then(Value::as_object) {
            for (name, variable) in variables {
                url = url.replace(
                    &format!("{{{name}}}"),
                    variable
                        .get("default")
                        .and_then(Value::as_str)
                        .unwrap_or_default(),
                );
            }
        }
        return url.trim_end_matches('/').to_string();
    }
    // Swagger 2.
    let host = text(root, "host");
    let base_path = text(root, "basePath");
    if host.is_empty() {
        return base_path.trim_end_matches('/').to_string();
    }
    let scheme = root
        .get("schemes")
        .and_then(Value::as_array)
        .and_then(|schemes| schemes.first())
        .and_then(Value::as_str)
        .unwrap_or("https");
    format!("{scheme}://{host}{}", base_path.trim_end_matches('/'))
}

fn security_schemes(root: &Value) -> BTreeMap<String, Value> {
    let mut schemes = BTreeMap::new();
    for container in [
        root.pointer("/components/securitySchemes"),
        root.get("securityDefinitions"),
    ] {
        if let Some(object) = container.and_then(Value::as_object) {
            for (name, scheme) in object {
                schemes.insert(name.clone(), scheme.clone());
            }
        }
    }
    schemes
}

fn auth_from_scheme(scheme: &Value) -> Auth {
    let kind = text(scheme, "type").to_ascii_lowercase();
    let scheme_name = text(scheme, "scheme").to_ascii_lowercase();
    match kind.as_str() {
        "http" if scheme_name == "bearer" => Auth::Bearer {
            token: "{{token}}".to_string(),
        },
        "http" if scheme_name == "digest" => Auth::Digest {
            username: String::new(),
            password: String::new(),
        },
        "http" | "basic" => Auth::Basic {
            username: String::new(),
            password: String::new(),
        },
        "apikey" => Auth::ApiKey {
            key: text(scheme, "name").to_string(),
            value: "{{apiKey}}".to_string(),
            placement: if text(scheme, "in") == "query" {
                ApiKeyPlacement::Query
            } else {
                ApiKeyPlacement::Header
            },
        },
        "oauth2" => {
            // OpenAPI 3: flows.*; Swagger 2: flow + tokenUrl.
            let flows = scheme.get("flows").and_then(Value::as_object);
            let (grant, flow) = flows.map_or_else(
                || (OAuth2Grant::from_label(text(scheme, "flow")), None),
                |flows| {
                    for (name, grant) in [
                        ("clientCredentials", OAuth2Grant::ClientCredentials),
                        ("password", OAuth2Grant::Password),
                        ("authorizationCode", OAuth2Grant::AuthorizationCode),
                        ("implicit", OAuth2Grant::Implicit),
                    ] {
                        if let Some(flow) = flows.get(name) {
                            return (grant, Some(flow.clone()));
                        }
                    }
                    (OAuth2Grant::ClientCredentials, None)
                },
            );
            let flow_text = |key: &str| {
                flow.as_ref().map_or_else(
                    || text(scheme, key).to_string(),
                    |f| text(f, key).to_string(),
                )
            };
            Auth::OAuth2 {
                grant,
                token_url: {
                    let url = flow_text("tokenUrl");
                    if url.is_empty() {
                        text(scheme, "tokenUrl").to_string()
                    } else {
                        url
                    }
                },
                auth_url: {
                    let url = flow_text("authorizationUrl");
                    if url.is_empty() {
                        text(scheme, "authorizationUrl").to_string()
                    } else {
                        url
                    }
                },
                client_id: String::new(),
                client_secret: String::new(),
                username: String::new(),
                password: String::new(),
                scope: flow
                    .as_ref()
                    .and_then(|f| f.get("scopes"))
                    .and_then(Value::as_object)
                    .map_or_default(|scopes| scopes.keys().cloned().collect::<Vec<_>>().join(" ")),
                redirect_uri: String::new(),
                access_token: String::new(),
                refresh_token: String::new(),
                authorization_code: String::new(),
            }
        }
        "openidconnect" => Auth::Bearer {
            token: "{{token}}".to_string(),
        },
        _ => Auth::None,
    }
}

fn operation_auth(root: &Value, operation: &Value, schemes: &BTreeMap<String, Value>) -> Auth {
    let security = operation.get("security").or_else(|| root.get("security"));
    let Some(requirements) = security.and_then(Value::as_array) else {
        return Auth::None;
    };
    for requirement in requirements {
        if let Some(object) = requirement.as_object() {
            for name in object.keys() {
                if let Some(scheme) = schemes.get(name) {
                    return auth_from_scheme(scheme);
                }
            }
        }
    }
    Auth::None
}

fn body_from_content(root: &Value, content: &Value) -> RequestBody {
    let Some(object) = content.as_object() else {
        return RequestBody::None;
    };
    let pick = |wanted: &[&str]| {
        wanted.iter().find_map(|mime| {
            object
                .iter()
                .find(|(key, _)| key.contains(mime))
                .map(|(_, media)| media)
        })
    };
    if let Some(media) = pick(&["application/json", "+json"]) {
        let example = media
            .get("example")
            .cloned()
            .or_else(|| {
                media
                    .get("examples")
                    .and_then(Value::as_object)
                    .and_then(|examples| examples.values().next())
                    .and_then(|example| example.get("value").cloned())
            })
            .unwrap_or_else(|| {
                schema_example(root, media.get("schema").unwrap_or(&Value::Null), 0)
            });
        return RequestBody::Json(
            serde_json::to_string_pretty(&example).unwrap_or_else(|_| "{}".to_string()),
        );
    }
    if let Some(media) = pick(&["application/x-www-form-urlencoded"]) {
        return RequestBody::FormUrlEncoded(schema_fields(root, media));
    }
    if let Some(media) = pick(&["multipart/form-data"]) {
        return RequestBody::Multipart(
            schema_fields(root, media)
                .into_iter()
                .map(|row| {
                    let mut field = FormField::text(row.key, row.value);
                    field.enabled = row.enabled;
                    field
                })
                .collect(),
        );
    }
    if let Some(media) = pick(&["xml"]) {
        let example = media.get("example").map_or_default(scalar);
        return RequestBody::Xml(if example.is_empty() {
            "<root/>".to_string()
        } else {
            example
        });
    }
    if let Some((mime, media)) = object.iter().next() {
        return RequestBody::Raw {
            content_type: mime.clone(),
            text: media.get("example").map_or_default(scalar),
        };
    }
    RequestBody::None
}

fn schema_fields(root: &Value, media: &Value) -> Vec<KeyValue> {
    let schema = resolve(root, media.get("schema").unwrap_or(&Value::Null));
    schema
        .get("properties")
        .and_then(Value::as_object)
        .map_or_default(|properties| {
            properties
                .iter()
                .map(|(name, property)| {
                    KeyValue::new(name, scalar(&schema_example(root, property, 0)))
                })
                .collect()
        })
}

const OPERATIONS: [&str; 7] = ["get", "post", "put", "patch", "delete", "head", "options"];

/// Import dokumen `OpenAPI` 3 / Swagger 2.
#[allow(clippy::too_many_lines)]
pub fn import_openapi(text_input: &str) -> Result<ImportedCollection, String> {
    let root = parse_openapi_document(text_input)?;
    if root.get("openapi").is_none() && root.get("swagger").is_none() {
        return Err("bukan dokumen OpenAPI/Swagger (openapi/swagger tidak ada)".to_string());
    }
    let name = {
        let title = root
            .pointer("/info/title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if title.is_empty() {
            "Import OpenAPI".to_string()
        } else {
            title.to_string()
        }
    };
    let base = base_url(&root);
    let schemes = security_schemes(&root);
    let mut collection = Collection {
        name,
        ..Collection::default()
    };
    let paths = root
        .get("paths")
        .and_then(Value::as_object)
        .ok_or("dokumen OpenAPI tanpa paths")?;
    for (path, item) in paths {
        let item = resolve(&root, item);
        let shared_parameters = item.get("parameters").cloned();
        for operation_name in OPERATIONS {
            let Some(operation) = item.get(operation_name) else {
                continue;
            };
            let method = operation_name.parse::<Method>().unwrap_or(Method::Get);
            let mut url_path = path.clone();
            let mut query_params = Vec::new();
            let mut headers = Vec::new();
            let mut body = RequestBody::None;
            let mut parameters: Vec<Value> = Vec::new();
            for source in [shared_parameters.as_ref(), operation.get("parameters")] {
                if let Some(rows) = source.and_then(Value::as_array) {
                    parameters.extend(rows.iter().cloned());
                }
            }
            for parameter in &parameters {
                let parameter = resolve(&root, parameter);
                let param_name = text(parameter, "name");
                if param_name.is_empty() {
                    continue;
                }
                match text(parameter, "in") {
                    "query" => query_params.push(KeyValue::new(
                        param_name,
                        parameter_example(&root, parameter),
                    )),
                    "header" => {
                        headers.push(Header::new(param_name, parameter_example(&root, parameter)));
                    }
                    "path" => {
                        url_path = url_path.replace(
                            &format!("{{{param_name}}}"),
                            &format!("{{{{{param_name}}}}}"),
                        );
                    }
                    "body" => {
                        // Swagger 2 body parameter.
                        let example = schema_example(
                            &root,
                            parameter.get("schema").unwrap_or(&Value::Null),
                            0,
                        );
                        body = RequestBody::Json(
                            serde_json::to_string_pretty(&example)
                                .unwrap_or_else(|_| "{}".to_string()),
                        );
                    }
                    "formData" => {
                        let row = KeyValue::new(param_name, parameter_example(&root, parameter));
                        match &mut body {
                            RequestBody::FormUrlEncoded(rows) => rows.push(row),
                            _ => body = RequestBody::FormUrlEncoded(vec![row]),
                        }
                    }
                    _ => {}
                }
            }
            if let Some(request_body) = operation.get("requestBody") {
                let request_body = resolve(&root, request_body);
                if let Some(content) = request_body.get("content") {
                    body = body_from_content(&root, content);
                }
            }
            let folder = operation
                .get("tags")
                .and_then(Value::as_array)
                .and_then(|tags| tags.first())
                .and_then(Value::as_str)
                .map(str::to_string);
            if let Some(folder_name) = &folder {
                if !collection.folders.iter().any(|f| &f.name == folder_name) {
                    collection.folders.push(Folder {
                        name: folder_name.clone(),
                        ..Folder::default()
                    });
                }
            }
            let request_name = {
                let summary = text(operation, "summary");
                let operation_id = text(operation, "operationId");
                if !summary.is_empty() {
                    summary.to_string()
                } else if !operation_id.is_empty() {
                    operation_id.to_string()
                } else {
                    format!("{method} {path}")
                }
            };
            collection.requests.push(ApiRequest {
                name: request_name,
                method,
                url: format!("{base}{url_path}"),
                headers,
                query_params,
                auth: operation_auth(&root, operation, &schemes),
                body,
                folder,
                examples: response_examples(&root, operation),
                ..ApiRequest::new("", Method::Get, "")
            });
        }
    }
    if collection.requests.is_empty() {
        return Err("tidak ada operasi di dokumen OpenAPI ini".to_string());
    }
    // Snapshot endpoint untuk sinkronisasi berikutnya; sumber
    // diisi pengguna/shell saat import dari URL/file.
    collection.openapi = Some(OpenApiSync {
        source: String::new(),
        last_synced: String::new(),
        endpoints: spec_endpoints(text_input).unwrap_or_default(),
    });
    Ok(ImportedCollection {
        collection,
        environments: Vec::new(),
        format: crate::ImportFormat::OpenApi,
        warnings: Vec::new(),
    })
}

/// Daftar endpoint dokumen `OpenAPI`/Swagger (API specs viewer
/// + snapshot sinkronisasi), urut path lalu method.
pub fn spec_endpoints(text_input: &str) -> Result<Vec<SpecEndpoint>, String> {
    let root = parse_openapi_document(text_input)?;
    if root.get("openapi").is_none() && root.get("swagger").is_none() {
        return Err("bukan dokumen OpenAPI/Swagger (openapi/swagger tidak ada)".to_string());
    }
    let paths = root
        .get("paths")
        .and_then(Value::as_object)
        .ok_or("dokumen OpenAPI tanpa paths")?;
    let mut endpoints = Vec::new();
    for (path, item) in paths {
        let item = resolve(&root, item);
        for operation_name in OPERATIONS {
            let Some(operation) = item.get(operation_name) else {
                continue;
            };
            endpoints.push(SpecEndpoint {
                method: operation_name.to_ascii_uppercase(),
                path: path.clone(),
                summary: text(operation, "summary").to_string(),
                operation_id: text(operation, "operationId").to_string(),
            });
        }
    }
    Ok(endpoints)
}

/// Judul + versi dokumen spec untuk viewer.
pub fn spec_info(text_input: &str) -> Result<(String, String), String> {
    let root = parse_openapi_document(text_input)?;
    Ok((
        root.pointer("/info/title")
            .and_then(Value::as_str)
            .unwrap_or("OpenAPI")
            .to_string(),
        root.pointer("/info/version")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    ))
}

/// Sinkronkan collection dengan dokumen spec terbaru: request/
/// folder diganti hasil import, tetapi settings collection
/// (auth/headers/vars/script/docs/presets/protobuf/proxy/certs/
/// app) dipertahankan. Mengembalikan diff endpoint.
pub fn sync_collection_from_openapi(
    collection: &mut Collection,
    text_input: &str,
    source: &str,
    synced_at: &str,
) -> Result<SpecDiff, String> {
    let endpoints = spec_endpoints(text_input)?;
    let old = collection
        .openapi
        .as_ref()
        .map_or_else(Vec::new, |sync| sync.endpoints.clone());
    let diff = diff_endpoints(&old, &endpoints);
    let imported = import_openapi(text_input)?.collection;
    collection.requests = imported.requests;
    collection.folders = imported.folders;
    collection.openapi = Some(OpenApiSync {
        source: source.to_string(),
        last_synced: synced_at.to_string(),
        endpoints,
    });
    Ok(diff)
}

/// Contoh response dari `responses` operasi: status + contoh
/// body media (example/examples/schema skeleton) + header
/// contoh. Dipakai examples request dan mock server.
fn response_examples(root: &Value, operation: &Value) -> Vec<ResponseExample> {
    let mut examples = Vec::new();
    let Some(responses) = operation.get("responses").and_then(Value::as_object) else {
        return examples;
    };
    for (status_text, response) in responses {
        let response = resolve(root, response);
        let status: u16 = status_text.parse().unwrap_or(200);
        let mut headers = Vec::new();
        if let Some(header_map) = response.get("headers").and_then(Value::as_object) {
            for (name, header) in header_map {
                let header = resolve(root, header);
                let value = header
                    .get("example")
                    .map_or_else(|| parameter_example(root, header), scalar);
                headers.push(Header::new(name, value));
            }
        }
        let mut body = String::new();
        // OpenAPI 3: content.<mime>.example/schema.
        if let Some(content) = response.get("content").and_then(Value::as_object) {
            let media = content
                .iter()
                .find(|(mime, _)| mime.contains("json"))
                .or_else(|| content.iter().next())
                .map(|(mime, media)| (mime.clone(), media));
            if let Some((mime, media)) = media {
                if !headers
                    .iter()
                    .any(|h| h.name.eq_ignore_ascii_case("content-type"))
                {
                    headers.push(Header::new("Content-Type", mime));
                }
                let example = media
                    .get("example")
                    .cloned()
                    .or_else(|| {
                        media
                            .get("examples")
                            .and_then(Value::as_object)
                            .and_then(|examples| examples.values().next())
                            .and_then(|example| resolve(root, example).get("value").cloned())
                    })
                    .unwrap_or_else(|| {
                        schema_example(root, media.get("schema").unwrap_or(&Value::Null), 0)
                    });
                body = match &example {
                    Value::String(text) => text.clone(),
                    other => serde_json::to_string_pretty(other).unwrap_or_default(),
                };
            }
        }
        // Swagger 2: schema + examples langsung di response.
        if body.is_empty() {
            if let Some(example) = response
                .get("examples")
                .and_then(Value::as_object)
                .and_then(|examples| examples.values().next())
            {
                body = match example {
                    Value::String(text) => text.clone(),
                    other => serde_json::to_string_pretty(other).unwrap_or_default(),
                };
            } else if let Some(schema) = response.get("schema") {
                let example = schema_example(root, schema, 0);
                body = serde_json::to_string_pretty(&example).unwrap_or_default();
            }
        }
        let description = text(response, "description");
        examples.push(ResponseExample {
            name: if description.is_empty() {
                format!("{status}")
            } else {
                format!("{status} {description}")
            },
            status,
            headers,
            body,
            saved_at: String::new(),
        });
    }
    examples.sort_by_key(|example| example.status);
    examples
}

/// Buat mock server dari dokumen `OpenAPI`/Swagger: tiap
/// operasi menjadi route dari response contohnya (status
/// sukses terkecil yang dipilih; tanpa contoh = 200 `{}`).
pub fn mock_from_openapi(text_input: &str, port: u16) -> Result<MockServerConfig, String> {
    let root = parse_openapi_document(text_input)?;
    if root.get("openapi").is_none() && root.get("swagger").is_none() {
        return Err("bukan dokumen OpenAPI/Swagger".to_string());
    }
    let title = root
        .pointer("/info/title")
        .and_then(Value::as_str)
        .unwrap_or("OpenAPI");
    let base_path = {
        let base = base_url(&root);
        domain::mock::path_from_url(&base)
    };
    let mut routes = Vec::new();
    let paths = root
        .get("paths")
        .and_then(Value::as_object)
        .ok_or("dokumen OpenAPI tanpa paths")?;
    for (path, item) in paths {
        let item = resolve(&root, item);
        for operation_name in OPERATIONS {
            let Some(operation) = item.get(operation_name) else {
                continue;
            };
            let method = operation_name.parse::<Method>().unwrap_or(Method::Get);
            let full_path = if base_path == "/" {
                path.clone()
            } else {
                format!("{}{path}", base_path.trim_end_matches('/'))
            };
            let examples = response_examples(&root, operation);
            let chosen = examples
                .iter()
                .find(|example| (200..300).contains(&example.status))
                .or_else(|| examples.first());
            let summary = text(operation, "summary");
            let operation_id = text(operation, "operationId");
            let name = if !summary.is_empty() {
                summary.to_string()
            } else if !operation_id.is_empty() {
                operation_id.to_string()
            } else {
                format!("{method} {path}")
            };
            routes.push(MockRoute {
                name,
                matcher: MockMatcher {
                    method: Some(method),
                    path: full_path,
                    ..MockMatcher::default()
                },
                response: chosen.map_or_else(
                    || MockResponseSpec {
                        status: 200,
                        headers: vec![Header::new("Content-Type", "application/json")],
                        body: "{}".to_string(),
                        delay_ms: 0,
                    },
                    |example| MockResponseSpec {
                        status: example.status,
                        headers: example.headers.clone(),
                        body: example.body.clone(),
                        delay_ms: 0,
                    },
                ),
            });
        }
    }
    if routes.is_empty() {
        return Err("tidak ada operasi di dokumen OpenAPI ini".to_string());
    }
    Ok(MockServerConfig {
        name: format!("Mock {title}"),
        port,
        source_collection: String::new(),
        routes,
    })
}

/// Pisah URL menjadi (origin, path); `{{var}}` di path -> `{var}`.
fn split_origin(url: &str) -> (String, String) {
    let without_query = url.split('?').next().unwrap_or(url);
    let (origin, path) = match without_query.find("://") {
        Some(index) => {
            let rest = &without_query[index + 3..];
            match rest.find('/') {
                Some(slash) => (
                    without_query[..index + 3 + slash].to_string(),
                    rest[slash..].to_string(),
                ),
                None => (without_query.to_string(), "/".to_string()),
            }
        }
        None => (String::new(), without_query.to_string()),
    };
    let path = if path.is_empty() {
        "/".to_string()
    } else if path.starts_with('/') {
        path
    } else {
        format!("/{path}")
    };
    (origin, path.replace("{{", "{").replace("}}", "}"))
}

fn path_parameters(path: &str) -> Vec<Value> {
    let mut parameters = Vec::new();
    let mut rest = path;
    while let Some(start) = rest.find('{') {
        let Some(end) = rest[start..].find('}') else {
            break;
        };
        let name = &rest[start + 1..start + end];
        if !name.is_empty() {
            parameters.push(json!({
                "name": name, "in": "path", "required": true,
                "schema": { "type": "string" }
            }));
        }
        rest = &rest[start + end + 1..];
    }
    parameters
}

fn export_body(body: &RequestBody) -> Option<Value> {
    let content = match body {
        RequestBody::None => return None,
        RequestBody::Json(text) => {
            let example: Value =
                serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.clone()));
            json!({ "application/json": { "example": example } })
        }
        RequestBody::GraphQl { query, variables } => json!({
            "application/json": { "example": { "query": query, "variables": variables } }
        }),
        RequestBody::FormUrlEncoded(rows) => {
            let mut properties = Map::new();
            for row in rows {
                properties.insert(
                    row.key.clone(),
                    json!({ "type": "string", "example": row.value }),
                );
            }
            json!({
                "application/x-www-form-urlencoded": {
                    "schema": { "type": "object", "properties": properties }
                }
            })
        }
        RequestBody::Multipart(fields) => {
            let mut properties = Map::new();
            for field in fields {
                properties.insert(field.name.clone(), json!({ "type": "string" }));
            }
            json!({
                "multipart/form-data": {
                    "schema": { "type": "object", "properties": properties }
                }
            })
        }
        RequestBody::Xml(text) => json!({ "application/xml": { "example": text } }),
        RequestBody::Soap { envelope, .. } => {
            json!({ "text/xml": { "example": envelope } })
        }
        RequestBody::Raw { content_type, text } => {
            let mut object = Map::new();
            object.insert(content_type.clone(), json!({ "example": text }));
            Value::Object(object)
        }
        RequestBody::Sparql(text) => {
            json!({ "application/sparql-query": { "example": text } })
        }
        RequestBody::Binary { content_type, .. } => {
            let mut object = Map::new();
            object.insert(
                content_type.clone(),
                json!({ "schema": { "type": "string", "format": "binary" } }),
            );
            Value::Object(object)
        }
    };
    Some(json!({ "content": content }))
}

fn export_security(auth: &Auth, schemes: &mut Map<String, Value>) -> Option<Value> {
    let (name, scheme) = match auth {
        Auth::Bearer { .. } => ("bearerAuth", json!({ "type": "http", "scheme": "bearer" })),
        Auth::Basic { .. } => ("basicAuth", json!({ "type": "http", "scheme": "basic" })),
        Auth::ApiKey { key, placement, .. } => (
            "apiKeyAuth",
            json!({
                "type": "apiKey", "name": key,
                "in": if *placement == ApiKeyPlacement::Query { "query" } else { "header" }
            }),
        ),
        Auth::OAuth2 {
            grant,
            token_url,
            auth_url,
            scope,
            ..
        } => {
            let flow_name = match grant {
                OAuth2Grant::ClientCredentials => "clientCredentials",
                OAuth2Grant::Password => "password",
                OAuth2Grant::AuthorizationCode => "authorizationCode",
                OAuth2Grant::Implicit => "implicit",
            };
            let mut flow = Map::new();
            if !token_url.is_empty() {
                flow.insert("tokenUrl".to_string(), json!(token_url));
            }
            if !auth_url.is_empty() {
                flow.insert("authorizationUrl".to_string(), json!(auth_url));
            }
            flow.insert(
                "scopes".to_string(),
                if scope.is_empty() {
                    json!({})
                } else {
                    json!({ scope.clone(): "" })
                },
            );
            let mut flows = Map::new();
            flows.insert(flow_name.to_string(), Value::Object(flow));
            ("oauth2Auth", json!({ "type": "oauth2", "flows": flows }))
        }
        _ => return None,
    };
    schemes.entry(name.to_string()).or_insert(scheme);
    let mut requirement = Map::new();
    requirement.insert(name.to_string(), json!([]));
    Some(Value::Array(vec![Value::Object(requirement)]))
}

/// Export collection menjadi dokumen `OpenAPI` 3.0 (YAML).
pub fn export_openapi(collection: &Collection) -> Result<String, String> {
    let mut paths = Map::new();
    let mut schemes = Map::new();
    let mut server = String::new();
    for request in &collection.requests {
        if request.kind != RequestKind::Http && request.kind != RequestKind::GraphQl {
            continue;
        }
        let (origin, path) = split_origin(&request.url);
        if server.is_empty() && !origin.is_empty() && !origin.contains("{{") {
            server = origin;
        }
        let mut parameters = path_parameters(&path);
        for param in request.query_params.iter().filter(|p| p.enabled) {
            parameters.push(json!({
                "name": param.key, "in": "query", "required": false,
                "schema": { "type": "string" }, "example": param.value
            }));
        }
        for header in &request.headers {
            if header.name.eq_ignore_ascii_case("content-type")
                || header.name.eq_ignore_ascii_case("authorization")
            {
                continue;
            }
            parameters.push(json!({
                "name": header.name, "in": "header", "required": false,
                "schema": { "type": "string" }, "example": header.value
            }));
        }
        let mut operation = Map::new();
        operation.insert("summary".to_string(), json!(request.name));
        if let Some(folder) = &request.folder {
            operation.insert("tags".to_string(), json!([folder]));
        }
        if !parameters.is_empty() {
            operation.insert("parameters".to_string(), Value::Array(parameters));
        }
        if let Some(body) = export_body(&request.body) {
            operation.insert("requestBody".to_string(), body);
        }
        let auth = if request.auth == Auth::Inherit {
            &collection.auth
        } else {
            &request.auth
        };
        if let Some(security) = export_security(auth, &mut schemes) {
            operation.insert("security".to_string(), security);
        }
        operation.insert(
            "responses".to_string(),
            json!({ "200": { "description": "OK" } }),
        );
        let item = paths
            .entry(path)
            .or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(item) = item {
            item.insert(
                request.method.to_string().to_ascii_lowercase(),
                Value::Object(operation),
            );
        }
    }
    let mut root = Map::new();
    root.insert("openapi".to_string(), json!("3.0.3"));
    root.insert(
        "info".to_string(),
        json!({ "title": collection.name, "version": "1.0.0" }),
    );
    if !server.is_empty() {
        root.insert("servers".to_string(), json!([{ "url": server }]));
    }
    root.insert("paths".to_string(), Value::Object(paths));
    if !schemes.is_empty() {
        root.insert(
            "components".to_string(),
            json!({ "securitySchemes": schemes }),
        );
    }
    crate::yaml::to_yaml(&Value::Object(root))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPENAPI3: &str = r"
openapi: 3.0.3
info:
  title: API Toko OpenAPI
  version: 1.0.0
servers:
  - url: https://api.contoh.id/v1
paths:
  /produk:
    get:
      summary: Daftar produk
      tags: [Produk]
      parameters:
        - name: page
          in: query
          schema: { type: integer, default: 1 }
      security:
        - bearerAuth: []
      responses: { '200': { description: OK } }
    post:
      operationId: buatProduk
      requestBody:
        content:
          application/json:
            schema:
              type: object
              properties:
                nama: { type: string, example: Kopi }
                harga: { type: integer }
      responses: { '201': { description: Dibuat } }
  /produk/{id}:
    get:
      summary: Detail produk
      parameters:
        - name: id
          in: path
          required: true
          schema: { type: integer }
      responses: { '200': { description: OK } }
components:
  securitySchemes:
    bearerAuth: { type: http, scheme: bearer }
";

    const SWAGGER2: &str = r#"{
      "swagger": "2.0",
      "info": { "title": "API Lama", "version": "1" },
      "host": "lama.contoh.id", "basePath": "/api", "schemes": ["https"],
      "paths": {
        "/login": { "post": {
          "summary": "Login",
          "parameters": [
            { "name": "body", "in": "body", "schema": { "type": "object",
              "properties": { "email": { "type": "string" } } } }
          ],
          "responses": { "200": { "description": "OK" } }
        } }
      },
      "securityDefinitions": {
        "apiKey": { "type": "apiKey", "name": "X-Key", "in": "header" }
      },
      "security": [{ "apiKey": [] }]
    }"#;

    #[test]
    fn import_openapi3_yaml() {
        let imported = import_openapi(OPENAPI3).expect("openapi3");
        assert_eq!(imported.collection.name, "API Toko OpenAPI");
        assert_eq!(imported.collection.requests.len(), 3);
        let daftar = &imported.collection.requests[0];
        assert_eq!(daftar.url, "https://api.contoh.id/v1/produk");
        assert_eq!(daftar.folder.as_deref(), Some("Produk"));
        assert_eq!(daftar.query_params[0].value, "1");
        assert!(matches!(daftar.auth, Auth::Bearer { .. }));
        match &imported.collection.requests[1].body {
            RequestBody::Json(text) => {
                assert!(text.contains("\"Kopi\""), "{text}");
                assert!(text.contains("\"harga\": 0"), "{text}");
            }
            other => panic!("body salah: {other:?}"),
        }
        assert_eq!(
            imported.collection.requests[2].url,
            "https://api.contoh.id/v1/produk/{{id}}"
        );
    }

    #[test]
    fn import_swagger2_json() {
        let imported = import_openapi(SWAGGER2).expect("swagger2");
        assert_eq!(imported.collection.requests.len(), 1);
        let login = &imported.collection.requests[0];
        assert_eq!(login.url, "https://lama.contoh.id/api/login");
        assert!(matches!(login.auth, Auth::ApiKey { .. }));
        assert!(matches!(login.body, RequestBody::Json(_)));
    }

    #[test]
    fn export_openapi_lalu_import_lagi() {
        let imported = import_openapi(OPENAPI3).expect("openapi3");
        let exported = export_openapi(&imported.collection).expect("export openapi");
        assert!(exported.contains("openapi: 3.0.3"), "{exported}");
        assert!(exported.contains("bearerAuth"), "{exported}");
        let back = import_openapi(&exported).expect("import ulang");
        assert_eq!(back.collection.requests.len(), 3);
        assert_eq!(back.collection.requests[0].name, "Daftar produk");
    }
    #[test]
    fn spec_endpoints_dan_sync_diff() {
        let endpoints = spec_endpoints(OPENAPI3).expect("endpoints");
        assert_eq!(endpoints.len(), 3);
        assert_eq!(endpoints[0].key(), "GET /produk");
        let mut collection = import_openapi(OPENAPI3).expect("import").collection;
        collection.docs = "catatan saya".to_string();
        let updated = OPENAPI3.replace("Daftar produk", "Daftar produk v2");
        let diff = sync_collection_from_openapi(
            &mut collection,
            &updated,
            "https://a.b/openapi.yaml",
            "2026-12-14 02:00:00",
        )
        .expect("sync");
        assert_eq!(diff.changed.len(), 1);
        assert!(diff.added.is_empty() && diff.removed.is_empty());
        assert_eq!(collection.docs, "catatan saya");
        let sync = collection.openapi.as_ref().expect("sync tersimpan");
        assert_eq!(sync.source, "https://a.b/openapi.yaml");
        assert_eq!(sync.endpoints.len(), 3);
        // Sync kedua tanpa perubahan -> diff kosong.
        let diff = sync_collection_from_openapi(
            &mut collection,
            &updated,
            "https://a.b/openapi.yaml",
            "2026-12-14 03:00:00",
        )
        .expect("sync kedua");
        assert!(diff.is_empty(), "{diff:?}");
    }
}
