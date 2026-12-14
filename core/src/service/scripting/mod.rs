//! Mesin script JS `bru.*` berbasis `QuickJS` (`rquickjs`).
//!
//! Sandbox: konteks `QuickJS` polos tanpa `require`/`process`/fs;
//! satu-satunya jembatan host adalah fungsi `__host(op, json)` yang
//! ditangkap closure prelude lalu dihapus dari global. Batas:
//! timeout lewat interrupt handler, batas memori + stack `QuickJS`.
//! Mode safe (default) menolak `bru.getProcessEnv`/`bru.cwd`/
//! `bru.fs.*`; mode developer mengizinkannya HANYA lewat `bru.*`
//! itu (tetap tanpa akses mentah lain). Lihat docs/SCRIPTING.md.
//!
//! `bru.sendRequest`/`bru.runRequest` sinkron: callback opsional
//! dipanggil sebelum fungsi kembali.

pub mod runner;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use domain::contract::ScriptEngine;
use domain::cookies::{split_url, Cookie, CookieJar};
use domain::models::{ApiRequest, ApiResponse, Header, Method, RequestBody};
use domain::scripting::{
    ScriptHost, ScriptMode, ScriptOutcome, ScriptPhase, ScriptState, TestResult, VariableScopes,
};
use rquickjs::{Context, Function, Runtime};
use serde_json::{json, Value};

const PRELUDE: &str = include_str!("prelude.js");

/// Implementasi contract `ScriptEngine` domain dengan `QuickJS`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RquickJsScriptEngine;

impl RquickJsScriptEngine {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

struct Inner {
    scopes: VariableScopes,
    cookies: CookieJar,
    oauth2_tokens: BTreeMap<String, String>,
    mode: ScriptMode,
    cwd: String,
    outcome: ScriptOutcome,
    host: ScriptHost,
}

impl ScriptEngine for RquickJsScriptEngine {
    #[allow(clippy::too_many_lines)] // boot + drain async + masking
    fn execute(
        &self,
        script: &str,
        phase: ScriptPhase,
        request: &mut ApiRequest,
        response: Option<&ApiResponse>,
        state: &mut ScriptState,
        host: &ScriptHost,
    ) -> ScriptOutcome {
        if script.trim().is_empty() {
            return ScriptOutcome::default();
        }
        let inner = Rc::new(RefCell::new(Inner {
            scopes: state.scopes.clone(),
            cookies: state.cookies.clone(),
            oauth2_tokens: state.oauth2_tokens.clone(),
            mode: state.mode,
            cwd: state.cwd.clone(),
            outcome: ScriptOutcome::default(),
            host: host.clone(),
        }));
        let boot = json!({
            "request": request_json(request),
            "response": response.map(response_json),
            "phase": phase.label(),
        })
        .to_string();

        let runtime = match Runtime::new() {
            Ok(runtime) => runtime,
            Err(error) => {
                return ScriptOutcome {
                    error: Some(format!("gagal membuat runtime QuickJS: {error}")),
                    ..ScriptOutcome::default()
                };
            }
        };
        runtime.set_memory_limit(state.memory_limit_bytes.max(1024 * 1024));
        runtime.set_max_stack_size(512 * 1024);
        let deadline = Instant::now() + Duration::from_secs(state.timeout_secs.max(1));
        runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() > deadline)));

        let context = match Context::full(&runtime) {
            Ok(context) => context,
            Err(error) => {
                return ScriptOutcome {
                    error: Some(format!("gagal membuat konteks QuickJS: {error}")),
                    ..ScriptOutcome::default()
                };
            }
        };

        let inner_for_host = inner.clone();
        let eval_result: Result<String, String> = context.with(|ctx| {
            let host_fn = Function::new(ctx.clone(), move |op: String, arg: String| -> String {
                handle_host(&inner_for_host, &op, &arg)
            })
            .map_err(|error| error.to_string())?;
            ctx.globals()
                .set("__host", host_fn)
                .map_err(|error| error.to_string())?;
            ctx.globals()
                .set("__boot", boot.as_str())
                .map_err(|error| error.to_string())?;
            ctx.eval::<(), _>(PRELUDE)
                .map_err(|error| error_message(&ctx, &error))?;
            // Top-level await: bungkus script sebagai async IIFE;
            // error async ditangkap ke __scriptError.
            let wrapped;
            let source: &str = if script.contains("await") {
                wrapped = format!(
                    "(async () => {{\n{script}\n}})().catch((e) => {{ globalThis.__scriptError = e && e.message ? String(e.message) : String(e); }});"
                );
                &wrapped
            } else {
                script
            };
            ctx.eval::<(), _>(source)
                .map_err(|error| error_message(&ctx, &error))?;
            // Drain promise job (test async / top-level await)
            // + timer antre sampai selesai/macet/deadline.
            loop {
                ctx.drain_jobs()
                    .map_err(|error| format!("job async script gagal: {error:?}"))?;
                let script_error = ctx
                    .eval::<String, _>("__scriptError")
                    .unwrap_or_default();
                if !script_error.is_empty() {
                    return Err(script_error);
                }
                let timers = ctx.eval::<i32, _>("__runTimers()").unwrap_or(0);
                if timers > 0 {
                    if Instant::now() > deadline {
                        return Err("timeout menunggu test async".to_string());
                    }
                    continue;
                }
                let pending = ctx.eval::<i32, _>("__pendingTests()").unwrap_or(0);
                if pending > 0 {
                    return Err(format!(
                        "{pending} test async tidak pernah selesai (promise menggantung)"
                    ));
                }
                break;
            }
            ctx.eval::<String, _>("__finish()")
                .map_err(|error| error_message(&ctx, &error))
        });

        let mut inner = inner.borrow_mut();
        state.scopes.clone_from(&inner.scopes);
        state.cookies.clone_from(&inner.cookies);
        let mut outcome = std::mem::take(&mut inner.outcome);
        match eval_result {
            Ok(finish_json) => {
                if phase == ScriptPhase::PreRequest {
                    apply_request_mutations(request, &finish_json);
                }
            }
            Err(message) => {
                let timed_out = Instant::now() > deadline;
                outcome.error = Some(if timed_out {
                    format!(
                        "script {} timeout (>{} detik)",
                        phase.label(),
                        state.timeout_secs.max(1)
                    )
                } else {
                    format!("script {} error: {message}", phase.label())
                });
            }
        }
        // Secret tidak boleh bocor ke log/hasil test.
        outcome.logs = outcome
            .logs
            .iter()
            .map(|line| state.scopes.mask_secrets(line))
            .collect();
        for test in &mut outcome.tests {
            test.detail = state.scopes.mask_secrets(&test.detail);
        }
        outcome
    }
}

fn error_message(ctx: &rquickjs::Ctx<'_>, error: &rquickjs::Error) -> String {
    if let rquickjs::Error::Exception = error {
        let exception = ctx.catch();
        if let Some(object) = exception.as_object() {
            if let Ok(message) = object.get::<_, String>("message") {
                return message;
            }
        }
        if let Some(text) = exception.as_string().and_then(|s| s.to_string().ok()) {
            return text;
        }
    }
    error.to_string()
}

fn request_json(request: &ApiRequest) -> Value {
    json!({
        "name": request.name,
        "url": request.url,
        "method": request.method.to_string(),
        "headers": request.headers.iter()
            .map(|h| json!({ "name": h.name, "value": h.value }))
            .collect::<Vec<_>>(),
        "body": request.body.editor_text(),
    })
}

fn response_json(response: &ApiResponse) -> Value {
    json!({
        "status": response.status,
        "statusText": "",
        "headers": response.headers.iter()
            .map(|h| json!({ "name": h.name, "value": h.value }))
            .collect::<Vec<_>>(),
        "body": response.body,
        "responseTime": response.duration_ms,
        "size": response.size_bytes,
    })
}

/// Terapkan mutasi `req.*` dari script pre-request ke request.
fn apply_request_mutations(request: &mut ApiRequest, finish_json: &str) {
    let Ok(value) = serde_json::from_str::<Value>(finish_json) else {
        return;
    };
    if let Some(url) = value.get("url").and_then(Value::as_str) {
        if !url.is_empty() {
            request.url = url.to_string();
        }
    }
    if let Some(method) = value
        .get("method")
        .and_then(Value::as_str)
        .and_then(|text| text.parse::<Method>().ok())
    {
        request.method = method;
    }
    if let Some(headers) = value.get("headers").and_then(Value::as_object) {
        request.headers = headers
            .iter()
            .map(|(name, value)| {
                Header::new(name.clone(), value.as_str().unwrap_or_default().to_string())
            })
            .collect();
    }
    if let Some(body) = value.get("body").and_then(Value::as_str) {
        if body != request.body.editor_text() {
            request.body = if body.trim().is_empty() {
                RequestBody::None
            } else if serde_json::from_str::<Value>(body).is_ok() {
                RequestBody::Json(body.to_string())
            } else {
                RequestBody::Raw {
                    content_type: "text/plain".to_string(),
                    text: body.to_string(),
                }
            };
        }
    }
}

fn found(value: Option<String>) -> Value {
    match value {
        Some(value) => json!({ "found": true, "value": value }),
        None => json!({ "found": false }),
    }
}

fn arg_str(args: &Value, key: &str) -> String {
    args.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

#[allow(clippy::too_many_lines)]
fn handle_host(inner: &Rc<RefCell<Inner>>, op: &str, arg: &str) -> String {
    let args: Value = serde_json::from_str(arg).unwrap_or(Value::Null);
    let result: Result<Value, String> = (|| {
        let mut state = inner.borrow_mut();
        Ok(match op {
            "getVar" => found(state.scopes.get_runtime(&arg_str(&args, "name"))),
            "setVar" => {
                state
                    .scopes
                    .set_runtime(&arg_str(&args, "name"), arg_str(&args, "value"));
                json!({})
            }
            "deleteVar" => {
                state.scopes.delete_runtime(&arg_str(&args, "name"));
                json!({})
            }
            "getEnvVar" => found(state.scopes.get_env(&arg_str(&args, "name"))),
            "setEnvVar" => {
                state
                    .scopes
                    .set_env(&arg_str(&args, "name"), arg_str(&args, "value"));
                json!({})
            }
            "deleteEnvVar" => {
                state.scopes.delete_env(&arg_str(&args, "name"));
                json!({})
            }
            "getCollectionVar" => found(state.scopes.get_collection(&arg_str(&args, "name"))),
            "setCollectionVar" => {
                state
                    .scopes
                    .set_collection(&arg_str(&args, "name"), arg_str(&args, "value"));
                json!({})
            }
            "deleteCollectionVar" => {
                state.scopes.delete_collection(&arg_str(&args, "name"));
                json!({})
            }
            "getFolderVar" => found(state.scopes.get_folder(&arg_str(&args, "name"))),
            "setFolderVar" => {
                state
                    .scopes
                    .set_folder(&arg_str(&args, "name"), arg_str(&args, "value"));
                json!({})
            }
            "getWorkspaceVar" => found(state.scopes.get_workspace(&arg_str(&args, "name"))),
            "setWorkspaceVar" => {
                state
                    .scopes
                    .set_workspace(&arg_str(&args, "name"), arg_str(&args, "value"));
                json!({})
            }
            "deleteWorkspaceVar" => {
                state.scopes.delete_workspace(&arg_str(&args, "name"));
                json!({})
            }
            "getGlobalVar" => found(state.scopes.get_global(&arg_str(&args, "name"))),
            "setGlobalVar" => {
                state
                    .scopes
                    .set_global(&arg_str(&args, "name"), arg_str(&args, "value"));
                json!({})
            }
            "deleteGlobalVar" => {
                state.scopes.delete_global(&arg_str(&args, "name"));
                json!({})
            }
            "log" => {
                let level = arg_str(&args, "level");
                let text = arg_str(&args, "text");
                state.outcome.logs.push(if level == "log" {
                    text
                } else {
                    format!("[{level}] {text}")
                });
                json!({})
            }
            "test" => {
                state.outcome.tests.push(TestResult {
                    name: arg_str(&args, "name"),
                    passed: args.get("passed").and_then(Value::as_bool).unwrap_or(false),
                    detail: arg_str(&args, "detail"),
                });
                json!({})
            }
            "setNextRequest" => {
                state.outcome.next_request = Some(arg_str(&args, "name"));
                json!({})
            }
            "skipRequest" => {
                state.outcome.skip_request = true;
                json!({})
            }
            "stopExecution" => {
                state.outcome.stop_execution = true;
                json!({})
            }
            "visualize" => {
                state.outcome.visualize_html = Some(arg_str(&args, "html"));
                json!({})
            }
            "sleep" => {
                let ms = args.get("ms").and_then(Value::as_u64).unwrap_or(0);
                drop(state);
                std::thread::sleep(Duration::from_millis(ms.min(30_000)));
                json!({})
            }
            "cookiesGet" => {
                // name dikirim sebagai "nama\nurl" oleh prelude getter.
                let combined = arg_str(&args, "name");
                let (name, url) = combined.split_once('\n').unwrap_or((&combined, ""));
                let host = split_url(url).map(|(_, host, _)| host);
                found(state.cookies.cookies.iter().find_map(|cookie| {
                    (cookie.name == name
                        && host.as_deref().is_none_or(|host| {
                            host == cookie.domain || host.ends_with(&format!(".{}", cookie.domain))
                        }))
                    .then(|| cookie.value.clone())
                }))
            }
            "cookiesSet" => {
                let url = arg_str(&args, "url");
                let host = split_url(&url)
                    .map(|(_, host, _)| host)
                    .ok_or_else(|| format!("URL cookie tidak valid: {url}"))?;
                state.cookies.upsert(Cookie::new(
                    arg_str(&args, "name"),
                    arg_str(&args, "value"),
                    host,
                ));
                json!({})
            }
            "cookiesDelete" => {
                let url = arg_str(&args, "url");
                let host = split_url(&url).map_or_default(|(_, host, _)| host);
                let name = arg_str(&args, "name");
                state
                    .cookies
                    .cookies
                    .retain(|cookie| !(cookie.domain == host && cookie.name == name));
                json!({})
            }
            "cookiesList" => {
                let url = arg_str(&args, "url");
                let host = split_url(&url).map(|(_, host, _)| host);
                let cookies: Vec<Value> = state
                    .cookies
                    .cookies
                    .iter()
                    .filter(|cookie| {
                        host.as_deref().is_none_or(|host| {
                            host == cookie.domain || host.ends_with(&format!(".{}", cookie.domain))
                        })
                    })
                    .map(|cookie| {
                        json!({
                            "name": cookie.name, "value": cookie.value,
                            "domain": cookie.domain, "path": cookie.path,
                        })
                    })
                    .collect();
                json!({ "cookies": cookies })
            }
            "oauth2Token" => {
                let key = arg_str(&args, "name");
                let token = if key.is_empty() {
                    if state.oauth2_tokens.len() == 1 {
                        state.oauth2_tokens.values().next().cloned()
                    } else {
                        None
                    }
                } else {
                    state.oauth2_tokens.get(&key).cloned().or_else(|| {
                        state
                            .oauth2_tokens
                            .iter()
                            .find(|(stored, _)| stored.contains(&key))
                            .map(|(_, token)| token.clone())
                    })
                };
                found(token)
            }
            "getProcessEnv" => {
                require_developer(&state, "bru.getProcessEnv")?;
                found(std::env::var(arg_str(&args, "name")).ok())
            }
            "cwd" => {
                require_developer(&state, "bru.cwd")?;
                let cwd = if state.cwd.is_empty() {
                    std::env::current_dir().map_or_default(|path| path.display().to_string())
                } else {
                    state.cwd.clone()
                };
                json!({ "value": cwd })
            }
            "fsRead" => {
                require_developer(&state, "bru.fs.readFile")?;
                let path = resolve_path(&state.cwd, &arg_str(&args, "path"));
                let content = std::fs::read_to_string(&path)
                    .map_err(|error| format!("bru.fs.readFile {}: {error}", path.display()))?;
                json!({ "value": content })
            }
            "fsWrite" => {
                require_developer(&state, "bru.fs.writeFile")?;
                let path = resolve_path(&state.cwd, &arg_str(&args, "path"));
                std::fs::write(&path, arg_str(&args, "content"))
                    .map_err(|error| format!("bru.fs.writeFile {}: {error}", path.display()))?;
                json!({})
            }
            "fsExists" => {
                require_developer(&state, "bru.fs.exists")?;
                let path = resolve_path(&state.cwd, &arg_str(&args, "path"));
                json!({ "value": path.exists() })
            }
            "requireLocal" => {
                require_developer(&state, "bru.requireLocal")?;
                let requested = arg_str(&args, "path");
                let from = arg_str(&args, "from");
                let base = if from.is_empty() {
                    state.cwd.clone()
                } else {
                    from
                };
                let resolved = resolve_module_path(&base, &requested).ok_or_else(|| {
                    format!("bru.requireLocal: modul tidak ditemukan: {requested}")
                })?;
                let source = std::fs::read_to_string(&resolved)
                    .map_err(|error| format!("bru.requireLocal {}: {error}", resolved.display()))?;
                json!({
                    "path": resolved.display().to_string(),
                    "dir": resolved.parent().map_or_default(|dir| dir.display().to_string()),
                    "source": source,
                })
            }
            "sendRequest" => {
                let sender = state
                    .host
                    .send_request
                    .clone()
                    .ok_or("bru.sendRequest tidak tersedia di konteks ini")?;
                let scopes = state.scopes.clone();
                drop(state);
                let mut request = ApiRequest::new(
                    "bru.sendRequest",
                    arg_str(&args, "method")
                        .parse::<Method>()
                        .unwrap_or(Method::Get),
                    arg_str(&args, "url"),
                );
                if let Some(headers) = args.get("headers").and_then(Value::as_object) {
                    for (name, value) in headers {
                        request.headers.push(Header::new(
                            name.clone(),
                            value.as_str().unwrap_or_default().to_string(),
                        ));
                    }
                }
                let body = arg_str(&args, "body");
                if !body.is_empty() {
                    request.body = if serde_json::from_str::<Value>(&body).is_ok() {
                        RequestBody::Json(body)
                    } else {
                        RequestBody::Raw {
                            content_type: "text/plain".to_string(),
                            text: body,
                        }
                    };
                }
                let response = sender(&request, &scopes)?;
                json!({ "response": response_json(&response) })
            }
            "runRequest" => {
                let runner = state
                    .host
                    .run_request
                    .clone()
                    .ok_or("bru.runRequest hanya tersedia di dalam collection run")?;
                let scopes = state.scopes.clone();
                let cookies = state.cookies.clone();
                drop(state);
                let outcome = runner(&arg_str(&args, "name"), &scopes, &cookies)?;
                let mut state = inner.borrow_mut();
                state.scopes = outcome.scopes;
                state.cookies = outcome.cookies;
                state.outcome.tests.extend(outcome.tests);
                state.outcome.logs.extend(outcome.logs);
                json!({ "response": response_json(&outcome.response) })
            }
            other => return Err(format!("operasi host script tidak dikenal: {other}")),
        })
    })();
    match result {
        Ok(value) => value.to_string(),
        Err(message) => json!({ "__error": message }).to_string(),
    }
}

fn require_developer(state: &Inner, api: &str) -> Result<(), String> {
    if state.mode == ScriptMode::Developer {
        Ok(())
    } else {
        Err(format!(
            "{api} hanya tersedia di mode developer (Settings > Script mode); mode safe menolak akses file/env proses"
        ))
    }
}

/// Resolusi modul lokal: path persis, `+.js`, `/index.js`.
fn resolve_module_path(cwd: &str, path: &str) -> Option<PathBuf> {
    let base = resolve_path(cwd, path);
    let candidates = [
        base.clone(),
        base.with_extension("js"),
        base.join("index.js"),
    ];
    candidates.into_iter().find(|candidate| candidate.is_file())
}

fn resolve_path(cwd: &str, path: &str) -> PathBuf {
    let candidate = Path::new(path);
    if candidate.is_absolute() || cwd.is_empty() {
        candidate.to_path_buf()
    } else {
        Path::new(cwd).join(candidate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::models::Environment;
    use domain::scripting::Variable;

    fn run(script: &str, state: &mut ScriptState) -> ScriptOutcome {
        let mut request = ApiRequest::new("uji", Method::Get, "https://a.b/data");
        RquickJsScriptEngine.execute(
            script,
            ScriptPhase::Tests,
            &mut request,
            Some(&ApiResponse {
                status: 200,
                headers: vec![Header::new("Content-Type", "application/json")],
                body: r#"{"data":{"id":7,"nama":"sawit"},"items":[1,2]}"#.to_string(),
                duration_ms: 42,
                size_bytes: 40,
                timing: None,
            }),
            state,
            &ScriptHost::default(),
        )
    }

    #[test]
    fn vars_expect_dan_console() {
        let mut env = Environment::new("lokal");
        env.variables
            .insert("baseUrl".to_string(), "https://a.b".to_string());
        env.variables
            .insert("token".to_string(), "rahasia".to_string());
        env.secrets.push("token".to_string());
        let mut state = ScriptState {
            scopes: VariableScopes::from_environment(&env, vec![Variable::new("g", "1")]),
            ..ScriptState::default()
        };
        let outcome = run(
            "bru.setVar('id', res.body.data.id);\n\
             bru.setEnvVar('baru', 'x');\n\
             console.log('token', bru.getEnvVar('token'));\n\
             test('status ok', () => { expect(res.status).to.equal(200); });\n\
             test('body', () => {\n\
               expect(res.body.data.nama).to.equal('sawit');\n\
               expect(res.body.items).to.have.lengthOf(2);\n\
               expect(res.body.data).to.have.property('id', 7);\n\
               expect(res).to.have.status(200);\n\
               expect(res.responseTime).to.be.below(1000);\n\
               expect(bru.getVar('id')).to.equal('7');\n\
               expect(bru.getGlobalVar('g')).to.equal('1');\n\
               expect('halo sawit').to.include('sawit');\n\
               expect(true).to.be.true;\n\
               expect(res.body.data.id).to.exist;\n\
             });\n\
             test('gagal', () => { expect(res.status).to.equal(404); });",
            &mut state,
        );
        assert!(outcome.error.is_none(), "{outcome:?}");
        assert_eq!(outcome.tests.len(), 3);
        assert!(outcome.tests[0].passed && outcome.tests[1].passed);
        assert!(!outcome.tests[2].passed);
        assert_eq!(state.scopes.get_runtime("id").as_deref(), Some("7"));
        assert_eq!(state.scopes.get_env("baru").as_deref(), Some("x"));
        assert_eq!(outcome.logs, vec!["token ••••••"]);
    }

    #[test]
    fn cookies_oauth2_dan_kontrol_runner() {
        let mut state = ScriptState::default();
        state.oauth2_tokens.insert(
            "https://idp/token|client|client_credentials|".to_string(),
            "tok123".to_string(),
        );
        let outcome = run(
            "bru.cookies.set('https://a.b/', 'sesi', 'abc');\n\
             test('cookie', () => {\n\
               expect(bru.cookies.get('https://a.b/', 'sesi')).to.equal('abc');\n\
               expect(bru.cookies.jar().getCookies('https://a.b/')).to.have.lengthOf(1);\n\
             });\n\
             bru.cookies.delete('https://a.b/', 'sesi');\n\
             test('oauth2', () => {\n\
               expect(bru.oauth2.getToken()).to.equal('tok123');\n\
               expect(bru.cookies.get('https://a.b/', 'sesi')).to.be.undefined;\n\
             });\n\
             bru.setNextRequest('Lain');\n\
             bru.visualize('<h1>halo</h1>');",
            &mut state,
        );
        assert!(outcome.error.is_none(), "{outcome:?}");
        assert!(outcome.tests.iter().all(|test| test.passed), "{outcome:?}");
        assert_eq!(outcome.next_request.as_deref(), Some("Lain"));
        assert_eq!(outcome.visualize_html.as_deref(), Some("<h1>halo</h1>"));
        assert_eq!(state.cookies.cookies.len(), 0);
    }

    #[test]
    fn safe_mode_menolak_env_dan_fs_developer_mengizinkan() {
        let mut state = ScriptState::default();
        let outcome = run("bru.getProcessEnv('HOME');", &mut state);
        assert!(outcome
            .error
            .as_deref()
            .unwrap_or_default()
            .contains("developer"));
        let outcome = run("bru.fs.readFile('/etc/hostname');", &mut state);
        assert!(outcome.error.is_some());
        // Tidak ada require/process mentah di kedua mode.
        let outcome = run(
            "test('sandbox', () => { expect(typeof require).to.equal('undefined'); expect(typeof process).to.equal('undefined'); });",
            &mut state,
        );
        assert!(outcome.tests[0].passed, "{outcome:?}");

        state.mode = ScriptMode::Developer;
        std::env::set_var("NYAWIT_SCRIPT_TEST", "nilai-dev");
        let outcome = run(
            "test('dev', () => { expect(bru.getProcessEnv('NYAWIT_SCRIPT_TEST')).to.equal('nilai-dev'); expect(bru.cwd().length).to.be.above(0); });",
            &mut state,
        );
        assert!(outcome.tests[0].passed, "{outcome:?}");
    }

    #[test]
    fn require_local_dan_test_async() {
        let dir = std::env::temp_dir().join(format!("nyawit-lib-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("lib")).expect("dir");
        std::fs::write(
            dir.join("lib/helper.js"),
            "const base = require('./base'); module.exports = { double: (n) => base.add(n, n) };",
        )
        .expect("helper");
        std::fs::write(dir.join("lib/base.js"), "exports.add = (a, b) => a + b;").expect("base");
        // Safe mode menolak.
        let mut state = ScriptState {
            cwd: dir.display().to_string(),
            ..ScriptState::default()
        };
        let outcome = run("bru.requireLocal('./lib/helper');", &mut state);
        assert!(outcome.error.is_some(), "{outcome:?}");
        // Developer: requireLocal + cache + require relatif modul.
        state.mode = ScriptMode::Developer;
        let outcome = run(
            "const h = bru.requireLocal('./lib/helper');\n\
             const h2 = bru.importLocal('./lib/helper.js');\n\
             test('lib lokal', () => { expect(h.double(21)).to.equal(42); expect(h).to.equal(h2); });\n\
             test('async await', async () => { const v = await Promise.resolve(7); expect(v).to.equal(7); });\n\
             test('async timer', () => new Promise((resolve) => setTimeout(() => { expect(res.status).to.equal(200); resolve(); }, 5)));\n\
             test('async gagal', async () => { await Promise.resolve(); expect(1).to.equal(2); });",
            &mut state,
        );
        assert!(outcome.error.is_none(), "{outcome:?}");
        assert_eq!(outcome.tests.len(), 4, "{outcome:?}");
        for test in &outcome.tests {
            assert_eq!(test.passed, test.name != "async gagal", "{test:?}");
        }
        // Top-level await.
        let outcome = run(
            "const v = await Promise.resolve('siap'); bru.setVar('hasil', v);",
            &mut state,
        );
        assert!(outcome.error.is_none(), "{outcome:?}");
        assert_eq!(state.scopes.get_runtime("hasil").as_deref(), Some("siap"));
    }

    #[test]
    fn timeout_dan_mutasi_req() {
        let mut state = ScriptState {
            timeout_secs: 1,
            ..ScriptState::default()
        };
        let outcome = run("while (true) {}", &mut state);
        assert!(
            outcome
                .error
                .as_deref()
                .unwrap_or_default()
                .contains("timeout"),
            "{outcome:?}"
        );

        let mut request = ApiRequest::new("x", Method::Get, "https://a.b/lama");
        let outcome = RquickJsScriptEngine.execute(
            "req.setUrl('https://a.b/baru'); req.setMethod('POST'); req.setHeader('X-App', 'nyawit'); req.setBody({a: 1});",
            ScriptPhase::PreRequest,
            &mut request,
            None,
            &mut ScriptState::default(),
            &ScriptHost::default(),
        );
        assert!(outcome.error.is_none(), "{outcome:?}");
        assert_eq!(request.url, "https://a.b/baru");
        assert_eq!(request.method, Method::Post);
        assert_eq!(request.headers[0].name, "X-App");
        assert_eq!(request.body, RequestBody::Json("{\"a\":1}".to_string()));
    }

    #[test]
    fn send_request_mock_dan_callback() {
        let host = ScriptHost {
            send_request: Some(Rc::new(|request, _scopes| {
                Ok(ApiResponse {
                    status: 201,
                    headers: Vec::new(),
                    body: format!(r#"{{"url":"{}"}}"#, request.url),
                    duration_ms: 1,
                    size_bytes: 10,
                    timing: None,
                })
            })),
            ..ScriptHost::default()
        };
        let mut request = ApiRequest::new("x", Method::Get, "https://a.b/");
        let outcome = RquickJsScriptEngine.execute(
            "const res2 = bru.sendRequest({url: 'https://a.b/buat', method: 'POST', body: {x: 1}});\n\
             let viaCallback = null;\n\
             bru.sendRequest('https://a.b/lain', (err, r) => { viaCallback = r.status; });\n\
             test('sendRequest', () => {\n\
               expect(res2.status).to.equal(201);\n\
               expect(res2.body.url).to.equal('https://a.b/buat');\n\
               expect(viaCallback).to.equal(201);\n\
             });",
            ScriptPhase::PreRequest,
            &mut request,
            None,
            &mut ScriptState::default(),
            &host,
        );
        assert!(outcome.error.is_none(), "{outcome:?}");
        assert!(outcome.tests[0].passed, "{outcome:?}");
    }
}
