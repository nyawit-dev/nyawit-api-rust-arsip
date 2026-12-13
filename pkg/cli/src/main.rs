//! cli: kirim request dan jalankan collection dari terminal.
//!
//! Contoh:
//!   cli send GET <https://httpbin.org/get>
//!   cli send POST <https://httpbin.org/post> --body '{"a":1}' --bearer TOKEN
//!   cli send GET <https://a.b/terproteksi> --digest user:pass
//!   cli send GET <https://a.b/data> --oauth2-grant `client_credentials` \
//!       --oauth2-token-url <https://idp/token> --oauth2-client-id id \
//!       --oauth2-client-secret rahasia
//!   cli send GET <https://a.b/> --proxy <http://proxy:8080> \
//!       --proxy-bypass localhost,*.internal --ca ca.pem \
//!       --client-cert a.b=klien.p12 --client-cert-pass rahasia
//!   cli run examples/collection.json --env examples/environment.json
//!   cli cookies list | cli cookies clear [domain]
//!   cli oauth2 authorize-url --auth-url <https://idp/authorize> --client-id id
//!   cli import postman.json --save
//!   cli export collection.json postman-out.json
//!   cli history

use std::process::ExitCode;

use domain::cookies::Cookie;
use domain::models::{
    ApiKeyPlacement, ApiRequest, Auth, ClientCert, Collection, Environment, FormField, Header,
    KeyValue, Method, OAuth2Grant, ProxyMode, RequestBody, Settings,
};
use domain::usecases;
use domain::Assertion;
use nyawit_core::{send_with_settings, Storage};

#[tokio::main]
async fn main() -> ExitCode {
    nyawit_core::logging::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args).await {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

async fn run(args: &[String]) -> Result<bool, String> {
    match args.first().map(String::as_str) {
        Some("send") => cmd_send(&args[1..]).await,
        Some("run") => cmd_run(&args[1..]).await,
        Some("history") => cmd_history(),
        Some("import") => cmd_import(&args[1..]),
        Some("export") => cmd_export(&args[1..]),
        Some("cookies") => cmd_cookies(&args[1..]),
        Some("oauth2") => cmd_oauth2(&args[1..]).await,
        _ => {
            print_help();
            Ok(false)
        }
    }
}

fn print_help() {
    println!(
        "cli — penguji API local-first\n\n\
         Perintah:\n  \
         send <METHOD> <URL> [opsi]\n  \
         run <collection.json> [--env environment.json] [opsi jaringan]\n  \
         import <postman.json> [--save]\n  \
         export <collection.json> [keluaran.json]\n  \
         cookies list|clear [domain]|add <domain> <nama=nilai> [path]|delete <domain> <nama> [path]\n  \
         oauth2 authorize-url|token [opsi oauth2]\n  \
         history\n\n\
         Opsi send:\n  \
         --header 'Nama: nilai'   --query kunci=nilai\n  \
         --body JSON              --raw TEKS [--content-type T]\n  \
         --form kunci=nilai       --multipart kunci=nilai|kunci=@file\n  \
         --graphql QUERY          --graphql-variables JSON\n  \
         --assert-status 200\n\n\
         Auth:\n  \
         --bearer TOKEN           --basic user:pass\n  \
         --api-key kunci=nilai    --api-key-query (letak di query)\n  \
         --digest user:pass       --ntlm user:pass [--ntlm-domain DOMAIN]\n  \
         --wsse user:pass\n  \
         --oauth1 consumer_key:consumer_secret:token:token_secret\n  \
         --aws access_key:secret_key:region:service[:session_token]\n  \
         --edgegrid client_token:client_secret:access_token\n  \
         --oauth2-grant client_credentials|password|authorization_code|implicit\n  \
         --oauth2-token-url URL   --oauth2-auth-url URL\n  \
         --oauth2-client-id ID    --oauth2-client-secret SECRET\n  \
         --oauth2-username U      --oauth2-password P\n  \
         --oauth2-scope SCOPE     --oauth2-redirect-uri URI\n  \
         --oauth2-access-token T  --oauth2-refresh-token T\n  \
         --oauth2-code CODE (tukar code dari browser)\n\n\
         Jaringan:\n  \
         --timeout DETIK          --no-redirect  --insecure\n  \
         --proxy URL              --proxy-bypass daftar,koma\n  \
         --no-proxy               --proxy-system\n  \
         --ca file-ca.pem\n  \
         --client-cert host=path.pem|.p12 [--client-cert-pass PASS]\n  \
         --disable-cookies"
    );
}

fn value_at(args: &[String], i: usize, flag: &str) -> Result<String, String> {
    args.get(i + 1)
        .cloned()
        .ok_or_else(|| format!("{flag} butuh nilai"))
}

/// Opsi jaringan bersama send/run/oauth2. Mengembalikan jumlah argumen
/// yang terpakai, atau `None` bila flag bukan opsi jaringan.
fn parse_network_flag(
    args: &[String],
    i: usize,
    settings: &mut Settings,
) -> Result<Option<usize>, String> {
    let flag = args[i].as_str();
    let consumed = match flag {
        "--timeout" => {
            settings.timeout_secs = value_at(args, i, flag)?
                .parse()
                .map_err(|_| "timeout harus angka detik")?;
            2
        }
        "--no-redirect" => {
            settings.follow_redirects = false;
            1
        }
        "--insecure" => {
            settings.verify_tls = false;
            1
        }
        "--proxy" => {
            settings.proxy_mode = ProxyMode::Manual;
            settings.proxy_url = value_at(args, i, flag)?;
            2
        }
        "--proxy-bypass" => {
            settings.proxy_bypass = value_at(args, i, flag)?;
            2
        }
        "--no-proxy" => {
            settings.proxy_mode = ProxyMode::Off;
            settings.proxy_url.clear();
            1
        }
        "--proxy-system" => {
            settings.proxy_mode = ProxyMode::System;
            1
        }
        "--ca" => {
            settings.custom_ca_path = value_at(args, i, flag)?;
            2
        }
        "--client-cert" => {
            let raw = value_at(args, i, flag)?;
            let (host, path) = raw.split_once('=').ok_or("format client-cert: host=path")?;
            settings.client_certs.push(ClientCert {
                host: host.to_string(),
                cert_path: path.to_string(),
                passphrase: String::new(),
            });
            2
        }
        "--client-cert-pass" => {
            let passphrase = value_at(args, i, flag)?;
            match settings.client_certs.last_mut() {
                Some(entry) => entry.passphrase = passphrase,
                None => return Err("--client-cert-pass harus sesudah --client-cert".into()),
            }
            2
        }
        "--disable-cookies" => {
            settings.cookies_enabled = false;
            1
        }
        _ => return Ok(None),
    };
    Ok(Some(consumed))
}

#[derive(Default)]
struct OAuth2Fields {
    touched: bool,
    grant: OAuth2Grant,
    token_url: String,
    auth_url: String,
    client_id: String,
    client_secret: String,
    username: String,
    password: String,
    scope: String,
    redirect_uri: String,
    access_token: String,
    refresh_token: String,
    authorization_code: String,
}

impl OAuth2Fields {
    fn parse_flag(&mut self, args: &[String], i: usize) -> Result<Option<usize>, String> {
        let flag = args[i].as_str();
        let target = match flag {
            "--oauth2-grant" | "--grant" => {
                self.grant = OAuth2Grant::from_label(&value_at(args, i, flag)?);
                self.touched = true;
                return Ok(Some(2));
            }
            "--oauth2-token-url" | "--token-url" => &mut self.token_url,
            "--oauth2-auth-url" | "--auth-url" => &mut self.auth_url,
            "--oauth2-client-id" | "--client-id" => &mut self.client_id,
            "--oauth2-client-secret" | "--client-secret" => &mut self.client_secret,
            "--oauth2-username" | "--username" => &mut self.username,
            "--oauth2-password" | "--password" => &mut self.password,
            "--oauth2-scope" | "--scope" => &mut self.scope,
            "--oauth2-redirect-uri" | "--redirect-uri" => &mut self.redirect_uri,
            "--oauth2-access-token" | "--access-token" => &mut self.access_token,
            "--oauth2-refresh-token" | "--refresh-token" => &mut self.refresh_token,
            "--oauth2-code" | "--code" => &mut self.authorization_code,
            _ => return Ok(None),
        };
        *target = value_at(args, i, flag)?;
        self.touched = true;
        Ok(Some(2))
    }

    fn into_auth(self) -> Auth {
        Auth::OAuth2 {
            grant: self.grant,
            token_url: self.token_url,
            auth_url: self.auth_url,
            client_id: self.client_id,
            client_secret: self.client_secret,
            username: self.username,
            password: self.password,
            scope: self.scope,
            redirect_uri: self.redirect_uri,
            access_token: self.access_token,
            refresh_token: self.refresh_token,
            authorization_code: self.authorization_code,
        }
    }
}

struct SendOptions {
    request: ApiRequest,
    settings: Settings,
}

#[allow(clippy::too_many_lines)]
fn parse_send(args: &[String]) -> Result<SendOptions, String> {
    let method = args
        .first()
        .ok_or("method wajib diisi")?
        .parse::<Method>()?;
    let url = args.get(1).ok_or("URL wajib diisi")?.clone();
    let mut request = ApiRequest::new("cli", method, url);
    let mut settings = Settings::default();
    let mut form_rows: Vec<KeyValue> = Vec::new();
    let mut multipart_fields: Vec<FormField> = Vec::new();
    let mut graphql_query: Option<String> = None;
    let mut graphql_variables = String::new();
    let mut raw_content_type = "text/plain".to_string();
    let mut api_key_query = false;
    let mut ntlm_domain = String::new();
    let mut oauth2 = OAuth2Fields::default();

    let mut i = 2;
    while i < args.len() {
        if let Some(consumed) = parse_network_flag(args, i, &mut settings)? {
            i += consumed;
            continue;
        }
        if let Some(consumed) = oauth2.parse_flag(args, i)? {
            i += consumed;
            continue;
        }
        let flag = args[i].as_str();
        let value = |i: usize| value_at(args, i, flag);
        match flag {
            "--header" => {
                let raw = value(i)?;
                let (name, v) = raw.split_once(':').ok_or("format header: 'Nama: nilai'")?;
                request.headers.push(Header::new(name.trim(), v.trim()));
                i += 2;
            }
            "--query" => {
                let raw = value(i)?;
                let (k, v) = raw.split_once('=').ok_or("format query: kunci=nilai")?;
                request.query_params.push(KeyValue::new(k, v));
                i += 2;
            }
            "--body" => {
                request.body = RequestBody::Json(value(i)?);
                i += 2;
            }
            "--raw" => {
                request.body = RequestBody::Raw {
                    content_type: raw_content_type.clone(),
                    text: value(i)?,
                };
                i += 2;
            }
            "--content-type" => {
                raw_content_type = value(i)?;
                if let RequestBody::Raw { content_type, .. } = &mut request.body {
                    content_type.clone_from(&raw_content_type);
                }
                i += 2;
            }
            "--form" => {
                let raw = value(i)?;
                let (k, v) = raw.split_once('=').ok_or("format form: kunci=nilai")?;
                form_rows.push(KeyValue::new(k, v));
                i += 2;
            }
            "--multipart" => {
                let raw = value(i)?;
                let (k, v) = raw.split_once('=').ok_or("format multipart: kunci=nilai")?;
                if let Some(path) = v.strip_prefix('@') {
                    multipart_fields.push(FormField::file(k, path));
                } else {
                    multipart_fields.push(FormField::text(k, v));
                }
                i += 2;
            }
            "--graphql" => {
                graphql_query = Some(value(i)?);
                i += 2;
            }
            "--graphql-variables" => {
                graphql_variables = value(i)?;
                i += 2;
            }
            "--bearer" => {
                request.auth = Auth::Bearer { token: value(i)? };
                i += 2;
            }
            "--basic" | "--digest" | "--wsse" | "--ntlm" => {
                let raw = value(i)?;
                let (username, password) = raw
                    .split_once(':')
                    .ok_or_else(|| format!("format {}: user:pass", &flag[2..]))?;
                request.auth = match flag {
                    "--basic" => Auth::Basic {
                        username: username.to_string(),
                        password: password.to_string(),
                    },
                    "--digest" => Auth::Digest {
                        username: username.to_string(),
                        password: password.to_string(),
                    },
                    "--wsse" => Auth::Wsse {
                        username: username.to_string(),
                        password: password.to_string(),
                    },
                    _ => Auth::Ntlm {
                        username: username.to_string(),
                        password: password.to_string(),
                        domain: ntlm_domain.clone(),
                    },
                };
                i += 2;
            }
            "--ntlm-domain" => {
                ntlm_domain = value(i)?;
                if let Auth::Ntlm { domain, .. } = &mut request.auth {
                    domain.clone_from(&ntlm_domain);
                }
                i += 2;
            }
            "--oauth1" => {
                let raw = value(i)?;
                let parts: Vec<&str> = raw.splitn(4, ':').collect();
                if parts.len() != 4 {
                    return Err(
                        "format oauth1: consumer_key:consumer_secret:token:token_secret".into(),
                    );
                }
                request.auth = Auth::OAuth1 {
                    consumer_key: parts[0].to_string(),
                    consumer_secret: parts[1].to_string(),
                    token: parts[2].to_string(),
                    token_secret: parts[3].to_string(),
                };
                i += 2;
            }
            "--aws" => {
                let raw = value(i)?;
                let parts: Vec<&str> = raw.splitn(5, ':').collect();
                if parts.len() < 4 {
                    return Err("format aws: access_key:secret_key:region:service[:session]".into());
                }
                request.auth = Auth::AwsSigV4 {
                    access_key: parts[0].to_string(),
                    secret_key: parts[1].to_string(),
                    region: parts[2].to_string(),
                    service: parts[3].to_string(),
                    session_token: parts.get(4).copied().unwrap_or_default().to_string(),
                };
                i += 2;
            }
            "--edgegrid" => {
                let raw = value(i)?;
                let parts: Vec<&str> = raw.splitn(3, ':').collect();
                if parts.len() != 3 {
                    return Err("format edgegrid: client_token:client_secret:access_token".into());
                }
                request.auth = Auth::EdgeGrid {
                    client_token: parts[0].to_string(),
                    client_secret: parts[1].to_string(),
                    access_token: parts[2].to_string(),
                };
                i += 2;
            }
            "--api-key" => {
                let raw = value(i)?;
                let (k, v) = raw.split_once('=').ok_or("format api-key: kunci=nilai")?;
                request.auth = Auth::ApiKey {
                    key: k.to_string(),
                    value: v.to_string(),
                    placement: if api_key_query {
                        ApiKeyPlacement::Query
                    } else {
                        ApiKeyPlacement::Header
                    },
                };
                i += 2;
            }
            "--api-key-query" => {
                api_key_query = true;
                if let Auth::ApiKey { placement, .. } = &mut request.auth {
                    *placement = ApiKeyPlacement::Query;
                }
                i += 1;
            }
            "--assert-status" => {
                let expected: u16 = value(i)?.parse().map_err(|_| "status harus angka")?;
                request.assertions.push(Assertion::Status { expected });
                i += 2;
            }
            other => return Err(format!("opsi tidak dikenal: {other}")),
        }
    }

    if oauth2.touched {
        request.auth = oauth2.into_auth();
    }
    if !form_rows.is_empty() {
        request.body = RequestBody::FormUrlEncoded(form_rows);
    }
    if !multipart_fields.is_empty() {
        request.body = RequestBody::Multipart(multipart_fields);
    }
    if let Some(query) = graphql_query {
        request.body = RequestBody::GraphQl {
            query,
            variables: graphql_variables,
        };
    }
    Ok(SendOptions { request, settings })
}

async fn cmd_send(args: &[String]) -> Result<bool, String> {
    let options = parse_send(args)?;
    execute(&options.request, &options.settings).await
}

async fn cmd_run(args: &[String]) -> Result<bool, String> {
    let path = args.first().ok_or("file collection wajib diisi")?;
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let collection: Collection = serde_json::from_str(&text).map_err(|e| e.to_string())?;

    let mut env = Environment::new("default");
    let mut settings = Settings::default();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--env" {
            let env_path = args.get(i + 1).ok_or("--env butuh file")?;
            let env_text = std::fs::read_to_string(env_path).map_err(|e| e.to_string())?;
            env = serde_json::from_str(&env_text).map_err(|e| e.to_string())?;
            i += 2;
        } else if let Some(consumed) = parse_network_flag(args, i, &mut settings)? {
            i += consumed;
        } else {
            return Err(format!("opsi tidak dikenal: {}", args[i]));
        }
    }

    println!(
        "Collection: {} ({} request, auth collection: {})",
        collection.name,
        collection.requests.len(),
        collection.auth.label()
    );
    let mut all_passed = true;
    for request in &collection.requests {
        let prepared = usecases::prepare_collection_request(request, &env, Some(&collection.auth));
        println!(
            "\n== {} {} {}",
            prepared.name, prepared.method, prepared.url
        );
        all_passed &= execute(&prepared, &settings).await?;
    }
    Ok(all_passed)
}

fn cmd_cookies(args: &[String]) -> Result<bool, String> {
    let storage = Storage::open_default().map_err(|e| e.to_string())?;
    let mut jar = storage.load_cookies().map_err(|e| e.to_string())?;
    match args.first().map(String::as_str) {
        Some("list") => {
            let filter = args.get(1);
            let mut shown = 0;
            for cookie in &jar.cookies {
                if filter.is_some_and(|domain| !cookie.domain.eq_ignore_ascii_case(domain)) {
                    continue;
                }
                println!(
                    "{}\t{}\t{}={}{}{}",
                    cookie.domain,
                    cookie.path,
                    cookie.name,
                    cookie.value,
                    if cookie.secure { "\tSecure" } else { "" },
                    if cookie.http_only { "\tHttpOnly" } else { "" }
                );
                shown += 1;
            }
            if shown == 0 {
                println!("(tidak ada cookie)");
            }
            Ok(true)
        }
        Some("clear") => {
            let removed = jar.clear(args.get(1).map(String::as_str));
            storage.save_cookies(&jar).map_err(|e| e.to_string())?;
            println!("{removed} cookie dihapus");
            Ok(true)
        }
        Some("add") => {
            let domain = args.get(1).ok_or("domain wajib diisi")?;
            let pair = args.get(2).ok_or("nama=nilai wajib diisi")?;
            let (name, value) = pair.split_once('=').ok_or("format: nama=nilai")?;
            let mut cookie = Cookie::new(name, value, domain.clone());
            if let Some(path) = args.get(3) {
                cookie.path.clone_from(path);
            }
            jar.upsert(cookie);
            storage.save_cookies(&jar).map_err(|e| e.to_string())?;
            println!("cookie {name} untuk {domain} tersimpan");
            Ok(true)
        }
        Some("delete") => {
            let domain = args.get(1).ok_or("domain wajib diisi")?;
            let name = args.get(2).ok_or("nama cookie wajib diisi")?;
            let path = args.get(3).map_or("/", String::as_str);
            let removed = jar.delete(domain, name, path);
            storage.save_cookies(&jar).map_err(|e| e.to_string())?;
            println!(
                "{}",
                if removed {
                    "cookie dihapus"
                } else {
                    "cookie tidak ditemukan"
                }
            );
            Ok(removed)
        }
        _ => {
            print_help();
            Ok(false)
        }
    }
}

async fn cmd_oauth2(args: &[String]) -> Result<bool, String> {
    let action = args.first().map_or_default(String::as_str);
    let mut oauth2 = OAuth2Fields::default();
    let mut settings = Settings::default();
    let mut i = 1;
    while i < args.len() {
        if let Some(consumed) = parse_network_flag(args, i, &mut settings)? {
            i += consumed;
        } else if let Some(consumed) = oauth2.parse_flag(args, i)? {
            i += consumed;
        } else {
            return Err(format!("opsi tidak dikenal: {}", args[i]));
        }
    }
    let auth = oauth2.into_auth();
    match action {
        "authorize-url" => {
            let url = domain::auth::oauth2_authorize_url(&auth, "nyawit")
                .ok_or("grant harus authorization_code/implicit dan --auth-url wajib diisi")?;
            println!("{url}");
            println!("Buka URL di browser, lalu tempel code/token lewat --oauth2-code / --oauth2-access-token saat send.");
            Ok(true)
        }
        "token" => {
            let storage = Storage::open_default().map_err(|e| e.to_string())?;
            let token =
                nyawit_core::oauth2::ensure_access_token(&auth, &settings, Some(&storage), true)
                    .await
                    .map_err(|e| e.to_string())?;
            match token {
                Some(token) => {
                    println!("access_token: {token}");
                    println!("tersimpan di token store lokal");
                    Ok(true)
                }
                None => Ok(false),
            }
        }
        _ => {
            print_help();
            Ok(false)
        }
    }
}

fn cmd_import(args: &[String]) -> Result<bool, String> {
    let path = args.first().ok_or("file Postman wajib diisi")?;
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let collection = domain::import_postman(&text)?;
    println!(
        "Import: {} ({} request, auth collection: {})",
        collection.name,
        collection.requests.len(),
        collection.auth.label()
    );
    for request in &collection.requests {
        println!("  {} {} {}", request.method, request.url, request.name);
    }
    if args.iter().any(|a| a == "--save") {
        let storage = Storage::open_default().map_err(|e| e.to_string())?;
        storage
            .save_collection(&collection)
            .map_err(|e| e.to_string())?;
        println!("Tersimpan ke storage lokal.");
    }
    Ok(true)
}

fn cmd_export(args: &[String]) -> Result<bool, String> {
    let path = args.first().ok_or("file collection wajib diisi")?;
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let collection: Collection = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let exported = domain::export_postman(&collection);
    match args.get(1) {
        Some(out) => {
            std::fs::write(out, exported).map_err(|e| e.to_string())?;
            println!("Export Postman ditulis ke {out}");
        }
        None => println!("{exported}"),
    }
    Ok(true)
}

fn cmd_history() -> Result<bool, String> {
    let storage = Storage::open_default().map_err(|e| e.to_string())?;
    let history = storage.load_history().map_err(|e| e.to_string())?;
    if history.is_empty() {
        println!("riwayat kosong");
    }
    for entry in history.iter().rev().take(20) {
        println!(
            "{}  {} {}  -> {} ({} ms)",
            entry.at, entry.request.method, entry.request.url, entry.status, entry.duration_ms
        );
    }
    Ok(true)
}

async fn execute(request: &ApiRequest, settings: &Settings) -> Result<bool, String> {
    let response = send_with_settings(request, settings)
        .await
        .map_err(|e| e.to_string())?;
    println!(
        "{} {} -> {} ({} ms, {} byte)",
        request.method, request.url, response.status, response.duration_ms, response.size_bytes
    );
    for header in &response.headers {
        println!("  {}: {}", header.name, header.value);
    }
    println!("{}", response.pretty_body());

    if let Ok(storage) = Storage::open_default() {
        let _ = storage.append_history(usecases::record_history(
            nyawit_core::now_timestamp(),
            request.clone(),
            &response,
        ));
    }

    let results = usecases::evaluate(request, &response);
    let mut passed = true;
    for result in &results {
        println!(
            "  [{}] {} ({})",
            if result.passed { "LULUS" } else { "GAGAL" },
            result.description,
            result.detail
        );
        passed &= result.passed;
    }
    Ok(passed)
}
