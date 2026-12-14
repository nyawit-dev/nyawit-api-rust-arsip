//! Import Bruno: folder collection `.bru` + `bruno.json` +
//! `environments/*.bru` sebagai SUMBER IMPORT saja (keputusan
//! pengguna 2026-12-14: `.bru` bukan format simpan kita; hasil
//! import disimpan sebagai YAML `*.nyawit.yaml`).
//!
//! Format `.bru` adalah blok teks `nama { ... }`: `meta`,
//! method (`get`/`post`/...), `params:query`, `headers`,
//! `auth:<jenis>`, `body:<jenis>`, `script:pre-request`,
//! `script:post-response`, `tests`, `assert`, `vars:pre-request`,
//! `docs`. Blok dictionary berisi baris `kunci: nilai` (`~kunci`
//! = nonaktif); blok teks (body/script/tests/docs) berisi teks
//! bebas yang di-indentasi. Blok ditutup baris `}` di kolom 0 —
//! aturan yang sama dipakai parser Bruno sendiri secara praktis.
//!
//! Yang tidak punya padanan model kita dan dilewati (tercatat di
//! `docs` markdown + headers collection/folder/request + tags +
//! settings per-request kini terbawa (batch 5). Batas (lihat
//! `vars:post-response` diterjemahkan jadi script post-response
//! `bru.setVar(...)` agar perilakunya tetap jalan.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use domain::encoding::split_query;
use domain::models::{
    ApiKeyPlacement, ApiRequest, Auth, Collection, Environment, Folder, FormField, Header,
    KeyValue, Method, OAuth2Grant, RequestBody, RequestKind,
};
use domain::scripting::Variable;
use domain::Assertion;

use crate::ImportedCollection;

/// Satu blok `.bru`: nama (`body:json`) + isi mentah.
#[derive(Debug, Clone, PartialEq)]
pub struct BruBlock {
    pub name: String,
    pub content: String,
}

/// Pecah teks `.bru` menjadi blok-blok berurutan.
#[must_use]
pub fn parse_bru_blocks(text: &str) -> Vec<BruBlock> {
    // File dari editor Windows sering ber-BOM; tanpa dibuang,
    // blok pertama (biasanya `meta`) tidak dikenali.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut blocks = Vec::new();
    let mut current: Option<(String, Vec<String>)> = None;
    for line in text.lines() {
        if let Some((name, lines)) = &mut current {
            // Penutup blok di kolom 0 (boleh ada spasi ekor);
            // `}` berindentasi adalah isi body/script.
            if line.trim_end() == "}" || line.trim_end() == "]" {
                blocks.push(BruBlock {
                    name: std::mem::take(name),
                    content: dedent(lines),
                });
                current = None;
            } else {
                lines.push(line.to_string());
            }
            continue;
        }
        let trimmed = line.trim();
        if let Some(header) = trimmed
            .strip_suffix('{')
            .or_else(|| trimmed.strip_suffix('['))
        {
            let name = header.trim();
            if !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_'))
            {
                current = Some((name.to_string(), Vec::new()));
            }
        }
    }
    if let Some((name, lines)) = current {
        blocks.push(BruBlock {
            name,
            content: dedent(&lines),
        });
    }
    blocks
}

fn dedent(lines: &[String]) -> String {
    let indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| {
            if line.len() >= indent {
                &line[indent..]
            } else {
                line.trim_start()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim_matches('\n')
        .to_string()
}

/// Baris dictionary `kunci: nilai`; `~kunci` = nonaktif.
fn parse_dictionary(content: &str) -> Vec<(String, String, bool)> {
    let mut rows = Vec::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let (enabled, line) = match line.strip_prefix('~') {
            Some(rest) => (false, rest.trim_start()),
            None => (true, line),
        };
        if let Some((key, value)) = line.split_once(':') {
            rows.push((key.trim().to_string(), value.trim().to_string(), enabled));
        }
    }
    rows
}

fn dict_get<'a>(rows: &'a [(String, String, bool)], key: &str) -> Option<&'a str> {
    rows.iter()
        .find(|(k, _, enabled)| *enabled && k == key)
        .map(|(_, v, _)| v.as_str())
}

fn block<'a>(blocks: &'a [BruBlock], name: &str) -> Option<&'a BruBlock> {
    blocks.iter().find(|b| b.name == name)
}

fn variables_from(rows: &[(String, String, bool)]) -> Vec<Variable> {
    rows.iter()
        .map(|(name, value, enabled)| Variable {
            name: name.clone(),
            value: value.clone(),
            secret: false,
            enabled: *enabled,
        })
        .collect()
}

/// Auth Bruno dari blok `auth:<jenis>` (+ jenis dari blok method).
fn parse_auth(blocks: &[BruBlock], declared: Option<&str>) -> Auth {
    let kind = declared.unwrap_or("none").trim().to_ascii_lowercase();
    let rows =
        block(blocks, &format!("auth:{kind}")).map_or_default(|b| parse_dictionary(&b.content));
    let get = |key: &str| dict_get(&rows, key).unwrap_or_default().to_string();
    match kind.as_str() {
        "inherit" => Auth::Inherit,
        "bearer" => Auth::Bearer {
            token: get("token"),
        },
        "basic" => Auth::Basic {
            username: get("username"),
            password: get("password"),
        },
        "apikey" | "api-key" => Auth::ApiKey {
            key: get("key"),
            value: get("value"),
            placement: if get("placement").contains("query") {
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
        "wsse" => Auth::Wsse {
            username: get("username"),
            password: get("password"),
        },
        "oauth2" => Auth::OAuth2 {
            grant: OAuth2Grant::from_label(&get("grant_type")),
            token_url: get("access_token_url"),
            auth_url: get("authorization_url"),
            client_id: get("client_id"),
            client_secret: get("client_secret"),
            username: get("username"),
            password: get("password"),
            scope: get("scope"),
            redirect_uri: get("callback_url"),
            access_token: get("access_token"),
            refresh_token: get("refresh_token"),
            authorization_code: String::new(),
        },
        "awsv4" | "aws-sig-v4" => Auth::AwsSigV4 {
            access_key: get("access_key_id"),
            secret_key: get("secret_access_key"),
            region: get("region"),
            service: get("service"),
            session_token: get("session_token"),
        },
        _ => Auth::None,
    }
}

/// Body Bruno dari deklarasi `body: <jenis>` di blok method.
fn parse_body(blocks: &[BruBlock], declared: Option<&str>) -> RequestBody {
    let kind = declared.unwrap_or("none").trim().to_ascii_lowercase();
    let text_of = |name: &str| block(blocks, name).map_or_else(String::new, |b| b.content.clone());
    match kind.as_str() {
        "json" => RequestBody::Json(text_of("body:json")),
        "text" => RequestBody::Raw {
            content_type: "text/plain".to_string(),
            text: text_of("body:text"),
        },
        "xml" => RequestBody::Xml(text_of("body:xml")),
        "sparql" => RequestBody::Raw {
            content_type: "application/sparql-query".to_string(),
            text: text_of("body:sparql"),
        },
        "form-urlencoded" => RequestBody::FormUrlEncoded(
            parse_dictionary(&text_of("body:form-urlencoded"))
                .into_iter()
                .map(|(key, value, enabled)| KeyValue {
                    key,
                    value,
                    enabled,
                })
                .collect(),
        ),
        "multipart-form" => RequestBody::Multipart(
            parse_dictionary(&text_of("body:multipart-form"))
                .into_iter()
                .map(|(name, value, enabled)| {
                    let mut field = match value
                        .strip_prefix("@file(")
                        .and_then(|rest| rest.strip_suffix(')'))
                    {
                        Some(path) => FormField::file(name, path.trim()),
                        None => FormField::text(name, value),
                    };
                    field.enabled = enabled;
                    field
                })
                .collect(),
        ),
        "graphql" => RequestBody::GraphQl {
            query: text_of("body:graphql"),
            variables: text_of("body:graphql:vars"),
        },
        _ => RequestBody::None,
    }
}

/// Blok `assert` Bruno -> assertion no-code kita.
fn parse_assertions(content: &str) -> Vec<Assertion> {
    let mut assertions = Vec::new();
    for (key, value, enabled) in parse_dictionary(content) {
        if !enabled {
            continue;
        }
        let Some((operator, operand)) = value.split_once(' ') else {
            continue;
        };
        let operand = operand.trim();
        let assertion = if key == "res.status" && operator == "eq" {
            operand
                .parse::<u16>()
                .ok()
                .map(|expected| Assertion::Status { expected })
        } else if key == "res.responseTime" && (operator == "lt" || operator == "lte") {
            operand
                .parse::<u64>()
                .ok()
                .map(|max_ms| Assertion::ResponseTimeBelow { max_ms })
        } else if let Some(header) = key.strip_prefix("res.headers.") {
            match operator {
                "eq" => Some(Assertion::HeaderEquals {
                    name: header.to_string(),
                    expected: operand.to_string(),
                }),
                "contains" => Some(Assertion::HeaderContains {
                    name: header.to_string(),
                    text: operand.to_string(),
                }),
                _ => None,
            }
        } else if let Some(path) = key.strip_prefix("res.body.") {
            match operator {
                "eq" => Some(Assertion::JsonPathEquals {
                    path: path.to_string(),
                    expected: serde_json::from_str(operand)
                        .unwrap_or_else(|_| serde_json::Value::String(operand.to_string())),
                }),
                "isDefined" | "exists" => Some(Assertion::JsonPathExists {
                    path: path.to_string(),
                }),
                _ => None,
            }
        } else if key == "res.body" && operator == "contains" {
            Some(Assertion::BodyContains {
                text: operand.to_string(),
            })
        } else {
            None
        };
        if let Some(assertion) = assertion {
            assertions.push(assertion);
        }
    }
    assertions
}

/// `vars:post-response { token: res.body.token }` -> script
/// post-response setara, karena model kita tidak punya field itu.
fn post_response_vars_script(blocks: &[BruBlock]) -> String {
    let Some(vars) = block(blocks, "vars:post-response") else {
        return String::new();
    };
    parse_dictionary(&vars.content)
        .into_iter()
        .filter(|(_, _, enabled)| *enabled)
        .map(|(name, expression, _)| format!("bru.setVar({name:?}, {expression});"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Blok `settings { timeout: ms, maxRedirects: n,
/// followRedirects: bool, followAuthRedirect: bool,
/// encodeUrl: bool }` Bruno -> pengaturan per-request kita.
fn parse_request_settings(blocks: &[BruBlock]) -> domain::RequestSettings {
    let mut settings = domain::RequestSettings::default();
    let Some(block) = block(blocks, "settings") else {
        return settings;
    };
    for (key, value, enabled) in parse_dictionary(&block.content) {
        if !enabled {
            continue;
        }
        match key.as_str() {
            "timeout" => {
                if let Ok(ms) = value.parse::<u64>() {
                    settings.timeout_secs = Some((ms / 1000).max(1));
                }
            }
            "maxRedirects" => settings.max_redirects = value.parse().ok(),
            "followRedirects" => settings.follow_redirects = value.parse().ok(),
            "followAuthRedirect" => {
                settings.follow_auth_redirect = value.parse().unwrap_or(false);
            }
            "encodeUrl" => settings.url_encoding = value.parse().unwrap_or(true),
            _ => {}
        }
    }
    settings
}

const METHODS: [&str; 7] = ["get", "post", "put", "patch", "delete", "head", "options"];

/// Satu file `.bru` request -> `ApiRequest`.
#[allow(clippy::too_many_lines)]
pub fn parse_bru_request(text: &str, fallback_name: &str) -> Result<ApiRequest, String> {
    let blocks = parse_bru_blocks(text);
    let meta = block(&blocks, "meta").map_or_default(|b| parse_dictionary(&b.content));
    let name = dict_get(&meta, "name")
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback_name)
        .to_string();
    let request_type = dict_get(&meta, "type")
        .unwrap_or("http")
        .to_ascii_lowercase();

    let (method, method_rows) = METHODS
        .iter()
        .find_map(|candidate| {
            block(&blocks, candidate).map(|b| {
                (
                    candidate.parse::<Method>().unwrap_or(Method::Get),
                    parse_dictionary(&b.content),
                )
            })
        })
        .unwrap_or((Method::Get, Vec::new()));
    // Blok khusus grpc/ws membawa url sendiri.
    let special_rows = block(&blocks, "grpc")
        .or_else(|| block(&blocks, "ws"))
        .map_or_default(|b| parse_dictionary(&b.content));
    let rows = if method_rows.is_empty() {
        &special_rows
    } else {
        &method_rows
    };
    let raw_url = dict_get(rows, "url").unwrap_or_default().to_string();
    if raw_url.is_empty() && request_type == "http" && method_rows.is_empty() {
        return Err("file .bru tanpa blok method/url (bukan request Bruno?)".to_string());
    }
    let (url, mut query_params) = split_query(&raw_url);
    if let Some(params) = block(&blocks, "params:query") {
        for (key, value, enabled) in parse_dictionary(&params.content) {
            if let Some(existing) = query_params.iter_mut().find(|p| p.key == key) {
                existing.value = value;
                existing.enabled = enabled;
            } else {
                query_params.push(KeyValue {
                    key,
                    value,
                    enabled,
                });
            }
        }
    }
    let headers = block(&blocks, "headers").map_or_default(|b| {
        parse_dictionary(&b.content)
            .into_iter()
            .filter(|(_, _, enabled)| *enabled)
            .map(|(name, value, _)| Header::new(name, value))
            .collect()
    });
    let mut post_script =
        block(&blocks, "script:post-response").map_or_else(String::new, |b| b.content.clone());
    let vars_script = post_response_vars_script(&blocks);
    if !vars_script.is_empty() {
        if !post_script.is_empty() {
            post_script.push('\n');
        }
        post_script.push_str(&vars_script);
    }
    let mut request = ApiRequest {
        name,
        method,
        url,
        headers,
        query_params,
        auth: parse_auth(&blocks, dict_get(rows, "auth")),
        body: parse_body(&blocks, dict_get(rows, "body")),
        assertions: block(&blocks, "assert")
            .map_or_else(Vec::new, |b| parse_assertions(&b.content)),
        pre_request_script: block(&blocks, "script:pre-request")
            .map_or_else(String::new, |b| b.content.clone()),
        post_response_script: post_script,
        tests_script: block(&blocks, "tests").map_or_else(String::new, |b| b.content.clone()),
        folder: None,
        tags: dict_get(&meta, "tags").map_or_else(Vec::new, domain::tree::normalize_tags),
        docs: block(&blocks, "docs").map_or_else(String::new, |b| b.content.clone()),
        examples: Vec::new(),
        settings: parse_request_settings(&blocks),
        kind: match request_type.as_str() {
            "graphql" => RequestKind::GraphQl,
            "grpc" => RequestKind::Grpc,
            "ws" | "websocket" => RequestKind::WebSocket,
            _ => RequestKind::Http,
        },
        grpc: None,
    };
    if request.kind == RequestKind::Grpc {
        request.grpc = Some(domain::models::GrpcConfig {
            proto_path: dict_get(&special_rows, "proto_path")
                .unwrap_or_default()
                .to_string(),
            method: dict_get(&special_rows, "method")
                .unwrap_or_default()
                .to_string(),
            use_reflection: dict_get(&special_rows, "proto_path").is_none(),
        });
    }
    if matches!(request.body, RequestBody::GraphQl { .. }) {
        request.kind = RequestKind::GraphQl;
    }
    Ok(request)
}

/// Urutan tampil (`seq` di meta) untuk memilah file folder.
fn bru_seq(text: &str) -> u32 {
    let blocks = parse_bru_blocks(text);
    block(&blocks, "meta")
        .map(|b| parse_dictionary(&b.content))
        .and_then(|rows| dict_get(&rows, "seq").and_then(|seq| seq.parse().ok()))
        .unwrap_or(u32::MAX)
}

/// Satu file environment Bruno (`environments/<nama>.bru`).
#[must_use]
pub fn parse_bru_environment(text: &str, name: &str) -> Environment {
    let blocks = parse_bru_blocks(text);
    let mut env = Environment::new(name);
    if let Some(vars) = block(&blocks, "vars") {
        for (key, value, enabled) in parse_dictionary(&vars.content) {
            if enabled {
                env.variables.insert(key, value);
            }
        }
    }
    if let Some(secret) = block(&blocks, "vars:secret") {
        for line in secret.content.lines() {
            let name = line.trim().trim_end_matches(',');
            if !name.is_empty() {
                env.secrets.push(name.to_string());
                env.variables.entry(name.to_string()).or_default();
            }
        }
    }
    env
}

/// Apakah teks ini environment Bruno (blok `vars` tanpa method)?
#[must_use]
pub fn is_bru_environment(text: &str) -> bool {
    let blocks = parse_bru_blocks(text);
    block(&blocks, "vars").is_some()
        && !METHODS
            .iter()
            .any(|method| block(&blocks, method).is_some())
}

/// `collection.bru` / `folder.bru`: auth/vars/script/tests/assert
/// tingkat collection atau folder.
struct BruScope {
    auth: Auth,
    headers: Vec<Header>,
    docs: String,
    variables: Vec<Variable>,
    pre_request_script: String,
    post_response_script: String,
    tests_script: String,
    assertions: Vec<Assertion>,
}

fn parse_bru_scope(text: &str) -> BruScope {
    let blocks = parse_bru_blocks(text);
    // Jenis auth di collection.bru dinyatakan blok `auth { mode: x }`
    // atau langsung blok `auth:<jenis>`; dukung keduanya.
    let declared = block(&blocks, "auth")
        .map(|b| parse_dictionary(&b.content))
        .and_then(|rows| dict_get(&rows, "mode").map(str::to_string))
        .or_else(|| {
            blocks
                .iter()
                .find(|b| b.name.starts_with("auth:"))
                .map(|b| b.name["auth:".len()..].to_string())
        });
    BruScope {
        auth: parse_auth(&blocks, declared.as_deref()),
        headers: block(&blocks, "headers").map_or_default(|b| {
            parse_dictionary(&b.content)
                .into_iter()
                .filter(|(_, _, enabled)| *enabled)
                .map(|(name, value, _)| Header::new(name, value))
                .collect()
        }),
        docs: block(&blocks, "docs").map_or_else(String::new, |b| b.content.clone()),
        variables: block(&blocks, "vars:pre-request")
            .map_or_else(Vec::new, |b| variables_from(&parse_dictionary(&b.content))),
        pre_request_script: block(&blocks, "script:pre-request")
            .map_or_else(String::new, |b| b.content.clone()),
        post_response_script: block(&blocks, "script:post-response")
            .map_or_else(String::new, |b| b.content.clone()),
        tests_script: block(&blocks, "tests").map_or_else(String::new, |b| b.content.clone()),
        assertions: block(&blocks, "assert")
            .map_or_else(Vec::new, |b| parse_assertions(&b.content)),
    }
}

/// Folder yang tidak pernah berisi request Bruno: repo git,
/// dependensi, hasil build, folder tersembunyi.
fn skip_dir(path: &Path) -> bool {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .is_some_and(|name| {
            name.starts_with('.') || matches!(name.as_str(), "node_modules" | "target")
        })
}

/// Kumpulkan file `.bru` rekursif (folder bersarang berapa pun
/// dalam), ekstensi tidak peka huruf besar/kecil (`.BRU` dari
/// Windows tetap terbaca). Subfolder yang tidak terbaca jadi
/// peringatan, bukan menggagalkan seluruh import.
fn collect_bru_files(dir: &Path, out: &mut Vec<PathBuf>, warnings: &mut Vec<String>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            warnings.push(format!(
                "folder {} dilewati: gagal dibaca ({error})",
                dir.display()
            ));
            return;
        }
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            if !skip_dir(&path) {
                collect_bru_files(&path, out, warnings);
            }
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("bru"))
        {
            out.push(path);
        }
    }
}

/// Cari `bruno.json` di subfolder (maks 3 tingkat): pengguna
/// sering memilih folder induk proyek, bukan folder collection.
fn find_bruno_roots(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() && !skip_dir(&path) {
            if path.join("bruno.json").is_file() {
                out.push(path.clone());
            }
            find_bruno_roots(&path, depth + 1, out);
        }
    }
}

/// Import folder collection Bruno utuh: `bruno.json` (nama),
/// `collection.bru` (scope collection), `folder.bru` per folder,
/// file request `.bru` rekursif (folder bersarang ->
/// `request.folder`), `environments/*.bru` -> environment kita.
///
/// Tahan banting terhadap proyek Bruno nyata: memilih folder
/// induk proyek diteruskan ke subfolder ber-`bruno.json`, satu
/// file `.bru` rusak dilewati dengan peringatan (bukan
/// menggagalkan semua), ekstensi `.BRU` huruf besar terbaca,
/// BOM/CRLF Windows ditoleransi.
#[allow(clippy::too_many_lines)]
pub fn import_bruno_dir(dir: &Path) -> Result<ImportedCollection, String> {
    if !dir.is_dir() {
        return Err(format!(
            "folder {} tidak ditemukan atau bukan folder; pilih folder collection Bruno \
             (yang berisi bruno.json + file .bru), file bruno.json-nya, atau satu file .bru",
            dir.display()
        ));
    }
    // Folder induk proyek: tidak ada bruno.json di sini, cari di
    // subfolder. Satu kandidat -> pakai itu; banyak -> minta
    // pengguna memilih yang spesifik, jangan menebak.
    if !dir.join("bruno.json").is_file() {
        let mut roots = Vec::new();
        find_bruno_roots(dir, 1, &mut roots);
        match roots.len() {
            1 => {
                let root = roots.remove(0);
                let mut imported = import_bruno_dir(&root)?;
                imported.warnings.insert(
                    0,
                    format!(
                        "folder {} tidak berisi bruno.json; collection Bruno ditemukan \
                         di subfolder {} dan itu yang diimport",
                        dir.display(),
                        root.display()
                    ),
                );
                return Ok(imported);
            }
            n if n > 1 => {
                let list = roots
                    .iter()
                    .map(|root| root.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(format!(
                    "di folder {} ada {n} collection Bruno ({list}); \
                     pilih salah satu folder collection-nya langsung",
                    dir.display()
                ));
            }
            _ => {}
        }
    }
    let mut warnings = Vec::new();
    let mut name = dir.file_name().map_or_else(
        || "Import Bruno".to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    match std::fs::read(dir.join("bruno.json")) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
            match serde_json::from_str::<serde_json::Value>(text) {
                Ok(value) => {
                    if let Some(json_name) = value.get("name").and_then(serde_json::Value::as_str) {
                        if !json_name.trim().is_empty() {
                            name = json_name.to_string();
                        }
                    }
                }
                Err(error) => warnings.push(format!(
                    "bruno.json di {} tidak terbaca ({error}); nama collection \
                     memakai nama folder",
                    dir.display()
                )),
            }
        }
        Err(_) => warnings.push(format!(
            "tidak ada bruno.json di {}; folder diperlakukan sebagai collection Bruno \
             dari file .bru-nya saja",
            dir.display()
        )),
    }
    let mut collection = Collection {
        name,
        ..Collection::default()
    };
    if let Ok(bytes) = std::fs::read(dir.join("collection.bru")) {
        let scope = parse_bru_scope(&String::from_utf8_lossy(&bytes));
        collection.auth = scope.auth;
        collection.headers = scope.headers;
        collection.docs = scope.docs;
        collection.variables = scope.variables;
        collection.pre_request_script = scope.pre_request_script;
        collection.post_response_script = scope.post_response_script;
        collection.tests_script = scope.tests_script;
        collection.assertions = scope.assertions;
    }

    let mut files = Vec::new();
    collect_bru_files(dir, &mut files, &mut warnings);
    let found = files.len();
    let mut environments = Vec::new();
    let mut folders: BTreeMap<String, Folder> = BTreeMap::new();
    let mut requests: Vec<(String, u32, String, ApiRequest)> = Vec::new();
    for path in files {
        let relative = path.strip_prefix(dir).unwrap_or(&path).to_path_buf();
        let parts: Vec<String> = relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        let file_name = parts.last().cloned().unwrap_or_default();
        // Baca lossy: satu file non-UTF8 tidak boleh menggagalkan
        // seluruh folder.
        let text = match std::fs::read(&path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(error) => {
                warnings.push(format!(
                    "{} dilewati: gagal dibaca ({error})",
                    relative.display()
                ));
                continue;
            }
        };
        let folder_name = if parts.len() > 1 {
            parts[..parts.len() - 1].join("/")
        } else {
            String::new()
        };
        // Environment: file langsung di folder bernama
        // `environments`, di tingkat mana pun.
        if parts.len() >= 2 && parts[parts.len() - 2].eq_ignore_ascii_case("environments") {
            let env_name = Path::new(&file_name)
                .file_stem()
                .map_or_else(|| file_name.clone(), |s| s.to_string_lossy().into_owned());
            environments.push(parse_bru_environment(&text, &env_name));
            continue;
        }
        // `folder.bru`, dan `collection.bru` di subfolder,
        // adalah scope folder itu; `collection.bru` di akar
        // sudah diproses di atas.
        if file_name.eq_ignore_ascii_case("folder.bru")
            || file_name.eq_ignore_ascii_case("collection.bru")
        {
            if !folder_name.is_empty() {
                let scope = parse_bru_scope(&text);
                folders.insert(
                    folder_name.clone(),
                    Folder {
                        name: folder_name,
                        auth: scope.auth,
                        headers: scope.headers,
                        docs: scope.docs,
                        variables: scope.variables,
                        pre_request_script: scope.pre_request_script,
                        post_response_script: scope.post_response_script,
                        tests_script: scope.tests_script,
                        assertions: scope.assertions,
                    },
                );
            }
            continue;
        }
        let fallback = Path::new(&file_name)
            .file_stem()
            .map_or_else(|| file_name.clone(), |s| s.to_string_lossy().into_owned());
        let mut request = match parse_bru_request(&text, &fallback) {
            Ok(request) => request,
            Err(error) => {
                warnings.push(format!("{} dilewati: {error}", relative.display()));
                continue;
            }
        };
        if !folder_name.is_empty() {
            folders
                .entry(folder_name.clone())
                .or_insert_with(|| Folder {
                    name: folder_name.clone(),
                    ..Folder::default()
                });
            request.folder = Some(folder_name.clone());
        }
        requests.push((folder_name, bru_seq(&text), file_name, request));
    }
    if requests.is_empty() && environments.is_empty() {
        let skipped = if warnings.is_empty() {
            String::new()
        } else {
            format!(" Yang dilewati: {}.", warnings.join("; "))
        };
        return Err(format!(
            "tidak ada file request .bru yang bisa dibaca di folder {} \
             (sudah dicari rekursif termasuk semua subfolder; {found} file .bru \
             ditemukan).{skipped} Pastikan folder yang dipilih adalah folder \
             collection Bruno (berisi bruno.json + file .bru), bukan folder \
             induk proyeknya",
            dir.display()
        ));
    }
    requests.sort_by(|a, b| (&a.0, a.1, &a.2).cmp(&(&b.0, b.1, &b.2)));
    collection.requests = requests
        .into_iter()
        .map(|(_, _, _, request)| request)
        .collect();
    collection.folders = folders.into_values().collect();
    // Leluhur folder bersarang yang tidak punya folder.bru tetap
    // dibuat agar pohon GUI utuh.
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
    Ok(ImportedCollection {
        collection,
        environments,
        format: crate::ImportFormat::Bruno,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUEST: &str = r"meta {
  name: Daftar Produk
  type: http
  seq: 1
}

get {
  url: {{baseUrl}}/produk?page=1
  body: none
  auth: bearer
}

params:query {
  page: 1
  ~sort: nama
}

headers {
  Accept: application/json
  ~X-Debug: 1
}

auth:bearer {
  token: {{token}}
}

script:pre-request {
  bru.setVar('jejak', 'x');
}

tests {
  test('status 200', function() {
    expect(res.status).to.equal(200);
  });
}

assert {
  res.status: eq 200
  res.body.total: eq 42
  res.headers.content-type: contains json
}

docs {
  # Daftar produk
}
";

    #[test]
    fn parse_bru_request_lengkap() {
        let request = parse_bru_request(REQUEST, "fallback").expect("parse bru");
        assert_eq!(request.name, "Daftar Produk");
        assert_eq!(request.method, Method::Get);
        assert_eq!(request.url, "{{baseUrl}}/produk");
        assert_eq!(request.query_params.len(), 2);
        assert!(!request.query_params[1].enabled);
        assert_eq!(request.headers.len(), 1);
        assert_eq!(
            request.auth,
            Auth::Bearer {
                token: "{{token}}".to_string()
            }
        );
        assert!(request.pre_request_script.contains("bru.setVar"));
        assert!(request.tests_script.contains("expect(res.status)"));
        assert_eq!(request.assertions.len(), 3);
        assert!(matches!(
            request.assertions[1],
            Assertion::JsonPathEquals { .. }
        ));
    }

    #[test]
    fn parse_bru_body_dan_auth_varian() {
        let json = "meta {\n  name: Login\n  type: http\n}\n\npost {\n  url: {{baseUrl}}/login\n  body: json\n  auth: none\n}\n\nbody:json {\n  {\n    \"email\": \"a@b.id\"\n  }\n}\n";
        let request = parse_bru_request(json, "x").expect("json");
        match &request.body {
            RequestBody::Json(text) => assert!(text.contains("\"email\""), "{text}"),
            other => panic!("body salah: {other:?}"),
        }

        let form = "post {\n  url: https://a.b/form\n  body: form-urlencoded\n  auth: basic\n}\n\nbody:form-urlencoded {\n  email: a@b.id\n  ~kosong: x\n}\n\nauth:basic {\n  username: u\n  password: p\n}\n";
        let request = parse_bru_request(form, "x").expect("form");
        assert!(matches!(request.body, RequestBody::FormUrlEncoded(_)));
        assert!(matches!(request.auth, Auth::Basic { .. }));

        let multi = "post {\n  url: https://a.b/upload\n  body: multipart-form\n  auth: inherit\n}\n\nbody:multipart-form {\n  judul: halo\n  berkas: @file(/tmp/foto.png)\n}\n";
        let request = parse_bru_request(multi, "x").expect("multipart");
        match &request.body {
            RequestBody::Multipart(fields) => {
                assert_eq!(fields.len(), 2);
                assert!(matches!(
                    fields[1].value,
                    domain::models::FormValue::File { .. }
                ));
            }
            other => panic!("body salah: {other:?}"),
        }
        assert_eq!(request.auth, Auth::Inherit);

        let graphql = "post {\n  url: https://a.b/graphql\n  body: graphql\n  auth: apikey\n}\n\nbody:graphql {\n  { me { id } }\n}\n\nbody:graphql:vars {\n  {\"a\": 1}\n}\n\nauth:apikey {\n  key: X-Key\n  value: rahasia\n  placement: queryparams\n}\n\nvars:post-response {\n  token: res.body.data.token\n}\n";
        let request = parse_bru_request(graphql, "x").expect("graphql");
        assert_eq!(request.kind, RequestKind::GraphQl);
        assert!(matches!(request.body, RequestBody::GraphQl { .. }));
        assert!(matches!(
            request.auth,
            Auth::ApiKey {
                placement: ApiKeyPlacement::Query,
                ..
            }
        ));
        assert!(request
            .post_response_script
            .contains("bru.setVar(\"token\", res.body.data.token)"));
    }

    #[test]
    fn parse_bru_environment_dan_secret() {
        let text = "vars {\n  baseUrl: http://localhost:3000\n  ~mati: x\n}\n\nvars:secret [\n  token\n]\n";
        assert!(is_bru_environment(text));
        let env = parse_bru_environment(text, "lokal");
        assert_eq!(
            env.variables.get("baseUrl").map(String::as_str),
            Some("http://localhost:3000")
        );
        assert!(!env.variables.contains_key("mati"));
        assert_eq!(env.secrets, vec!["token".to_string()]);
    }

    #[test]
    fn import_folder_bruno_fixture() {
        let dir = std::env::temp_dir().join(format!("nyawit-bruno-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Produk")).expect("mkdir");
        std::fs::create_dir_all(dir.join("environments")).expect("mkdir env");
        std::fs::write(
            dir.join("bruno.json"),
            r#"{"version":"1","name":"API Toko Bruno","type":"collection"}"#,
        )
        .expect("bruno.json");
        std::fs::write(
            dir.join("collection.bru"),
            "auth {\n  mode: bearer\n}\n\nauth:bearer {\n  token: {{token}}\n}\n\nvars:pre-request {\n  baseUrl: https://api.contoh.id\n}\n",
        )
        .expect("collection.bru");
        std::fs::write(
            dir.join("Produk/folder.bru"),
            "meta {\n  name: Produk\n}\n\nscript:pre-request {\n  bru.setFolderVar('x', 1);\n}\n",
        )
        .expect("folder.bru");
        std::fs::write(dir.join("Produk/daftar.bru"), REQUEST).expect("request");
        std::fs::write(
            dir.join("environments/lokal.bru"),
            "vars {\n  baseUrl: http://localhost:3000\n}\n",
        )
        .expect("env");
        let imported = import_bruno_dir(&dir).expect("import bruno");
        assert_eq!(imported.collection.name, "API Toko Bruno");
        assert_eq!(imported.collection.requests.len(), 1);
        assert_eq!(
            imported.collection.requests[0].folder.as_deref(),
            Some("Produk")
        );
        assert_eq!(imported.collection.folders.len(), 1);
        assert!(imported.collection.folders[0]
            .pre_request_script
            .contains("setFolderVar"));
        assert!(matches!(imported.collection.auth, Auth::Bearer { .. }));
        assert_eq!(imported.environments.len(), 1);
        assert_eq!(imported.environments[0].name, "lokal");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn fixture_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nyawit-bruno-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir fixture");
        dir
    }

    #[test]
    fn import_bruno_nyata_bersarang_bom_huruf_besar_dan_file_rusak() {
        // Proyek Bruno nyata: folder bersarang dalam, ekstensi
        // .BRU huruf besar (Windows), BOM, CRLF, auth/vars/script,
        // satu file rusak dan satu draft kosong yang harus
        // dilewati dengan peringatan, bukan menggagalkan semua.
        let root = fixture_dir("nyata");
        let dir = root.join("proyek").join("collection");
        std::fs::create_dir_all(dir.join("Produk/Sub")).expect("mkdir nested");
        std::fs::create_dir_all(dir.join("environments")).expect("mkdir env");
        std::fs::create_dir_all(dir.join(".git")).expect("mkdir git");
        std::fs::write(
            dir.join("bruno.json"),
            "\u{feff}{\"version\":\"1\",\"name\":\"API Nyata\",\"type\":\"collection\"}",
        )
        .expect("bruno.json");
        std::fs::write(
            dir.join("Produk/Sub/detail.BRU"),
            "\u{feff}meta {\r\n  name: Detail\r\n  type: http\r\n  seq: 2\r\n}\r\n\r\nget {\r\n  url: {{baseUrl}}/produk/1\r\n  body: none\r\n  auth: inherit\r\n}\r\n",
        )
        .expect("detail");
        std::fs::write(dir.join("Produk/daftar.bru"), REQUEST).expect("daftar");
        std::fs::write(dir.join("rusak.bru"), "ini bukan file bru sama sekali {{{").expect("rusak");
        std::fs::write(dir.join("draft.bru"), "meta {\n  name: Draft\n}\n").expect("draft");
        std::fs::write(
            dir.join(".git/abaikan.bru"),
            "get {\n  url: https://x.y/\n}\n",
        )
        .expect("git bru");
        std::fs::write(
            dir.join("environments/produksi.bru"),
            "vars {\n  baseUrl: https://api.contoh.id\n}\n\nvars:secret [\n  token\n]\n",
        )
        .expect("env");

        // Memilih folder induk proyek harus diteruskan ke
        // subfolder collection-nya.
        let imported = import_bruno_dir(&root.join("proyek")).expect("import induk");
        assert_eq!(imported.collection.name, "API Nyata");
        assert_eq!(imported.collection.requests.len(), 2);
        assert!(imported
            .collection
            .requests
            .iter()
            .any(|r| r.folder.as_deref() == Some("Produk/Sub")));
        assert_eq!(imported.environments.len(), 1);
        assert_eq!(imported.environments[0].secrets, vec!["token".to_string()]);
        assert!(
            imported.warnings.iter().any(|w| w.contains("rusak.bru")),
            "{:?}",
            imported.warnings
        );
        assert!(
            imported.warnings.iter().any(|w| w.contains("draft.bru")),
            "{:?}",
            imported.warnings
        );

        // Memilih file bruno.json langsung juga harus bisa.
        let via_json = crate::import_path(&dir.join("bruno.json")).expect("via bruno.json");
        assert_eq!(via_json.collection.requests.len(), 2);

        // Satu file .bru tunggal tetap bisa.
        let single = crate::import_path(&dir.join("Produk/daftar.bru")).expect("satu file");
        assert_eq!(single.collection.requests.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn import_bruno_folder_kosong_error_menyebut_folder_yang_dicari() {
        let dir = fixture_dir("kosong");
        let error = import_bruno_dir(&dir).expect_err("harus gagal");
        assert!(error.contains("tidak ada file request .bru"), "{error}");
        assert!(error.contains(&dir.display().to_string()), "{error}");
        assert!(error.contains("rekursif"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
