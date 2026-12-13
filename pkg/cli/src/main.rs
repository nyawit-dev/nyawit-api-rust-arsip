//! cli: kirim request dan jalankan collection dari terminal.
//!
//! Contoh:
//!   cli send GET <https://httpbin.org/get>
//!   cli send POST <https://httpbin.org/post> --body '{"a":1}' --bearer TOKEN
//!   cli send POST <https://a.b/login> --form email=a@b.id --form password=x
//!   cli send POST <https://a.b/upload> --multipart nama=sawit --multipart berkas=@foto.png
//!   cli send POST <https://a.b/graphql> --graphql '{ me { id } }'
//!   cli run examples/collection.json --env examples/environment.json
//!   cli import postman.json --save
//!   cli export collection.json postman-out.json
//!   cli history

use std::process::ExitCode;

use domain::models::{
    ApiKeyPlacement, ApiRequest, Auth, Collection, Environment, FormField, Header, KeyValue,
    Method, RequestBody, Settings,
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
         run <collection.json> [--env environment.json]\n  \
         import <postman.json> [--save]\n  \
         export <collection.json> [keluaran.json]\n  \
         history\n\n\
         Opsi send:\n  \
         --header 'Nama: nilai'   --query kunci=nilai\n  \
         --body JSON              --raw TEKS [--content-type T]\n  \
         --form kunci=nilai       --multipart kunci=nilai|kunci=@file\n  \
         --graphql QUERY          --graphql-variables JSON\n  \
         --bearer TOKEN           --basic user:pass\n  \
         --api-key kunci=nilai    --api-key-query (letak di query)\n  \
         --timeout DETIK          --no-redirect  --insecure\n  \
         --assert-status 200"
    );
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

    let mut i = 2;
    while i < args.len() {
        let value = |i: usize, flag: &str| -> Result<String, String> {
            args.get(i + 1)
                .cloned()
                .ok_or_else(|| format!("{flag} butuh nilai"))
        };
        match args[i].as_str() {
            "--header" => {
                let raw = value(i, "--header")?;
                let (name, v) = raw.split_once(':').ok_or("format header: 'Nama: nilai'")?;
                request.headers.push(Header::new(name.trim(), v.trim()));
                i += 2;
            }
            "--query" => {
                let raw = value(i, "--query")?;
                let (k, v) = raw.split_once('=').ok_or("format query: kunci=nilai")?;
                request.query_params.push(KeyValue::new(k, v));
                i += 2;
            }
            "--body" => {
                request.body = RequestBody::Json(value(i, "--body")?);
                i += 2;
            }
            "--raw" => {
                request.body = RequestBody::Raw {
                    content_type: raw_content_type.clone(),
                    text: value(i, "--raw")?,
                };
                i += 2;
            }
            "--content-type" => {
                raw_content_type = value(i, "--content-type")?;
                if let RequestBody::Raw { content_type, .. } = &mut request.body {
                    content_type.clone_from(&raw_content_type);
                }
                i += 2;
            }
            "--form" => {
                let raw = value(i, "--form")?;
                let (k, v) = raw.split_once('=').ok_or("format form: kunci=nilai")?;
                form_rows.push(KeyValue::new(k, v));
                i += 2;
            }
            "--multipart" => {
                let raw = value(i, "--multipart")?;
                let (k, v) = raw.split_once('=').ok_or("format multipart: kunci=nilai")?;
                if let Some(path) = v.strip_prefix('@') {
                    multipart_fields.push(FormField::file(k, path));
                } else {
                    multipart_fields.push(FormField::text(k, v));
                }
                i += 2;
            }
            "--graphql" => {
                graphql_query = Some(value(i, "--graphql")?);
                i += 2;
            }
            "--graphql-variables" => {
                graphql_variables = value(i, "--graphql-variables")?;
                i += 2;
            }
            "--bearer" => {
                request.auth = Auth::Bearer {
                    token: value(i, "--bearer")?,
                };
                i += 2;
            }
            "--basic" => {
                let raw = value(i, "--basic")?;
                let (username, password) = raw.split_once(':').ok_or("format basic: user:pass")?;
                request.auth = Auth::Basic {
                    username: username.to_string(),
                    password: password.to_string(),
                };
                i += 2;
            }
            "--api-key" => {
                let raw = value(i, "--api-key")?;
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
            "--timeout" => {
                settings.timeout_secs = value(i, "--timeout")?
                    .parse()
                    .map_err(|_| "timeout harus angka detik")?;
                i += 2;
            }
            "--no-redirect" => {
                settings.follow_redirects = false;
                i += 1;
            }
            "--insecure" => {
                settings.verify_tls = false;
                i += 1;
            }
            "--assert-status" => {
                let expected: u16 = value(i, "--assert-status")?
                    .parse()
                    .map_err(|_| "status harus angka")?;
                request.assertions.push(Assertion::Status { expected });
                i += 2;
            }
            other => return Err(format!("opsi tidak dikenal: {other}")),
        }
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
    if let Some(pos) = args.iter().position(|a| a == "--env") {
        let env_path = args.get(pos + 1).ok_or("--env butuh file")?;
        let env_text = std::fs::read_to_string(env_path).map_err(|e| e.to_string())?;
        env = serde_json::from_str(&env_text).map_err(|e| e.to_string())?;
    }

    println!(
        "Collection: {} ({} request)",
        collection.name,
        collection.requests.len()
    );
    let settings = Settings::default();
    let mut all_passed = true;
    for request in &collection.requests {
        let prepared = usecases::prepare_request(request, &env);
        println!(
            "\n== {} {} {}",
            prepared.name, prepared.method, prepared.url
        );
        all_passed &= execute(&prepared, &settings).await?;
    }
    Ok(all_passed)
}

fn cmd_import(args: &[String]) -> Result<bool, String> {
    let path = args.first().ok_or("file Postman wajib diisi")?;
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let collection = domain::import_postman(&text)?;
    println!(
        "Import: {} ({} request)",
        collection.name,
        collection.requests.len()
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
