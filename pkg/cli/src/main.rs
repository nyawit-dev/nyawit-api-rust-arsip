//! cli: kirim request dan jalankan collection dari terminal.
//!
//! Contoh:
//!   cli send GET <https://httpbin.org/get>
//!   cli send POST <https://httpbin.org/post> --body '{"a":1}' --assert-status 200
//!   cli run examples/collection.json
//!   cli history
//!
//! Pelajaran: parsing argumen manual, `ExitCode` untuk CI,
//! dan menjalankan kode async dengan `#[tokio::main]`.

use std::process::ExitCode;

use domain::models::{ApiRequest, Collection, Environment, Header, Method};
use domain::usecases;
use domain::Assertion;
use nyawit_core::{send, Storage};

#[tokio::main]
async fn main() -> ExitCode {
    nyawit_core::logging::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = run(&args).await;
    match result {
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
         send <METHOD> <URL> [--header 'Nama: nilai'] [--body JSON] [--assert-status 200]\n  \
         run <collection.json> [--env environment.json]\n  \
         history"
    );
}

async fn cmd_send(args: &[String]) -> Result<bool, String> {
    let method = args
        .first()
        .ok_or("method wajib diisi")?
        .parse::<Method>()
        .map_err(|e| e.clone())?;
    let url = args.get(1).ok_or("URL wajib diisi")?.clone();

    let mut request = ApiRequest::new("cli", method, url);
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--header" => {
                let raw = args.get(i + 1).ok_or("--header butuh nilai")?;
                let (name, value) = raw.split_once(':').ok_or("format header: 'Nama: nilai'")?;
                request.headers.push(Header::new(name.trim(), value.trim()));
                i += 2;
            }
            "--body" => {
                request.body = Some(args.get(i + 1).ok_or("--body butuh nilai")?.clone());
                if !request
                    .headers
                    .iter()
                    .any(|h| h.name.eq_ignore_ascii_case("content-type"))
                {
                    request
                        .headers
                        .push(Header::new("Content-Type", "application/json"));
                }
                i += 2;
            }
            "--assert-status" => {
                let expected: u16 = args
                    .get(i + 1)
                    .ok_or("--assert-status butuh nilai")?
                    .parse()
                    .map_err(|_| "status harus angka")?;
                request.assertions.push(Assertion::Status { expected });
                i += 2;
            }
            other => return Err(format!("opsi tidak dikenal: {other}")),
        }
    }

    execute(&request).await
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
    let mut all_passed = true;
    for request in &collection.requests {
        let prepared = usecases::prepare_request(request, &env);
        println!(
            "\n== {} {} {}",
            prepared.name, prepared.method, prepared.url
        );
        all_passed &= execute(&prepared).await?;
    }
    Ok(all_passed)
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

async fn execute(request: &ApiRequest) -> Result<bool, String> {
    let response = send(request).await.map_err(|e| e.to_string())?;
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
