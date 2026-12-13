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
//!   cli run examples/collection.nyawit.yaml --env examples/environment.nyawit-env.yaml
//!   cli cookies list | cli cookies clear [domain]
//!   cli oauth2 authorize-url --auth-url <https://idp/authorize> --client-id id
//!   cli import postman.json --save
//!   cli import folder-bruno/ --save
//!   cli import --curl "curl <https://a.b/produk>" --save
//!   cli export collection.nyawit.yaml --format postman|yaml|openapi [keluaran]
//!   cli codegen curl|httpie|js|python|go|rust collection.nyawit.yaml [--request nama]
//!   cli history
//!   cli ws <ws://localhost:9000/echo> --send halo --header 'X-App: nyawit'
//!   cli sse <https://a.b/events> --max-events 5
//!   cli graphql <https://a.b/graphql> --introspect
//!   cli grpc --proto echo.proto --method pkg.Echo/Echo \
//!       --data '{"message":"halo"}' <http://localhost:50051>
//!   cli send POST <https://a.b/soap> --soap '<Envelope>...</Envelope>' \
//!       --soap-action urn:Echo
//!   cli run examples/scripting-collection.json --env examples/environment.json
//!   cli send GET <https://a.b/data> --tests-script "test('ok', () => expect(res.status).to.equal(200))"

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::BufRead;
use std::process::ExitCode;
use std::rc::Rc;

use domain::contract::{GrpcTransport, WebSocketTransport};
use domain::cookies::Cookie;
use domain::models::{
    ApiKeyPlacement, ApiRequest, Auth, ClientCert, Environment, FormField, Header, KeyValue,
    Method, OAuth2Grant, ProxyMode, RequestBody, Settings,
};
use domain::scripting::{PromptFn, ScriptMode, Variable};
use domain::usecase::{CookieCommand, CookieOutcome};
use domain::Assertion;
use migration::{CodegenTarget, ExportCollectionUseCase, ExportFormat, ImportFormat};
use nyawit_core::{
    ScriptedResult, ScriptedRunner, TonicGrpcTransport, TungsteniteWebSocketTransport,
};

mod di;

use di::AppContainer;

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
    // `--workspace <nama>` boleh di mana saja; diteruskan ke
    // composition root lewat env proses ini.
    let mut filtered: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--workspace" {
            let name = value_at(args, i, "--workspace")?;
            std::env::set_var("NYAWIT_WORKSPACE", name);
            i += 2;
        } else if let Some(name) = args[i].strip_prefix("--workspace=") {
            std::env::set_var("NYAWIT_WORKSPACE", name);
            i += 1;
        } else {
            filtered.push(args[i].clone());
            i += 1;
        }
    }
    let args = &filtered[..];
    match args.first().map(String::as_str) {
        Some("send") => cmd_send(&args[1..]),
        Some("run") => cmd_run(&args[1..]),
        Some("history") => cmd_history(),
        Some("import") => cmd_import(&args[1..]),
        Some("export") => cmd_export(&args[1..]),
        Some("codegen") => cmd_codegen(&args[1..]),
        Some("cookies") => cmd_cookies(&args[1..]),
        Some("oauth2") => cmd_oauth2(&args[1..]).await,
        Some("ws") => cmd_ws(&args[1..]).await,
        Some("sse") => cmd_sse(&args[1..]).await,
        Some("graphql") => cmd_graphql(&args[1..]).await,
        Some("grpc") => cmd_grpc(&args[1..]).await,
        Some("mock") => cmd_mock(&args[1..]),
        Some("docs") => cmd_docs(&args[1..]),
        Some("workspace") => cmd_workspace(&args[1..]),
        Some("git") => cmd_git(&args[1..]),
        Some("ai") => cmd_ai(&args[1..]),
        Some("openapi") => cmd_openapi(&args[1..]),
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
         run <collection.nyawit.yaml> [--env env.yaml] [--tags a,b] [--exclude-tags c] [--folder path] [--only nama1,nama2] [--bail] [--delay MS] [--tests-only] [--data data.csv|data.json] [--reporter json|junit|html [--reporter-output file]] [opsi jaringan]\n  \
         import <file|folder-bruno> [--format postman|bruno|openapi|insomnia|wsdl|yaml|curl|opencollection|zip] [--save]\n  \
         import --curl 'curl https://...' [--save]\n  \
         export <collection> [--format postman|yaml|openapi|opencollection|html|zip] [keluaran]\n  \
         mock serve <collection.yaml|openapi.yaml> [--port 4010] [--host 127.0.0.1] [--from-openapi]\n  \
         docs generate <collection> [keluaran.html]\n  \
         codegen curl|httpie|js|python|go|rust <collection> [--request nama]\n  \
         codegen <target> --curl 'curl https://...'\n  \
         cookies list|clear [domain]|add <domain> <nama=nilai> [path]|delete <domain> <nama> [path]\n  \
         oauth2 authorize-url|token [opsi oauth2]\n  \
         ws <ws://URL> [--send PESAN]... [--header 'Nama: nilai'] [--expect N] [--timeout DETIK]\n  \
         sse <URL> [--max-events N] [--header 'Nama: nilai']\n  \
         graphql <URL> [--introspect] [--search TEKS] [--query QUERY] [--variables JSON]\n  \
         grpc [--proto file.proto | --reflection] [--method pkg.Service/Method] [--data JSON]... [--metadata kunci=nilai] [--list] <URL>\n  \
         history\n  \
         workspace list|create <nama>|switch <nama>|overview [nama]|docs [nama] -- <md>|move-collection <collection> <dari> <ke>|remove <nama>\n  \
         git status|stage [file...]|unstage|commit <pesan>|branch|switch <b>|create-branch <b>|pull|push|stash [pop|list]|log [n]|diff [--staged] [file]|conflicts|clone <url> [folder]|init [--dir folder]\n  \
         ai test|chat <tanya>|generate-script <prompt>|explain <script|@file>|fix <script|@file>|models [awalan] [--endpoint URL] [--model M] [--api-key K]\n  \
         openapi spec <file|url> | openapi check <collection> [--source S] | openapi sync <collection> [--source S] [--out file]\n\n\
         Opsi global: --workspace <nama> (collection/environment workspace itu; bawaan workspace aktif)\n\n\
         Opsi send:\n  \
         --header 'Nama: nilai'   --query kunci=nilai\n  \
         --body JSON              --raw TEKS [--content-type T]\n  \
         --form kunci=nilai       --multipart kunci=nilai|kunci=@file\n  \
         --graphql QUERY          --graphql-variables JSON\n  \
         --xml TEKS               --soap ENVELOPE [--soap-action ACTION]\n  \
         --sparql QUERY           --binary path-file [--content-type T]\n  \
         --tags a,b  --docs TEKS  --max-redirects N  --follow-auth-redirect  --no-url-encoding\n  \
         --assert-status 200      --assert 'status == 200' (no-code, bisa diulang)\n  \
         --env environment.nyawit-env.yaml   --var kunci=nilai (runtime)  --global-var kunci=nilai\n  \
         --prompt kunci=nilai     (prompt variable {{?kunci}}; tanpa ini ditanya di stdin)\n  \
         --pre-script JS|@file    --post-script JS|@file  --tests-script JS|@file\n  \
         --script-mode safe|developer  --script-timeout DETIK\n\n\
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
        "--proxy-pac" => {
            settings.proxy_mode = ProxyMode::Pac;
            settings.proxy_pac_url = value_at(args, i, flag)?;
            2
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
        "--script-mode" => {
            let raw = value_at(args, i, flag)?;
            settings.script_mode =
                ScriptMode::from_label(&raw).ok_or("--script-mode harus safe atau developer")?;
            2
        }
        "--script-timeout" => {
            settings.script_timeout_secs = value_at(args, i, flag)?
                .parse()
                .map_err(|_| "script-timeout harus angka detik")?;
            2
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
    env: Environment,
    runtime_vars: Vec<(String, String)>,
    prompt_vars: BTreeMap<String, String>,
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
    let mut xml_body: Option<String> = None;
    let mut soap_body: Option<String> = None;
    let mut soap_action = String::new();
    let mut graphql_variables = String::new();
    let mut raw_content_type = "text/plain".to_string();
    let mut env = Environment::new("default");
    let mut runtime_vars: Vec<(String, String)> = Vec::new();
    let mut prompt_vars: BTreeMap<String, String> = BTreeMap::new();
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
                match &mut request.body {
                    RequestBody::Raw { content_type, .. }
                    | RequestBody::Binary { content_type, .. } => {
                        content_type.clone_from(&raw_content_type);
                    }
                    _ => {}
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
            "--xml" => {
                xml_body = Some(value(i)?);
                i += 2;
            }
            "--soap" => {
                soap_body = Some(value(i)?);
                i += 2;
            }
            "--soap-action" => {
                soap_action = value(i)?;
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
            "--sparql" => {
                request.body = RequestBody::Sparql(value(i)?);
                i += 2;
            }
            "--binary" => {
                request.body = RequestBody::Binary {
                    path: value(i)?,
                    content_type: raw_content_type.clone(),
                };
                i += 2;
            }
            "--tags" => {
                request.tags = domain::tree::normalize_tags(&value(i)?);
                i += 2;
            }
            "--docs" => {
                request.docs = value(i)?;
                i += 2;
            }
            "--max-redirects" => {
                request.settings.max_redirects =
                    Some(value(i)?.parse().map_err(|_| "max-redirects harus angka")?);
                i += 2;
            }
            "--follow-auth-redirect" => {
                request.settings.follow_auth_redirect = true;
                i += 1;
            }
            "--no-url-encoding" => {
                request.settings.url_encoding = false;
                i += 1;
            }
            "--assert-status" => {
                let expected: u16 = value(i)?.parse().map_err(|_| "status harus angka")?;
                request.assertions.push(Assertion::Status { expected });
                i += 2;
            }
            "--assert" => {
                request
                    .assertions
                    .extend(domain::assertions_from_lines(&value(i)?));
                i += 2;
            }
            "--env" => {
                let env_path = value(i)?;
                let env_text = std::fs::read_to_string(&env_path).map_err(|e| e.to_string())?;
                env = migration::load_environment_text(&env_text, Some(&env_path))?;
                i += 2;
            }
            "--var" | "--prompt" => {
                let raw = value(i)?;
                let (key, val) = raw
                    .split_once('=')
                    .ok_or_else(|| format!("format {}: kunci=nilai", &flag[2..]))?;
                if flag == "--var" {
                    runtime_vars.push((key.to_string(), val.to_string()));
                } else {
                    prompt_vars.insert(key.to_string(), val.to_string());
                }
                i += 2;
            }
            "--global-var" => {
                let raw = value(i)?;
                let (key, val) = raw
                    .split_once('=')
                    .ok_or("format global-var: kunci=nilai")?;
                let (secret, key) = match key.strip_prefix('!') {
                    Some(stripped) => (true, stripped),
                    None => (false, key),
                };
                settings.global_variables.push(Variable {
                    name: key.to_string(),
                    value: val.to_string(),
                    secret,
                    enabled: true,
                });
                i += 2;
            }
            "--pre-script" | "--post-script" | "--tests-script" => {
                let script = read_script_value(&value(i)?)?;
                match flag {
                    "--pre-script" => request.pre_request_script = script,
                    "--post-script" => request.post_response_script = script,
                    _ => request.tests_script = script,
                }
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
    if let Some(xml) = xml_body {
        request.body = if soap_action.is_empty() {
            RequestBody::Xml(xml)
        } else {
            RequestBody::Soap {
                action: soap_action.clone(),
                envelope: xml,
            }
        };
    }
    if let Some(envelope) = soap_body {
        request.body = RequestBody::Soap {
            action: soap_action,
            envelope,
        };
    }
    Ok(SendOptions {
        request,
        settings,
        env,
        runtime_vars,
        prompt_vars,
    })
}

/// Nilai script CLI: teks JS langsung, atau `@file.js`.
fn read_script_value(raw: &str) -> Result<String, String> {
    match raw.strip_prefix('@') {
        Some(path) => std::fs::read_to_string(path).map_err(|e| e.to_string()),
        None => Ok(raw.to_string()),
    }
}

/// Prompt variable: dari `--prompt` bila ada, selain itu tanya di
/// stdin (sekali per nama, di-cache).
fn prompt_fn(provided: BTreeMap<String, String>) -> PromptFn {
    let cache: Rc<RefCell<BTreeMap<String, Option<String>>>> =
        Rc::new(RefCell::new(BTreeMap::new()));
    Rc::new(move |name: &str| {
        if let Some(value) = provided.get(name) {
            return Some(value.clone());
        }
        if let Some(cached) = cache.borrow().get(name) {
            return cached.clone();
        }
        eprint!("Nilai prompt variable '{name}': ");
        let mut line = String::new();
        let value = match std::io::stdin().lock().read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                let trimmed = line.trim().to_string();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed)
                }
            }
        };
        cache.borrow_mut().insert(name.to_string(), value.clone());
        value
    })
}

fn cmd_send(args: &[String]) -> Result<bool, String> {
    let options = parse_send(args)?;
    Ok(execute(&options))
}

#[allow(clippy::too_many_lines)]
fn cmd_run(args: &[String]) -> Result<bool, String> {
    let path = args.first().ok_or("file collection wajib diisi")?;
    let collection = load_collection_file(path)?;

    let mut env = Environment::new("default");
    let mut settings = Settings::default();
    let mut runtime_vars: Vec<(String, String)> = Vec::new();
    let mut prompt_vars: BTreeMap<String, String> = BTreeMap::new();
    let mut config = domain::RunnerConfig {
        collection_name: collection.name.clone(),
        ..domain::RunnerConfig::default()
    };
    let mut reporter: Option<String> = None;
    let mut reporter_output: Option<String> = None;
    let mut data_path: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        let flag = args[i].as_str();
        match flag {
            "--env" => {
                let env_path = value_at(args, i, flag)?;
                let env_text = std::fs::read_to_string(&env_path).map_err(|e| e.to_string())?;
                env = migration::load_environment_text(&env_text, Some(&env_path))?;
                i += 2;
            }
            "--var" | "--prompt" | "--global-var" => {
                let raw = value_at(args, i, flag)?;
                let (key, val) = raw
                    .split_once('=')
                    .ok_or_else(|| format!("format {}: kunci=nilai", &flag[2..]))?;
                match flag {
                    "--var" => runtime_vars.push((key.to_string(), val.to_string())),
                    "--prompt" => {
                        prompt_vars.insert(key.to_string(), val.to_string());
                    }
                    _ => {
                        let (secret, key) = match key.strip_prefix('!') {
                            Some(stripped) => (true, stripped),
                            None => (false, key),
                        };
                        settings.global_variables.push(Variable {
                            name: key.to_string(),
                            value: val.to_string(),
                            secret,
                            enabled: true,
                        });
                    }
                }
                i += 2;
            }
            "--tags" => {
                config.include_tags = domain::tree::normalize_tags(&value_at(args, i, flag)?);
                i += 2;
            }
            "--exclude-tags" => {
                config.exclude_tags = domain::tree::normalize_tags(&value_at(args, i, flag)?);
                i += 2;
            }
            "--only" => {
                config.selected = value_at(args, i, flag)?
                    .split(',')
                    .map(|name| name.trim().to_string())
                    .filter(|name| !name.is_empty())
                    .collect();
                i += 2;
            }
            "--folder" => {
                config.folder = value_at(args, i, flag)?;
                i += 2;
            }
            "--delay" => {
                config.delay_ms = value_at(args, i, flag)?
                    .parse()
                    .map_err(|_| "delay harus angka milidetik")?;
                i += 2;
            }
            "--bail" => {
                config.bail = true;
                i += 1;
            }
            "--tests-only" => {
                config.tests_only = true;
                i += 1;
            }
            "--data" => {
                data_path = Some(value_at(args, i, flag)?);
                config
                    .data_file
                    .clone_from(data_path.as_ref().expect("baru diisi"));
                i += 2;
            }
            "--reporter" => {
                let kind = value_at(args, i, flag)?.to_ascii_lowercase();
                if !matches!(kind.as_str(), "json" | "junit" | "html") {
                    return Err("--reporter harus json, junit, atau html".to_string());
                }
                reporter = Some(kind);
                i += 2;
            }
            "--reporter-output" => {
                reporter_output = Some(value_at(args, i, flag)?);
                i += 2;
            }
            _ => {
                if let Some(consumed) = parse_network_flag(args, i, &mut settings)? {
                    i += consumed;
                } else {
                    return Err(format!("opsi tidak dikenal: {flag}"));
                }
            }
        }
    }

    let data_rows = match &data_path {
        Some(data_path) => {
            let text = std::fs::read_to_string(data_path).map_err(|e| e.to_string())?;
            let json = data_path.to_ascii_lowercase().ends_with(".json");
            domain::parse_data_file(&text, json)?
        }
        None => Vec::new(),
    };
    let plan = domain::plan_runs(&collection, &config, &data_rows);
    // Reporter ke stdout menggantikan cetakan detail agar output
    // bisa dipipe ke file/CI; ringkasan tetap ke stderr.
    let quiet = reporter.is_some() && reporter_output.is_none();
    if !quiet {
        println!(
            "Collection: {} ({} langkah dari {} request, auth collection: {}, script mode: {})",
            collection.name,
            plan.len(),
            collection.requests.len(),
            collection.auth.label(),
            settings.script_mode.label()
        );
    }
    // Composition root CLI (di.rs): ScriptedRunner menjalankan
    // script pre/post/tests + assertion; exit code non-nol bila
    // ada test/assertion gagal atau error script.
    let container = AppContainer::new().ok();
    let runner = container
        .as_ref()
        .map_or_else(ScriptedRunner::default, |c| c.scripted_runner.clone());
    let manage_history = container.as_ref().map(|c| c.manage_history.clone());
    let cwd = std::path::Path::new(path)
        .parent()
        .map_or_default(|parent| parent.display().to_string());
    // Proxy/certs/CA khusus collection + variabel workspace.
    let settings = collection.effective_settings(&settings);
    let workspace_vars = container
        .as_ref()
        .and_then(|c| c.storage.load_registry().ok())
        .map_or_else(Vec::new, |registry| {
            registry.active_workspace().variables.clone()
        });
    let mut state = runner.initial_state_with_workspace(
        &settings,
        &env,
        Some(&collection),
        &cwd,
        &workspace_vars,
    );
    for (key, val) in runtime_vars {
        state.scopes.set_runtime(&key, val);
    }
    let prompt = prompt_fn(prompt_vars);
    let stop = std::sync::atomic::AtomicBool::new(false);
    let report = runner.run_plan(
        &collection,
        &config,
        &plan,
        &settings,
        &mut state,
        &prompt,
        &stop,
        |result, planned| {
            if !quiet {
                println!(
                    "\n== [iterasi {}] {} {} {}",
                    planned.iteration + 1,
                    result.request.name,
                    result.request.method,
                    result.request.url
                );
                print_scripted_result(result);
            }
            if let (Some(uc), Some(response)) = (&manage_history, &result.response) {
                let _ = uc.execute_record(
                    nyawit_core::now_timestamp(),
                    result.request.clone(),
                    response,
                );
            }
        },
    );
    eprintln!("{}", report.summary_line());
    if let Some(kind) = reporter {
        let text = match kind.as_str() {
            "json" => report.to_json(),
            "junit" => report.to_junit(),
            _ => report.to_html(),
        };
        match reporter_output {
            Some(output) => {
                std::fs::write(&output, text).map_err(|e| e.to_string())?;
                eprintln!("laporan {kind} ditulis ke {output}");
            }
            None => println!("{text}"),
        }
    }
    Ok(report.all_passed())
}

fn cmd_cookies(args: &[String]) -> Result<bool, String> {
    let container = AppContainer::new().map_err(|e| e.to_string())?;
    let manage_cookies = &container.manage_cookies;
    let jar = manage_cookies.load().map_err(|e| e.to_string())?;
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
            let outcome = manage_cookies
                .execute(CookieCommand::Clear {
                    domain: args.get(1).cloned(),
                })
                .map_err(|e| e.to_string())?;
            let CookieOutcome::Cleared(removed) = outcome else {
                unreachable!("perintah clear menghasilkan Cleared")
            };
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
            manage_cookies
                .execute(CookieCommand::Add { cookie })
                .map_err(|e| e.to_string())?;
            println!("cookie {name} untuk {domain} tersimpan");
            Ok(true)
        }
        Some("delete") => {
            let domain = args.get(1).ok_or("domain wajib diisi")?;
            let name = args.get(2).ok_or("nama cookie wajib diisi")?;
            let path = args.get(3).map_or("/", String::as_str);
            let outcome = manage_cookies
                .execute(CookieCommand::Delete {
                    domain: domain.clone(),
                    name: name.clone(),
                    path: path.to_string(),
                })
                .map_err(|e| e.to_string())?;
            let CookieOutcome::Deleted(removed) = outcome else {
                unreachable!("perintah delete menghasilkan Deleted")
            };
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
            let container = AppContainer::new().map_err(|e| e.to_string())?;
            let token = nyawit_core::oauth2::ensure_access_token(
                &auth,
                &settings,
                Some(&container.storage),
                true,
            )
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

/// Muat collection dari file: YAML kita (`*.nyawit.yaml`), JSON
/// lama, atau format import lain yang dikenal (Postman/Bruno
/// file/OpenAPI/Insomnia/WSDL/cURL) lewat `pkg/migration`.
fn load_collection_file(path: &str) -> Result<domain::models::Collection, String> {
    let path_ref = std::path::Path::new(path);
    if path_ref.is_dir() {
        return Ok(migration::import_path(path_ref)?.collection);
    }
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    migration::load_collection_text(&text, Some(path))
}

fn cmd_import(args: &[String]) -> Result<bool, String> {
    let mut path: Option<String> = None;
    let mut curl_text: Option<String> = None;
    let mut format: Option<ImportFormat> = None;
    let mut save = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--save" => {
                save = true;
                i += 1;
            }
            "--curl" => {
                curl_text = Some(value_at(args, i, "--curl")?);
                i += 2;
            }
            "--format" => {
                format = Some(ImportFormat::from_label(&value_at(args, i, "--format")?)?);
                i += 2;
            }
            other if other.starts_with("--format=") => {
                format = Some(ImportFormat::from_label(&other["--format=".len()..])?);
                i += 1;
            }
            other => {
                if path.is_some() {
                    return Err(format!("argumen tidak dikenal: {other}"));
                }
                path = Some(other.to_string());
                i += 1;
            }
        }
    }
    let mut imported = match (&curl_text, &path) {
        (Some(text), _) => migration::import_text_as(text, ImportFormat::Curl, "curl")?,
        (None, Some(path)) => {
            let path_ref = std::path::Path::new(path);
            match format {
                Some(ImportFormat::Bruno) if path_ref.is_dir() => {
                    migration::import_bruno_dir(path_ref)?
                }
                Some(format) if format != ImportFormat::Zip => {
                    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
                    migration::import_text_as(&text, format, path)?
                }
                _ => migration::import_path(path_ref)?,
            }
        }
        (None, None) => {
            return Err(
                "file/folder import wajib diisi (atau --curl 'curl https://...')".to_string(),
            )
        }
    };
    if imported.format == ImportFormat::OpenApi {
        if let (Some(path), Some(sync)) = (&path, &mut imported.collection.openapi) {
            sync.source.clone_from(path);
            sync.last_synced = nyawit_core::now_timestamp();
        }
    }
    if save {
        let container = AppContainer::new().map_err(|e| e.to_string())?;
        container.import_collection.execute_save(&imported)?;
    }
    let collection = &imported.collection;
    println!(
        "Import {}: {} ({} request, auth collection: {})",
        imported.format.label(),
        collection.name,
        collection.requests.len(),
        collection.auth.label()
    );
    for request in &collection.requests {
        println!("  {} {} {}", request.method, request.url, request.name);
    }
    for env in &imported.environments {
        println!(
            "  environment: {} ({} variabel)",
            env.name,
            env.variables.len()
        );
    }
    if save {
        println!("Tersimpan ke storage lokal (YAML *.nyawit.yaml).");
    }
    Ok(true)
}

fn cmd_export(args: &[String]) -> Result<bool, String> {
    let mut path: Option<String> = None;
    let mut out: Option<String> = None;
    let mut format = ExportFormat::Postman;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--format" => {
                format = ExportFormat::from_label(&value_at(args, i, "--format")?)?;
                i += 2;
            }
            other if other.starts_with("--format=") => {
                format = ExportFormat::from_label(&other["--format=".len()..])?;
                i += 1;
            }
            other => {
                if path.is_none() {
                    path = Some(other.to_string());
                } else if out.is_none() {
                    out = Some(other.to_string());
                } else {
                    return Err(format!("argumen tidak dikenal: {other}"));
                }
                i += 1;
            }
        }
    }
    let path = path.ok_or("file collection wajib diisi")?;
    let collection = load_collection_file(&path)?;
    if format == ExportFormat::Zip {
        let bytes = migration::export_collection_zip(&collection)?;
        let out = out.unwrap_or_else(|| format!("{}.zip", collection.name.replace(' ', "-")));
        std::fs::write(&out, bytes).map_err(|e| e.to_string())?;
        println!("Export ZIP ditulis ke {out}");
        return Ok(true);
    }
    let exported = ExportCollectionUseCase::new().execute(&collection, format)?;
    match out {
        Some(out) => {
            std::fs::write(&out, exported).map_err(|e| e.to_string())?;
            println!("Export {} ditulis ke {out}", format.label());
        }
        None => println!("{exported}"),
    }
    Ok(true)
}

/// Mock server dari response examples collection atau operasi
/// `OpenAPI`: `mock serve collection.yaml --port 4010`.
fn cmd_mock(args: &[String]) -> Result<bool, String> {
    if args.first().map(String::as_str) != Some("serve") {
        return Err(
            "pakai: mock serve <collection.yaml|openapi.yaml> [--port 4010] [--host 127.0.0.1] [--from-openapi]"
                .to_string(),
        );
    }
    let mut path: Option<String> = None;
    let mut port: u16 = 4010;
    let mut host = "127.0.0.1".to_string();
    let mut from_openapi = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => {
                port = value_at(args, i, "--port")?
                    .parse()
                    .map_err(|_| "port harus angka 0-65535")?;
                i += 2;
            }
            "--host" => {
                host = value_at(args, i, "--host")?;
                i += 2;
            }
            "--from-openapi" => {
                from_openapi = true;
                i += 1;
            }
            other if other.starts_with("--port=") => {
                port = other["--port=".len()..]
                    .parse()
                    .map_err(|_| "port harus angka 0-65535")?;
                i += 1;
            }
            other => {
                if path.is_some() {
                    return Err(format!("argumen tidak dikenal: {other}"));
                }
                path = Some(other.to_string());
                i += 1;
            }
        }
    }
    let path = path.ok_or("file collection/OpenAPI wajib diisi")?;
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let is_openapi =
        from_openapi || migration::detect_format(&text, Some(&path)) == Some(ImportFormat::OpenApi);
    let config = if is_openapi {
        migration::mock_from_openapi(&text, port)?
    } else {
        let collection = migration::load_collection_text(&text, Some(&path))?;
        domain::mock_from_collection(&collection, port)
    };
    let server = nyawit_core::start_mock_server(config.clone(), &host)?;
    println!(
        "Mock {} jalan di http://{}:{} ({} route) — Ctrl+C berhenti",
        config.name,
        host,
        server.port,
        config.routes.len()
    );
    for route in &config.routes {
        println!(
            "  {} {} -> {} {}",
            route
                .matcher
                .method
                .map_or_else(|| "*".to_string(), |method| method.to_string()),
            route.matcher.path,
            route.response.status,
            route.name
        );
    }
    // Layani selamanya; log request dicetak saat masuk.
    let mut printed = 0usize;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let log = server.log();
        for entry in log.iter().skip(printed) {
            println!(
                "{} {} {} -> {} {}",
                entry.at, entry.method, entry.path, entry.status, entry.matched_route
            );
        }
        printed = log.len();
    }
}

/// Dokumentasi HTML: `docs generate collection.yaml [out.html]`.
fn cmd_docs(args: &[String]) -> Result<bool, String> {
    let rest: &[String] = if args.first().map(String::as_str) == Some("generate") {
        &args[1..]
    } else {
        args
    };
    let path = rest
        .first()
        .ok_or("pakai: docs generate <collection> [keluaran.html]")?;
    let collection = load_collection_file(path)?;
    let html = migration::generate_html_docs(&collection);
    match rest.get(1) {
        Some(out) => {
            std::fs::write(out, html).map_err(|e| e.to_string())?;
            println!(
                "Dokumentasi HTML {} ({} request) ditulis ke {out}",
                collection.name,
                collection.requests.len()
            );
        }
        None => println!("{html}"),
    }
    Ok(true)
}

fn cmd_codegen(args: &[String]) -> Result<bool, String> {
    let target_label = args
        .first()
        .ok_or("target codegen wajib diisi (curl|httpie|js|python|go|rust)")?;
    let target = CodegenTarget::from_label(target_label)?;
    let mut path: Option<String> = None;
    let mut curl_text: Option<String> = None;
    let mut request_name: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--curl" => {
                curl_text = Some(value_at(args, i, "--curl")?);
                i += 2;
            }
            "--request" => {
                request_name = Some(value_at(args, i, "--request")?);
                i += 2;
            }
            other => {
                if path.is_some() {
                    return Err(format!("argumen tidak dikenal: {other}"));
                }
                path = Some(other.to_string());
                i += 1;
            }
        }
    }
    let request = match (&curl_text, &path) {
        (Some(text), _) => migration::parse_curl(text)?,
        (None, Some(path)) => {
            let collection = load_collection_file(path)?;
            match &request_name {
                Some(name) => collection
                    .requests
                    .into_iter()
                    .find(|request| &request.name == name)
                    .ok_or_else(|| format!("request {name} tidak ada di collection"))?,
                None => collection
                    .requests
                    .into_iter()
                    .next()
                    .ok_or("collection tanpa request")?,
            }
        }
        (None, None) => {
            return Err("file collection wajib diisi (atau --curl 'curl ...')".to_string())
        }
    };
    println!("{}", migration::generate_code(&request, target));
    Ok(true)
}

fn cmd_history() -> Result<bool, String> {
    let container = AppContainer::new().map_err(|e| e.to_string())?;
    let history = container
        .manage_history
        .execute_list()
        .map_err(|e| e.to_string())?;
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

// ---------------------------------------------------------------------
// Protokol batch 2: WebSocket, SSE, GraphQL, gRPC
// ---------------------------------------------------------------------

/// Auth subset untuk protokol non-HTTP: --bearer/--basic/--api-key.
/// Mengembalikan jumlah argumen terpakai atau None.
fn parse_simple_auth_flag(
    args: &[String],
    i: usize,
    auth: &mut Auth,
) -> Result<Option<usize>, String> {
    let flag = args[i].as_str();
    match flag {
        "--bearer" => {
            *auth = Auth::Bearer {
                token: value_at(args, i, flag)?,
            };
            Ok(Some(2))
        }
        "--basic" => {
            let raw = value_at(args, i, flag)?;
            let (username, password) = raw.split_once(':').ok_or("format basic: user:pass")?;
            *auth = Auth::Basic {
                username: username.to_string(),
                password: password.to_string(),
            };
            Ok(Some(2))
        }
        "--api-key" => {
            let raw = value_at(args, i, flag)?;
            let (key, value) = raw.split_once('=').ok_or("format api-key: kunci=nilai")?;
            *auth = Auth::ApiKey {
                key: key.to_string(),
                value: value.to_string(),
                placement: ApiKeyPlacement::Header,
            };
            Ok(Some(2))
        }
        _ => Ok(None),
    }
}

fn parse_header_flag(args: &[String], i: usize) -> Result<Option<(Header, usize)>, String> {
    if args[i] == "--header" {
        let raw = value_at(args, i, "--header")?;
        let (name, value) = raw.split_once(':').ok_or("format header: 'Nama: nilai'")?;
        Ok(Some((Header::new(name.trim(), value.trim()), 2)))
    } else {
        Ok(None)
    }
}

async fn cmd_ws(args: &[String]) -> Result<bool, String> {
    let url = args.first().ok_or("URL WebSocket wajib diisi")?.clone();
    let mut config = domain::WsConfig::new(url);
    let mut messages: Vec<String> = Vec::new();
    let mut settings = Settings::default();
    let mut expect: Option<usize> = None;
    let mut timeout_secs = 10u64;
    let mut i = 1;
    while i < args.len() {
        if let Some((header, consumed)) = parse_header_flag(args, i)? {
            config.headers.push(header);
            i += consumed;
            continue;
        }
        if let Some(consumed) = parse_simple_auth_flag(args, i, &mut config.auth)? {
            i += consumed;
            continue;
        }
        if let Some(consumed) = parse_network_flag(args, i, &mut settings)? {
            i += consumed;
            continue;
        }
        match args[i].as_str() {
            "--send" => {
                messages.push(value_at(args, i, "--send")?);
                i += 2;
            }
            "--expect" => {
                expect = Some(
                    value_at(args, i, "--expect")?
                        .parse()
                        .map_err(|_| "--expect harus angka")?,
                );
                i += 2;
            }
            "--timeout" => {
                timeout_secs = value_at(args, i, "--timeout")?
                    .parse()
                    .map_err(|_| "--timeout harus angka detik")?;
                i += 2;
            }
            other => return Err(format!("opsi ws tidak dikenal: {other}")),
        }
    }
    let timeout = std::time::Duration::from_secs(timeout_secs);
    if messages.is_empty() && expect.is_none() {
        // Mode dengar: tampilkan pesan sampai timeout.
        let (handle, mut log_rx) = TungsteniteWebSocketTransport
            .connect(&config, &settings)
            .await
            .map_err(|e| e.to_string())?;
        let deadline = tokio::time::Instant::now() + timeout;
        while let Ok(Some(entry)) = tokio::time::timeout_at(deadline, log_rx.recv()).await {
            println!("{}", entry.render());
        }
        handle.close();
        return Ok(true);
    }
    let expect = expect.unwrap_or(messages.len());
    let entries =
        nyawit_core::ws_roundtrip_with_settings(&config, &messages, expect, timeout, &settings)
            .await?;
    for entry in &entries {
        println!("{}", entry.render());
    }
    Ok(true)
}

async fn cmd_sse(args: &[String]) -> Result<bool, String> {
    let url = args.first().ok_or("URL SSE wajib diisi")?.clone();
    let mut request = ApiRequest::new("sse", Method::Get, url);
    let mut settings = Settings::default();
    let mut max_events: Option<usize> = None;
    let mut i = 1;
    while i < args.len() {
        if let Some((header, consumed)) = parse_header_flag(args, i)? {
            request.headers.push(header);
            i += consumed;
            continue;
        }
        if let Some(consumed) = parse_simple_auth_flag(args, i, &mut request.auth)? {
            i += consumed;
            continue;
        }
        if let Some(consumed) = parse_network_flag(args, i, &mut settings)? {
            i += consumed;
            continue;
        }
        match args[i].as_str() {
            "--max-events" => {
                max_events = Some(
                    value_at(args, i, "--max-events")?
                        .parse()
                        .map_err(|_| "--max-events harus angka")?,
                );
                i += 2;
            }
            other => return Err(format!("opsi sse tidak dikenal: {other}")),
        }
    }
    let count = nyawit_core::stream_sse(&request, &settings, max_events, |event| {
        println!("{}", event.render());
    })
    .await?;
    println!("({count} event diterima)");
    Ok(true)
}

async fn cmd_graphql(args: &[String]) -> Result<bool, String> {
    let url = args.first().ok_or("URL GraphQL wajib diisi")?.clone();
    let mut request = ApiRequest::new("graphql", Method::Post, url);
    let mut settings = Settings::default();
    let mut query: Option<String> = None;
    let mut variables = String::new();
    let mut search: Option<String> = None;
    let mut introspect = false;
    let mut i = 1;
    while i < args.len() {
        if let Some((header, consumed)) = parse_header_flag(args, i)? {
            request.headers.push(header);
            i += consumed;
            continue;
        }
        if let Some(consumed) = parse_simple_auth_flag(args, i, &mut request.auth)? {
            i += consumed;
            continue;
        }
        if let Some(consumed) = parse_network_flag(args, i, &mut settings)? {
            i += consumed;
            continue;
        }
        match args[i].as_str() {
            "--query" => {
                query = Some(value_at(args, i, "--query")?);
                i += 2;
            }
            "--variables" => {
                variables = value_at(args, i, "--variables")?;
                i += 2;
            }
            "--search" => {
                search = Some(value_at(args, i, "--search")?);
                i += 2;
            }
            "--introspect" | "--types" => {
                introspect = true;
                i += 1;
            }
            other => return Err(format!("opsi graphql tidak dikenal: {other}")),
        }
    }
    if let Some(query) = query {
        request.body = RequestBody::GraphQl { query, variables };
        return Ok(execute(&SendOptions {
            request,
            settings,
            env: Environment::new("default"),
            runtime_vars: Vec::new(),
            prompt_vars: BTreeMap::new(),
        }));
    }
    let _ = introspect;
    let schema = nyawit_core::graphql_introspect(&request, &settings).await?;
    println!(
        "Skema GraphQL: query={} mutation={} subscription={}",
        schema.query_type.as_deref().unwrap_or("-"),
        schema.mutation_type.as_deref().unwrap_or("-"),
        schema.subscription_type.as_deref().unwrap_or("-"),
    );
    for operation in [
        domain::graphql::GqlOperation::Query,
        domain::graphql::GqlOperation::Mutation,
        domain::graphql::GqlOperation::Subscription,
    ] {
        let fields = schema.root_fields(operation);
        if !fields.is_empty() {
            println!("\n{} root fields:", operation.label());
            for field in fields {
                println!("  {}: {}", field.name, field.type_name);
            }
        }
    }
    let types = schema.search_types(search.as_deref().unwrap_or(""));
    println!("\n{} tipe:", types.len());
    for type_def in types {
        for line in type_def.docs_lines() {
            println!("{line}");
        }
    }
    Ok(true)
}

#[allow(clippy::too_many_lines)]
async fn cmd_grpc(args: &[String]) -> Result<bool, String> {
    let mut url: Option<String> = None;
    let mut proto_path: Option<String> = None;
    let mut use_reflection = false;
    let mut method: Option<String> = None;
    let mut data: Vec<String> = Vec::new();
    let mut metadata: Vec<Header> = Vec::new();
    let mut auth = Auth::None;
    let mut list_only = false;
    let mut settings = Settings::default();
    let mut i = 0;
    while i < args.len() {
        if let Some((header, consumed)) = parse_header_flag(args, i)? {
            metadata.push(header);
            i += consumed;
            continue;
        }
        if let Some(consumed) = parse_simple_auth_flag(args, i, &mut auth)? {
            i += consumed;
            continue;
        }
        if let Some(consumed) = parse_network_flag(args, i, &mut settings)? {
            i += consumed;
            continue;
        }
        match args[i].as_str() {
            "--proto" => {
                proto_path = Some(value_at(args, i, "--proto")?);
                i += 2;
            }
            "--method" => {
                method = Some(value_at(args, i, "--method")?);
                i += 2;
            }
            "--data" => {
                data.push(value_at(args, i, "--data")?);
                i += 2;
            }
            "--metadata" => {
                let raw = value_at(args, i, "--metadata")?;
                let (key, value) = raw.split_once('=').ok_or("format metadata: kunci=nilai")?;
                metadata.push(Header::new(key.trim(), value.trim()));
                i += 2;
            }
            "--reflection" => {
                use_reflection = true;
                i += 1;
            }
            "--list" => {
                list_only = true;
                i += 1;
            }
            flag if flag.starts_with("--") => {
                return Err(format!("opsi grpc tidak dikenal: {flag}"));
            }
            positional => {
                if url.is_some() {
                    return Err(format!("argumen grpc berlebih: {positional}"));
                }
                url = Some(positional.to_string());
                i += 1;
            }
        }
    }
    let timeout = std::time::Duration::from_secs(settings.timeout_secs.max(1));
    let schema = if use_reflection {
        let url = url.as_deref().ok_or("URL gRPC wajib untuk --reflection")?;
        let symbol = method.as_ref().map(|method| {
            method
                .rsplit_once('/')
                .map_or_else(|| method.clone(), |(service, _)| service.to_string())
        });
        nyawit_core::grpc::grpc_reflection_schema(
            url,
            symbol.as_deref(),
            &metadata,
            &auth,
            timeout,
            &settings,
        )
        .await?
    } else {
        let proto_path = proto_path.ok_or("--proto file.proto atau --reflection wajib diisi")?;
        // Ringkasan parser domain (tanpa kompilasi) untuk --list cepat.
        if list_only && url.is_none() {
            let text = std::fs::read_to_string(&proto_path).map_err(|e| e.to_string())?;
            let parsed = domain::parse_proto(&text)?;
            for line in parsed.summary_lines() {
                println!("{line}");
            }
            return Ok(true);
        }
        nyawit_core::grpc::GrpcSchema::from_proto_file(std::path::Path::new(&proto_path))?
    };
    if list_only || method.is_none() {
        for line in schema.summary_lines() {
            println!("{line}");
        }
        return Ok(true);
    }
    let url = url.ok_or("URL gRPC wajib diisi")?;
    let method = method.expect("method ada");
    let mut inputs: Vec<serde_json::Value> = Vec::new();
    for raw in &data {
        inputs.push(
            serde_json::from_str(raw)
                .map_err(|error| format!("--data bukan JSON valid: {error}"))?,
        );
    }
    if inputs.is_empty() {
        inputs.push(serde_json::json!({}));
    }
    match TonicGrpcTransport
        .call(
            &url, &schema, &method, &inputs, &metadata, &auth, timeout, &settings,
        )
        .await
    {
        Ok(result) => {
            for header in &result.metadata {
                println!("metadata {}: {}", header.name, header.value);
            }
            for message in &result.messages {
                println!(
                    "{}",
                    serde_json::to_string_pretty(message).unwrap_or_else(|_| message.to_string())
                );
            }
            for header in &result.trailers {
                println!("trailer {}: {}", header.name, header.value);
            }
            Ok(true)
        }
        Err(error) => {
            eprintln!("{error}");
            for header in &error.metadata {
                eprintln!("metadata {}: {}", header.name, header.value);
            }
            Ok(false)
        }
    }
}

fn execute(options: &SendOptions) -> bool {
    // Composition root CLI (di.rs); bila folder data gagal dibuka
    // request tetap dikirim (perilaku lama), hanya riwayat dilewati.
    let container = AppContainer::new().ok();
    let runner = container
        .as_ref()
        .map_or_else(ScriptedRunner::default, |c| c.scripted_runner.clone());
    let mut state = runner.initial_state(&options.settings, &options.env, None, "");
    for (key, val) in &options.runtime_vars {
        state.scopes.set_runtime(key, val.clone());
    }
    let prompt = prompt_fn(options.prompt_vars.clone());
    let result = runner.run_single(
        &options.request,
        None,
        &options.settings,
        &mut state,
        &prompt,
    );
    print_scripted_result(&result);
    if let (Some(container), Some(response)) = (&container, &result.response) {
        let _ = container.manage_history.execute_record(
            nyawit_core::now_timestamp(),
            result.request.clone(),
            response,
        );
    }
    result.all_passed() && result.response.is_some()
}

/// Cetak response + log script + hasil test/assertion.
fn print_scripted_result(result: &ScriptedResult) {
    if result.skipped {
        println!("  (dilewati oleh bru.skipRequest())");
    }
    if let Some(response) = &result.response {
        println!(
            "{} {} -> {} ({} ms, {} byte)",
            result.request.method,
            result.request.url,
            response.status,
            response.duration_ms,
            response.size_bytes
        );
        for header in &response.headers {
            println!("  {}: {}", header.name, header.value);
        }
        println!("{}", response.pretty_body());
    }
    for line in &result.logs {
        println!("  [script] {line}");
    }
    for test in &result.tests {
        if test.detail.is_empty() {
            println!(
                "  [{}] {}",
                if test.passed { "LULUS" } else { "GAGAL" },
                test.name
            );
        } else {
            println!(
                "  [{}] {} ({})",
                if test.passed { "LULUS" } else { "GAGAL" },
                test.name,
                test.detail
            );
        }
    }
    if result.visualize_html.is_some() {
        println!("  [visualize] HTML tersedia di tab Preview GUI");
    }
    if let Some(error) = &result.error {
        eprintln!("  error: {error}");
    }
}

// -------------------------------------------------------------
// Batch 7: workspace / Git Studio / AI / OpenAPI sync
// -------------------------------------------------------------

fn data_storage() -> Result<nyawit_core::Storage, String> {
    nyawit_core::Storage::open_default().map_err(|e| e.to_string())
}

#[allow(clippy::too_many_lines)]
fn cmd_workspace(args: &[String]) -> Result<bool, String> {
    let storage = data_storage()?;
    let mut registry = storage.load_registry().map_err(|e| e.to_string())?;
    match args.first().map(String::as_str) {
        Some("list") | None => {
            for workspace in &registry.workspaces {
                println!(
                    "{}{} — {} collection, {} environment{}",
                    if workspace.name == registry.active { "* " } else { "  " },
                    workspace.name,
                    workspace.collections.len(),
                    workspace.environments.len(),
                    if workspace.dir.is_empty() {
                        " (folder data)".to_string()
                    } else {
                        format!(" ({})", workspace.dir)
                    }
                );
                if !workspace.docs.trim().is_empty() {
                    println!("    {}", workspace.docs.lines().next().unwrap_or_default());
                }
            }
            Ok(true)
        }
        Some("create") => {
            let name = args[1..].join(" ");
            let created = registry.create(&name)?;
            storage.save_registry(&registry).map_err(|e| e.to_string())?;
            // Buat foldernya sekarang agar terlihat di disk.
            let _ = storage.workspace_storage(&created);
            println!("workspace {created} dibuat (workspaces.yaml)");
            Ok(true)
        }
        Some("switch") => {
            let name = args[1..].join(" ");
            let active = registry.switch(&name)?;
            storage.save_registry(&registry).map_err(|e| e.to_string())?;
            println!("workspace aktif: {active}");
            Ok(true)
        }
        Some("overview") => {
            let name = if args.len() > 1 {
                args[1..].join(" ")
            } else {
                registry.active.clone()
            };
            let workspace = registry
                .get(&name)
                .ok_or_else(|| format!("workspace {name} tidak ditemukan"))?;
            println!("# {}", workspace.name);
            if !workspace.docs.trim().is_empty() {
                println!("\n{}", workspace.docs);
            }
            println!("\nCollection: {}", workspace.collections.join(", "));
            println!("Environment workspace: {}", workspace.environments.join(", "));
            let (_, ws_storage) = storage
                .workspace_storage(&workspace.name)
                .map_err(|e| e.to_string())?;
            let globals: Vec<String> = ws_storage
                .load_environments()
                .map_err(|e| e.to_string())?
                .into_iter()
                .filter(|env| env.scope == domain::EnvScope::Global)
                .map(|env| env.name)
                .collect();
            println!("Environment global: {}", globals.join(", "));
            Ok(true)
        }
        Some("docs") => {
            // workspace docs <nama...> -- <markdown>
            let split = args.iter().position(|arg| arg == "--");
            let (name, docs) = match split {
                Some(index) => (args[1..index].join(" "), args[index + 1..].join(" ")),
                None => (registry.active.clone(), args[1..].join(" ")),
            };
            let workspace = registry
                .get_mut(&name)
                .ok_or_else(|| format!("workspace {name} tidak ditemukan"))?;
            workspace.docs = docs;
            storage.save_registry(&registry).map_err(|e| e.to_string())?;
            println!("overview workspace {name} tersimpan");
            Ok(true)
        }
        Some("move-collection") => {
            // workspace move-collection <collection> <dari> <ke>
            let collection = args.get(1).ok_or("nama collection wajib")?;
            let from = args.get(2).ok_or("workspace asal wajib")?;
            let to = args.get(3).ok_or("workspace tujuan wajib")?;
            let (_, from_storage) = storage
                .workspace_storage(from)
                .map_err(|e| e.to_string())?;
            let (_, to_storage) = storage.workspace_storage(to).map_err(|e| e.to_string())?;
            let moved = from_storage
                .move_collection_to(collection, &to_storage)
                .map_err(|e| e.to_string())?;
            registry.move_collection(&moved.name, from, to)?;
            storage.save_registry(&registry).map_err(|e| e.to_string())?;
            println!("collection {} pindah {from} -> {to}", moved.name);
            Ok(true)
        }
        Some("remove") => {
            let name = args[1..].join(" ");
            let removed = registry.remove(&name)?;
            storage.save_registry(&registry).map_err(|e| e.to_string())?;
            println!(
                "workspace {} dihapus dari registry (folder {} tidak dihapus)",
                removed.name, removed.dir
            );
            Ok(true)
        }
        Some(other) => Err(format!(
            "subperintah workspace tidak dikenal: {other} (list|create|switch|overview|docs|move-collection|remove)"
        )),
    }
}

#[allow(clippy::too_many_lines)]
fn cmd_git(args: &[String]) -> Result<bool, String> {
    let mut dir = ".".to_string();
    let mut rest: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--dir" {
            dir = value_at(args, i, "--dir")?;
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    let repo = nyawit_core::GitRepo::new(&dir);
    let print_status = |repo: &nyawit_core::GitRepo| -> Result<(), String> {
        let status = repo.status()?;
        println!("{}", status.summary());
        for file in &status.files {
            println!("  {}", file.label());
        }
        Ok(())
    };
    match rest.first().map(String::as_str) {
        Some("status") | None => {
            print_status(&repo)?;
            Ok(true)
        }
        Some("init") => {
            println!("{}", repo.init()?);
            Ok(true)
        }
        Some("clone") => {
            let url = rest.get(1).ok_or("URL clone wajib")?;
            let target = rest.get(2).map_or_else(|| dir.clone(), Clone::clone);
            println!(
                "{}",
                nyawit_core::GitRepo::clone(url, std::path::Path::new(&target))?
            );
            Ok(true)
        }
        Some("stage") => {
            repo.stage(&rest[1..])?;
            print_status(&repo)?;
            Ok(true)
        }
        Some("unstage") => {
            repo.unstage(&rest[1..])?;
            print_status(&repo)?;
            Ok(true)
        }
        Some("commit") => {
            let message = rest[1..].join(" ");
            println!("{}", repo.commit(&message)?);
            Ok(true)
        }
        Some("branch") => {
            for branch in repo.branches()? {
                println!("{} {}", if branch.current { "*" } else { " " }, branch.name);
            }
            Ok(true)
        }
        Some("switch") => {
            let name = rest.get(1).ok_or("nama branch wajib")?;
            println!("{}", repo.switch_branch(name)?);
            print_status(&repo)?;
            Ok(true)
        }
        Some("create-branch") => {
            let name = rest.get(1).ok_or("nama branch wajib")?;
            println!("{}", repo.create_branch(name)?);
            Ok(true)
        }
        Some("pull") => {
            println!("{}", repo.pull()?);
            print_status(&repo)?;
            Ok(true)
        }
        Some("push") => {
            println!("{}", repo.push()?);
            Ok(true)
        }
        Some("stash") => match rest.get(1).map(String::as_str) {
            Some("pop") => {
                println!("{}", repo.stash_pop()?);
                Ok(true)
            }
            Some("list") => {
                print!("{}", repo.stash_list()?);
                Ok(true)
            }
            _ => {
                println!("{}", repo.stash(&rest[1..].join(" "))?);
                Ok(true)
            }
        },
        Some("log") => {
            let limit: usize = rest.get(1).and_then(|v| v.parse().ok()).unwrap_or(20);
            for commit in repo.log(limit)? {
                println!("{}", commit.label());
            }
            Ok(true)
        }
        Some("diff") => {
            let staged = rest.iter().any(|arg| arg == "--staged");
            let path = rest[1..].iter().find(|arg| !arg.starts_with("--"));
            print!("{}", repo.diff(path.map(String::as_str), staged)?);
            Ok(true)
        }
        Some("conflicts") => {
            let conflicts = repo.conflicts()?;
            if conflicts.is_empty() {
                println!("tidak ada konflik");
            } else {
                for path in &conflicts {
                    println!("KONFLIK {path}");
                }
            }
            Ok(conflicts.is_empty())
        }
        Some(other) => Err(format!(
            "subperintah git tidak dikenal: {other} (status|init|clone|stage|unstage|commit|branch|switch|create-branch|pull|push|stash|log|diff|conflicts) [--dir folder]"
        )),
    }
}

fn ai_provider_from_args(args: &[String]) -> Result<(domain::AiProvider, Vec<String>), String> {
    let container = AppContainer::new().ok();
    let settings = container
        .as_ref()
        .and_then(|c| c.manage_settings.execute_load().ok())
        .unwrap_or_default();
    let mut provider = settings.ai_provider();
    if provider.endpoint.is_empty() {
        provider.endpoint = std::env::var("NYAWIT_AI_ENDPOINT").unwrap_or_default();
    }
    if provider.model.is_empty() {
        provider.model = std::env::var("NYAWIT_AI_MODEL").unwrap_or_default();
    }
    if provider.api_key.is_empty() {
        provider.api_key = std::env::var("NYAWIT_AI_API_KEY").unwrap_or_default();
    }
    let mut rest = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--endpoint" => {
                provider.endpoint = value_at(args, i, "--endpoint")?;
                i += 2;
            }
            "--model" => {
                provider.model = value_at(args, i, "--model")?;
                i += 2;
            }
            "--api-key" => {
                provider.api_key = value_at(args, i, "--api-key")?;
                i += 2;
            }
            other => {
                rest.push(other.to_string());
                i += 1;
            }
        }
    }
    Ok((provider, rest))
}

fn cmd_ai(args: &[String]) -> Result<bool, String> {
    let (provider, rest) = ai_provider_from_args(args)?;
    match rest.first().map(String::as_str) {
        Some("test") => {
            let count = nyawit_core::test_connection_blocking(&provider)?;
            println!(
                "koneksi AI ok: {} model={} key={} ({count} model dilaporkan)",
                provider.endpoint,
                provider.model,
                provider.masked_key()
            );
            Ok(true)
        }
        Some("chat") => {
            let question = rest[1..].join(" ");
            if question.trim().is_empty() {
                return Err("pertanyaan wajib: ai chat <pertanyaan>".to_string());
            }
            let reply = nyawit_core::chat_completion_blocking(
                &provider,
                &domain::chat_messages(&[], &question),
            )?;
            println!("{reply}");
            Ok(true)
        }
        Some("generate-script") => {
            let prompt = rest[1..].join(" ");
            if prompt.trim().is_empty() {
                return Err("prompt wajib: ai generate-script <prompt>".to_string());
            }
            let reply = nyawit_core::chat_completion_blocking(
                &provider,
                &domain::generate_script_messages(&prompt, "(CLI tanpa request aktif)"),
            )?;
            println!("{}", domain::extract_code_block(&reply));
            Ok(true)
        }
        Some("explain" | "fix") => {
            let script = rest[1..].join(" ");
            if script.trim().is_empty() {
                return Err("script wajib: ai explain|fix <script|@file>".to_string());
            }
            let script = match script.strip_prefix('@') {
                Some(path) => std::fs::read_to_string(path).map_err(|e| e.to_string())?,
                None => script,
            };
            let messages = if rest[0] == "explain" {
                domain::explain_script_messages(&script)
            } else {
                domain::fix_script_messages(&script, "perbaiki agar jalan")
            };
            let reply = nyawit_core::chat_completion_blocking(&provider, &messages)?;
            if rest[0] == "fix" {
                println!("{}", domain::extract_code_block(&reply));
            } else {
                println!("{reply}");
            }
            Ok(true)
        }
        Some("models") => {
            let prefix = rest.get(1).map_or("", String::as_str);
            for model in domain::model_suggestions(prefix) {
                println!("{model}");
            }
            Ok(true)
        }
        _ => Err(
            "subperintah ai: test|chat|generate-script|explain|fix|models [--endpoint URL] [--model M] [--api-key K]"
                .to_string(),
        ),
    }
}

fn read_spec_source(source: &str) -> Result<String, String> {
    if source.starts_with("http://") || source.starts_with("https://") {
        nyawit_core::fetch_text_blocking(source)
    } else {
        std::fs::read_to_string(source).map_err(|e| format!("baca spec {source}: {e}"))
    }
}

fn cmd_openapi(args: &[String]) -> Result<bool, String> {
    match args.first().map(String::as_str) {
        Some("spec") => {
            let source = args.get(1).ok_or("file/URL spec wajib")?;
            let text = read_spec_source(source)?;
            let (title, version) = migration::spec_info(&text)?;
            let endpoints = migration::spec_endpoints(&text)?;
            println!("{title} {version} — {} endpoint", endpoints.len());
            for endpoint in &endpoints {
                println!("  {}", endpoint.label());
            }
            Ok(true)
        }
        Some("check" | "sync") => {
            let sync = args[0] == "sync";
            let path = args.get(1).ok_or("file collection wajib")?;
            let mut source_override: Option<String> = None;
            let mut out: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--source" => {
                        source_override = Some(value_at(args, i, "--source")?);
                        i += 2;
                    }
                    "--out" => {
                        out = Some(value_at(args, i, "--out")?);
                        i += 2;
                    }
                    other => return Err(format!("opsi tidak dikenal: {other}")),
                }
            }
            let mut collection = load_collection_file(path)?;
            let source = source_override
                .or_else(|| {
                    collection
                        .openapi
                        .as_ref()
                        .map(|sync| sync.source.clone())
                        .filter(|source| !source.trim().is_empty())
                })
                .ok_or("sumber spec kosong; pakai --source <url|file>")?;
            let text = read_spec_source(&source)?;
            if sync {
                let diff = migration::sync_collection_from_openapi(
                    &mut collection,
                    &text,
                    &source,
                    &nyawit_core::now_timestamp(),
                )?;
                for line in diff.lines() {
                    println!("{line}");
                }
                let out = out.unwrap_or_else(|| path.clone());
                let yaml = migration::collection_to_yaml(&collection)?;
                std::fs::write(&out, yaml).map_err(|e| e.to_string())?;
                println!("collection tersinkron ditulis ke {out}");
            } else {
                let endpoints = migration::spec_endpoints(&text)?;
                let old = collection
                    .openapi
                    .as_ref()
                    .map_or_else(Vec::new, |sync| sync.endpoints.clone());
                let diff = domain::diff_endpoints(&old, &endpoints);
                for line in diff.lines() {
                    println!("{line}");
                }
            }
            Ok(true)
        }
        _ => Err("subperintah openapi: spec <file|url> | check <collection> [--source S] | sync <collection> [--source S] [--out file]".to_string()),
    }
}
