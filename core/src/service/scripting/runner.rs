//! Runner scripting: menjalankan request/collection dengan script
//! pre/post/tests, assertion no-code, scope variabel berlapis,
//! dynamic/prompt variable, dan kontrol runner
//! (`bru.setNextRequest`/`skipRequest`/`stopExecution`/
//! `runRequest`).
//!
//! Urutan inheritance (paritas Bruno):
//! - pre-request: collection -> folder -> request, lalu substitusi
//!   variabel (jadi `bru.setVar` di pre-request berlaku ke request);
//! - post-response, assertions, tests: request -> folder ->
//!   collection.
//!
//! Sinkron: pengiriman HTTP async dijalankan di thread terpisah
//! dengan runtime tokio sendiri, jadi aman dipanggil dari CLI,
//! thread latar GUI, maupun dari dalam script (`bru.sendRequest`).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use domain::contract::ScriptEngine;
use domain::models::{ApiRequest, ApiResponse, Collection, Environment, Settings};
use domain::scripting::{
    PromptFn, RunRequestOutcome, ScriptHost, ScriptOutcome, ScriptPhase, ScriptState, TestResult,
    VariableScopes,
};
use domain::service::assertions::check_assertions;
use domain::service::VariableService;

use super::RquickJsScriptEngine;
use crate::repository::storage::Storage;

/// Pengirim HTTP sinkron yang bisa diinjeksi (mock di test).
pub type SyncSender =
    Arc<dyn Fn(&ApiRequest, &Settings) -> Result<ApiResponse, String> + Send + Sync>;

/// Hasil satu request yang dijalankan dengan scripting.
#[derive(Debug, Clone)]
pub struct ScriptedResult {
    /// Request sesudah substitusi variabel (yang benar-benar dikirim).
    pub request: ApiRequest,
    pub response: Option<ApiResponse>,
    pub tests: Vec<TestResult>,
    pub logs: Vec<String>,
    pub visualize_html: Option<String>,
    pub skipped: bool,
    pub stopped: bool,
    pub next_request: Option<String>,
    pub error: Option<String>,
}

impl ScriptedResult {
    pub fn all_passed(&self) -> bool {
        self.error.is_none() && self.tests.iter().all(|test| test.passed)
    }
}

/// Runner dengan mesin `QuickJS` + pengirim HTTP + storage opsional
/// (cookie jar & token `OAuth2` persisten).
#[derive(Clone)]
pub struct ScriptedRunner {
    engine: RquickJsScriptEngine,
    sender: SyncSender,
    storage: Option<Storage>,
}

impl Default for ScriptedRunner {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ScriptedRunner {
    pub fn new(storage: Option<Storage>) -> Self {
        Self {
            engine: RquickJsScriptEngine::new(),
            sender: Arc::new(blocking_send),
            storage,
        }
    }

    /// Runner dengan pengirim kustom (mock/local di test).
    pub fn with_sender(storage: Option<Storage>, sender: SyncSender) -> Self {
        Self {
            engine: RquickJsScriptEngine::new(),
            sender,
            storage,
        }
    }

    pub fn engine(&self) -> RquickJsScriptEngine {
        self.engine
    }

    /// State awal dari settings + environment + collection:
    /// scope global/environment/collection terisi, cookie jar dan
    /// token `OAuth2` dimuat dari storage bila ada.
    pub fn initial_state(
        &self,
        settings: &Settings,
        env: &Environment,
        collection: Option<&Collection>,
        cwd: &str,
    ) -> ScriptState {
        self.initial_state_with_workspace(settings, env, collection, cwd, &[])
    }

    /// Seperti `initial_state` + variabel scope workspace.
    pub fn initial_state_with_workspace(
        &self,
        settings: &Settings,
        env: &Environment,
        collection: Option<&Collection>,
        cwd: &str,
        workspace_variables: &[domain::scripting::Variable],
    ) -> ScriptState {
        let mut scopes = VariableScopes::from_environment(env, settings.global_variables.clone());
        scopes.workspace = workspace_variables.to_vec();
        if let Some(collection) = collection {
            scopes.collection.clone_from(&collection.variables);
        }
        let cookies = self
            .storage
            .as_ref()
            .and_then(|storage| storage.load_cookies().ok())
            .unwrap_or_default();
        let oauth2_tokens = self
            .storage
            .as_ref()
            .and_then(|storage| storage.load_oauth2_tokens().ok())
            .map_or_default(|records| {
                records
                    .into_iter()
                    .map(|record| (record.key, record.access_token))
                    .collect::<BTreeMap<_, _>>()
            });
        ScriptState {
            scopes,
            cookies,
            oauth2_tokens,
            mode: settings.script_mode,
            timeout_secs: settings.script_timeout_secs,
            cwd: cwd.to_string(),
            ..ScriptState::default()
        }
    }

    fn persist_cookies(&self, state: &ScriptState) {
        if let Some(storage) = &self.storage {
            let _ = storage.save_cookies(&state.cookies);
        }
    }

    fn reload_cookies(&self, state: &mut ScriptState) {
        // Mesin HTTP menyimpan Set-Cookie ke file yang sama;
        // muat ulang agar perubahan script tidak menimpa itu.
        if let Some(storage) = &self.storage {
            if let Ok(jar) = storage.load_cookies() {
                state.cookies = jar;
            }
        }
    }

    /// Jalankan satu request (GUI send / CLI send). `state` dibawa
    /// antar request oleh pemanggil run; untuk send tunggal buat
    /// lewat `initial_state`.
    #[allow(clippy::too_many_arguments)]
    pub fn run_single(
        &self,
        request: &ApiRequest,
        collection: Option<&Collection>,
        settings: &Settings,
        state: &mut ScriptState,
        prompt: &PromptFn,
    ) -> ScriptedResult {
        self.run_single_depth(request, collection, settings, state, prompt, 0)
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn run_single_depth(
        &self,
        request: &ApiRequest,
        collection: Option<&Collection>,
        settings: &Settings,
        state: &mut ScriptState,
        prompt: &PromptFn,
        depth: usize,
    ) -> ScriptedResult {
        // Rantai folder akar->daun: variabel digabung (daun menang
        // karena find_var mencari dari belakang).
        let folders: Vec<domain::models::Folder> = collection.map_or_else(Vec::new, |c| {
            c.folder_chain(request)
                .into_iter()
                .cloned()
                .collect::<Vec<_>>()
        });
        state.scopes.folder = folders
            .iter()
            .flat_map(|folder| folder.variables.iter().cloned())
            .collect();

        let host = self.make_host(collection, settings, prompt, depth);
        let mut working = request.clone();
        let mut outcome = ScriptOutcome::default();

        // Pre-request: collection -> folder akar..daun -> request.
        let mut pre_scripts: Vec<&str> = Vec::new();
        if let Some(collection) = collection {
            pre_scripts.push(collection.pre_request_script.as_str());
        }
        pre_scripts.extend(folders.iter().map(|f| f.pre_request_script.as_str()));
        pre_scripts.push(request.pre_request_script.as_str());
        let pre_scripts: Vec<&str> = pre_scripts
            .into_iter()
            .filter(|script| !script.trim().is_empty())
            .collect();
        for script in pre_scripts {
            let phase_outcome = self.engine.execute(
                script,
                ScriptPhase::PreRequest,
                &mut working,
                None,
                state,
                &host,
            );
            let failed = phase_outcome.error.is_some();
            outcome.merge(phase_outcome);
            if failed || outcome.skip_request || outcome.stop_execution {
                break;
            }
        }
        self.persist_cookies(state);

        if outcome.skip_request || outcome.error.is_some() {
            return ScriptedResult {
                request: working,
                response: None,
                tests: outcome.tests,
                logs: outcome.logs,
                visualize_html: outcome.visualize_html,
                skipped: outcome.skip_request,
                stopped: outcome.stop_execution,
                next_request: outcome.next_request,
                error: outcome.error,
            };
        }

        // Substitusi scope + dynamic + prompt, sesudah pre-request
        // agar variabel yang diset script ikut terpakai.
        let prompt_cache: Rc<RefCell<BTreeMap<String, Option<String>>>> =
            Rc::new(RefCell::new(BTreeMap::new()));
        let prompt_for_prepare = prompt.clone();
        let cache_for_prepare = prompt_cache.clone();
        // Header warisan collection/folder digabung di bawah
        // header request (request menang per nama); auth inherit
        // dari folder terdalam/collection.
        if let Some(collection) = collection {
            let inherited = collection.inherited_headers(&working);
            for header in inherited.into_iter().rev() {
                if !working
                    .headers
                    .iter()
                    .any(|h| h.name.eq_ignore_ascii_case(&header.name))
                {
                    working.headers.insert(0, header);
                }
            }
        }
        let inherited_auth = collection.map(|c| c.inherited_auth(&working));
        let prepared = VariableService.prepare_with_scopes(
            &working,
            &state.scopes,
            inherited_auth.as_ref(),
            &mut move |name| {
                if let Some(cached) = cache_for_prepare.borrow().get(name) {
                    return cached.clone();
                }
                let value = prompt_for_prepare(name);
                cache_for_prepare
                    .borrow_mut()
                    .insert(name.to_string(), value.clone());
                value
            },
        );

        let response = match (self.sender)(&prepared, settings) {
            Ok(response) => response,
            Err(error) => {
                return ScriptedResult {
                    request: prepared,
                    response: None,
                    tests: outcome.tests,
                    logs: outcome.logs,
                    visualize_html: outcome.visualize_html,
                    skipped: false,
                    stopped: outcome.stop_execution,
                    next_request: outcome.next_request,
                    error: Some(state.scopes.mask_secrets(&error)),
                };
            }
        };
        self.reload_cookies(state);

        // Post-response: request -> folder daun..akar -> collection.
        let mut post_request = prepared.clone();
        let mut post_scripts: Vec<&str> = vec![request.post_response_script.as_str()];
        post_scripts.extend(
            folders
                .iter()
                .rev()
                .map(|f| f.post_response_script.as_str()),
        );
        if let Some(collection) = collection {
            post_scripts.push(collection.post_response_script.as_str());
        }
        let post_scripts: Vec<&str> = post_scripts
            .into_iter()
            .filter(|script| !script.trim().is_empty())
            .collect();
        for script in post_scripts {
            let phase_outcome = self.engine.execute(
                script,
                ScriptPhase::PostResponse,
                &mut post_request,
                Some(&response),
                state,
                &host,
            );
            outcome.merge(phase_outcome);
        }

        // Assertion no-code: request -> folder daun..akar -> collection.
        let mut assertion_sets: Vec<&[domain::Assertion]> = vec![&request.assertions];
        for folder in folders.iter().rev() {
            assertion_sets.push(&folder.assertions);
        }
        if let Some(collection) = collection {
            assertion_sets.push(&collection.assertions);
        }
        for assertions in assertion_sets {
            for result in check_assertions(assertions, &response) {
                outcome.tests.push(TestResult {
                    name: state.scopes.mask_secrets(&result.description),
                    passed: result.passed,
                    detail: state.scopes.mask_secrets(&result.detail),
                });
            }
        }

        // Tests script: request -> folder daun..akar -> collection.
        let mut test_scripts: Vec<&str> = vec![request.tests_script.as_str()];
        test_scripts.extend(folders.iter().rev().map(|f| f.tests_script.as_str()));
        if let Some(collection) = collection {
            test_scripts.push(collection.tests_script.as_str());
        }
        let test_scripts: Vec<&str> = test_scripts
            .into_iter()
            .filter(|script| !script.trim().is_empty())
            .collect();
        for script in test_scripts {
            let phase_outcome = self.engine.execute(
                script,
                ScriptPhase::Tests,
                &mut post_request,
                Some(&response),
                state,
                &host,
            );
            outcome.merge(phase_outcome);
        }
        self.persist_cookies(state);

        ScriptedResult {
            request: prepared,
            response: Some(response),
            tests: outcome.tests,
            logs: outcome.logs,
            visualize_html: outcome.visualize_html,
            skipped: false,
            stopped: outcome.stop_execution,
            next_request: outcome.next_request,
            error: outcome.error,
        }
    }

    /// Jalankan collection berurutan dengan kontrol runner:
    /// `setNextRequest` melompat, `skipRequest` melewati,
    /// `stopExecution` berhenti. Callback dipanggil per request.
    /// `true` bila semua test/assertion lulus dan tidak ada error.
    pub fn run_collection<F>(
        &self,
        collection: &Collection,
        settings: &Settings,
        state: &mut ScriptState,
        prompt: &PromptFn,
        mut on_result: F,
    ) -> bool
    where
        F: FnMut(&ScriptedResult),
    {
        let mut all_passed = true;
        let mut index = 0usize;
        let mut steps = 0usize;
        // Batas langkah anti-loop setNextRequest bolak-balik.
        let max_steps = collection.requests.len().saturating_mul(10).max(100);
        while index < collection.requests.len() && steps < max_steps {
            steps += 1;
            let request = &collection.requests[index];
            let result = self.run_single(request, Some(collection), settings, state, prompt);
            if !result.skipped {
                all_passed &= result.all_passed();
            }
            let stopped = result.stopped;
            let next = result.next_request.clone();
            on_result(&result);
            if stopped {
                break;
            }
            if let Some(name) = next {
                if let Some(position) = collection
                    .requests
                    .iter()
                    .position(|candidate| candidate.name == name)
                {
                    index = position;
                } else {
                    all_passed = false;
                    break;
                }
            } else {
                index += 1;
            }
        }
        if steps >= max_steps {
            all_passed = false;
        }
        all_passed
    }

    /// Jalankan rencana runner (pilihan/urutan/tag/data file dari
    /// `domain::runner::plan_runs`) dengan delay + bail + stop
    /// flag; callback per hasil. Mengembalikan laporan lengkap.
    #[allow(clippy::too_many_arguments)]
    pub fn run_plan<F>(
        &self,
        collection: &Collection,
        config: &domain::RunnerConfig,
        plan: &[domain::PlannedRun],
        settings: &Settings,
        state: &mut ScriptState,
        prompt: &PromptFn,
        stop: &std::sync::atomic::AtomicBool,
        mut on_result: F,
    ) -> domain::RunReport
    where
        F: FnMut(&ScriptedResult, &domain::PlannedRun),
    {
        let mut report = domain::RunReport {
            collection: collection.name.clone(),
            records: Vec::new(),
        };
        let mut index = 0usize;
        let mut steps = 0usize;
        let max_steps = plan.len().saturating_mul(10).max(100);
        while index < plan.len() && steps < max_steps {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            steps += 1;
            let planned = &plan[index];
            for (key, value) in &planned.data {
                state.scopes.set_runtime(key, value.clone());
            }
            let result =
                self.run_single(&planned.request, Some(collection), settings, state, prompt);
            let passed = result.skipped || result.all_passed();
            report.records.push(domain::RunRecord {
                name: result.request.name.clone(),
                method: result.request.method.to_string(),
                url: result.request.url.clone(),
                iteration: planned.iteration,
                status: result.response.as_ref().map(|response| response.status),
                duration_ms: result
                    .response
                    .as_ref()
                    .map_or(0, |response| response.duration_ms),
                passed: !result.skipped && result.all_passed(),
                skipped: result.skipped,
                error: result.error.clone(),
                tests: result.tests.clone(),
            });
            let stopped = result.stopped;
            let next = result.next_request.clone();
            on_result(&result, planned);
            if stopped || (config.bail && !passed) {
                break;
            }
            if config.delay_ms > 0 && index + 1 < plan.len() {
                std::thread::sleep(std::time::Duration::from_millis(config.delay_ms));
            }
            if let Some(name) = next {
                if let Some(position) = plan
                    .iter()
                    .position(|candidate| candidate.request.name == name)
                {
                    index = position;
                } else {
                    break;
                }
            } else {
                index += 1;
            }
        }
        report
    }

    fn make_host(
        &self,
        collection: Option<&Collection>,
        settings: &Settings,
        prompt: &PromptFn,
        depth: usize,
    ) -> ScriptHost {
        let sender = self.sender.clone();
        let settings_for_send = settings.clone();
        let collection_auth = collection.map(|c| c.auth.clone());
        let send_request = Rc::new(move |request: &ApiRequest, scopes: &VariableScopes| {
            let prepared = VariableService.prepare_with_scopes(
                request,
                scopes,
                collection_auth.as_ref(),
                &mut |_| None,
            );
            sender(&prepared, &settings_for_send)
        });

        let run_request = collection.map(|collection| {
            let runner = self.clone();
            let collection = collection.clone();
            let settings = settings.clone();
            let prompt = prompt.clone();
            Rc::new(
                move |name: &str,
                      scopes: &VariableScopes,
                      cookies: &domain::cookies::CookieJar|
                      -> Result<RunRequestOutcome, String> {
                    if depth >= 5 {
                        return Err("bru.runRequest bersarang terlalu dalam (maks 5)".to_string());
                    }
                    let target = collection
                        .requests
                        .iter()
                        .find(|candidate| candidate.name == name)
                        .ok_or_else(|| format!("bru.runRequest: request '{name}' tidak ada"))?
                        .clone();
                    let mut nested_state = ScriptState {
                        scopes: scopes.clone(),
                        cookies: cookies.clone(),
                        mode: settings.script_mode,
                        timeout_secs: settings.script_timeout_secs,
                        ..ScriptState::default()
                    };
                    let result = runner.run_single_depth(
                        &target,
                        Some(&collection),
                        &settings,
                        &mut nested_state,
                        &prompt,
                        depth + 1,
                    );
                    let response = result.response.ok_or_else(|| {
                        result
                            .error
                            .clone()
                            .unwrap_or_else(|| "request bersarang dilewati".to_string())
                    })?;
                    Ok(RunRequestOutcome {
                        response,
                        scopes: nested_state.scopes,
                        cookies: nested_state.cookies,
                        tests: result.tests,
                        logs: result.logs,
                    })
                },
            )
                as Rc<
                    dyn Fn(
                        &str,
                        &VariableScopes,
                        &domain::cookies::CookieJar,
                    ) -> Result<RunRequestOutcome, String>,
                >
        });

        ScriptHost {
            send_request: Some(send_request),
            run_request,
            prompt: Some(prompt.clone()),
        }
    }
}

/// Kirim HTTP sinkron: thread baru + runtime tokio sendiri agar
/// aman dari konteks async mana pun (termasuk di dalam script).
fn blocking_send(request: &ApiRequest, settings: &Settings) -> Result<ApiResponse, String> {
    let request = request.clone();
    let settings = settings.clone();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?;
        runtime
            .block_on(crate::transport::engine::send_with_settings(
                &request, &settings,
            ))
            .map_err(|error| error.to_string())
    })
    .join()
    .map_err(|_| "thread pengiriman HTTP panik".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::models::{Folder, Method};
    use domain::scripting::Variable;

    fn mock_sender() -> SyncSender {
        Arc::new(|request, _settings| {
            Ok(ApiResponse {
                status: 200,
                headers: Vec::new(),
                body: format!(r#"{{"url":"{}"}}"#, request.url),
                duration_ms: 1,
                size_bytes: 10,
            })
        })
    }

    fn request(name: &str, url: &str) -> ApiRequest {
        ApiRequest::new(name, Method::Get, url)
    }

    #[test]
    fn inheritance_dan_urutan_script() {
        let mut collection = Collection {
            name: "uji".to_string(),
            variables: vec![Variable::new("host", "collection.example")],
            pre_request_script: "bru.setVar('urutan', 'collection');".to_string(),
            tests_script: "test('collection tests', () => { expect(bru.getVar('urutan')).to.equal('collection>folder>request'); });".to_string(),
            folders: vec![Folder {
                name: "Folder".to_string(),
                variables: vec![Variable::new("host", "folder.example")],
                pre_request_script:
                    "bru.setVar('urutan', bru.getVar('urutan') + '>folder');".to_string(),
                ..Folder::default()
            }],
            ..Collection::default()
        };
        let mut req = request("satu", "https://{{host}}/{{urutan}}");
        req.folder = Some("Folder".to_string());
        req.pre_request_script =
            "bru.setVar('urutan', bru.getVar('urutan') + '>request');".to_string();
        req.tests_script =
            "test('request tests', () => { expect(res.status).to.equal(200); });".to_string();
        collection.requests.push(req);

        let runner = ScriptedRunner::with_sender(None, mock_sender());
        let settings = Settings::default();
        let env = Environment::new("lokal");
        let mut state = runner.initial_state(&settings, &env, Some(&collection), "");
        let prompt: PromptFn = Rc::new(|_| None);
        let mut results = Vec::new();
        let passed = runner.run_collection(&collection, &settings, &mut state, &prompt, |result| {
            results.push(result.clone());
        });
        assert!(passed, "{results:?}");
        // Folder var menang atas collection var; urutan pre-request
        // collection>folder>request terlihat di URL tersubstitusi.
        assert_eq!(
            results[0].request.url,
            "https://folder.example/collection>folder>request"
        );
        assert_eq!(results[0].tests.len(), 2);
    }

    #[test]
    fn kontrol_runner_skip_next_stop_run_request() {
        let mut pertama = request("pertama", "https://a.b/1");
        pertama.pre_request_script =
            "const r = bru.runRequest('pembantu'); bru.setVar('dariPembantu', r.body.url); bru.setNextRequest('ketiga');"
                .to_string();
        pertama.tests_script =
            "test('runRequest', () => { expect(bru.getVar('dariPembantu')).to.include('pembantu'); });"
                .to_string();
        let mut kedua = request("kedua", "https://a.b/2");
        kedua.pre_request_script = "bru.skipRequest();".to_string();
        let mut ketiga = request("ketiga", "https://a.b/3");
        ketiga.post_response_script = "bru.stopExecution();".to_string();
        let pembantu = request("pembantu", "https://a.b/pembantu");
        let collection = Collection {
            name: "uji".to_string(),
            requests: vec![pertama, kedua, ketiga, pembantu],
            ..Collection::default()
        };
        let runner = ScriptedRunner::with_sender(None, mock_sender());
        let settings = Settings::default();
        let mut state =
            runner.initial_state(&settings, &Environment::new("x"), Some(&collection), "");
        let prompt: PromptFn = Rc::new(|_| None);
        let mut names = Vec::new();
        let passed = runner.run_collection(&collection, &settings, &mut state, &prompt, |result| {
            names.push(result.request.name.clone());
        });
        assert!(passed, "{names:?}");
        // pertama -> lompat ketiga -> stop; kedua & pembantu (sebagai
        // langkah utama) tidak dijalankan.
        assert_eq!(names, vec!["pertama", "ketiga"]);
    }

    #[test]
    fn prompt_dan_dynamic_di_runner() {
        let req = request("x", "https://a.b/{{?id}}/{{$randomUUID}}");
        let runner = ScriptedRunner::with_sender(None, mock_sender());
        let settings = Settings::default();
        let mut state = runner.initial_state(&settings, &Environment::new("x"), None, "");
        let prompt: PromptFn = Rc::new(|name| (name == "id").then(|| "42".to_string()));
        let result = runner.run_single(&req, None, &settings, &mut state, &prompt);
        assert!(result.all_passed(), "{result:?}");
        assert!(result.request.url.starts_with("https://a.b/42/"));
        assert_eq!(result.request.url.len(), "https://a.b/42/".len() + 36);
    }
}
