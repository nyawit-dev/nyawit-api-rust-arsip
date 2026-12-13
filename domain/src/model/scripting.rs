//! Model scripting `bru.*` (paritas Bruno): mode sandbox, variabel
//! ber-scope, fase script, dan hasil test.
//!
//! Urutan presedensi variabel (tertinggi dulu, mengikuti Bruno):
//! runtime (`bru.setVar`) > folder > collection > environment >
//! global > dynamic (`{{$randomUUID}}` dst). Variabel secret
//! ditandai `secret: true` dan dimask di UI/log lewat
//! [`VariableScopes::mask_secrets`].

use std::collections::BTreeMap;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::cookies::CookieJar;
use crate::models::{ApiRequest, ApiResponse, Environment};

/// Mode sandbox script. `Safe` (default): script hanya bisa memakai
/// API `bru.*` yang disediakan (variabel, cookie jar, `sendRequest`,
/// `runRequest`, test). `Developer`: tambahan akses file/env proses
/// HANYA lewat `bru.*` (`bru.getProcessEnv`, `bru.cwd`,
/// `bru.fs.readFile/writeFile/exists`) — tetap tidak ada
/// `require`/`process`/akses jaringan mentah di luar `bru.*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScriptMode {
    #[default]
    Safe,
    Developer,
}

impl ScriptMode {
    pub fn label(self) -> &'static str {
        match self {
            ScriptMode::Safe => "safe",
            ScriptMode::Developer => "developer",
        }
    }

    pub fn from_label(text: &str) -> Option<ScriptMode> {
        match text.trim().to_ascii_lowercase().as_str() {
            "safe" => Some(ScriptMode::Safe),
            "developer" | "dev" => Some(ScriptMode::Developer),
            _ => None,
        }
    }

    #[must_use]
    pub fn next(self) -> ScriptMode {
        match self {
            ScriptMode::Safe => ScriptMode::Developer,
            ScriptMode::Developer => ScriptMode::Safe,
        }
    }
}

/// Fase eksekusi script pada satu request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptPhase {
    PreRequest,
    PostResponse,
    Tests,
}

impl ScriptPhase {
    pub fn label(self) -> &'static str {
        match self {
            ScriptPhase::PreRequest => "pre-request",
            ScriptPhase::PostResponse => "post-response",
            ScriptPhase::Tests => "tests",
        }
    }
}

/// Satu variabel bernama; `secret` dimask di UI/log, `enabled`
/// false berarti diabaikan saat resolusi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variable {
    pub name: String,
    #[serde(default)]
    pub value: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub secret: bool,
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)] // tanda tangan serde skip_serializing_if
fn is_true(value: &bool) -> bool {
    *value
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}

impl Variable {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            secret: false,
            enabled: true,
        }
    }

    pub fn secret(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            secret: true,
            ..Self::new(name, value)
        }
    }

    /// Nilai untuk ditampilkan: secret selalu `••••••`.
    pub fn display_value(&self) -> &str {
        if self.secret {
            "••••••"
        } else {
            &self.value
        }
    }
}

fn find_var<'a>(vars: &'a [Variable], name: &str) -> Option<&'a Variable> {
    vars.iter()
        .rev()
        .find(|var| var.enabled && var.name == name)
}

fn set_var(vars: &mut Vec<Variable>, name: &str, value: String) {
    if let Some(existing) = vars.iter_mut().rev().find(|var| var.name == name) {
        existing.value = value;
        existing.enabled = true;
    } else {
        vars.push(Variable::new(name, value));
    }
}

fn delete_var(vars: &mut Vec<Variable>, name: &str) {
    vars.retain(|var| var.name != name);
}

/// Semua scope variabel yang hidup selama satu run/send.
/// Mutasi dari script (`bru.setEnvVar` dst) ditulis ke sini dan
/// berlaku untuk request berikutnya dalam run yang sama.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VariableScopes {
    pub global: Vec<Variable>,
    /// Variabel scope workspace (batch 7): di bawah environment,
    /// di atas global.
    pub workspace: Vec<Variable>,
    pub environment: Vec<Variable>,
    pub collection: Vec<Variable>,
    pub folder: Vec<Variable>,
    /// Variabel runtime (`bru.setVar` / `--var` CLI): presedensi
    /// tertinggi, tidak persisten.
    pub runtime: BTreeMap<String, String>,
}

impl VariableScopes {
    /// Scope dari environment aktif + variabel global settings.
    pub fn from_environment(env: &Environment, global: Vec<Variable>) -> Self {
        Self {
            global,
            environment: env
                .variables
                .iter()
                .map(|(name, value)| Variable {
                    name: name.clone(),
                    value: value.clone(),
                    secret: env.secrets.iter().any(|secret| secret == name),
                    enabled: true,
                })
                .collect(),
            ..Self::default()
        }
    }

    /// Resolusi presedensi runtime > folder > collection >
    /// environment > workspace > global. Dynamic var ditangani
    /// substitusi.
    pub fn get(&self, name: &str) -> Option<String> {
        if let Some(value) = self.runtime.get(name) {
            return Some(value.clone());
        }
        for scope in [
            &self.folder,
            &self.collection,
            &self.environment,
            &self.workspace,
            &self.global,
        ] {
            if let Some(var) = find_var(scope, name) {
                return Some(var.value.clone());
            }
        }
        None
    }

    pub fn get_runtime(&self, name: &str) -> Option<String> {
        self.runtime.get(name).cloned().or_else(|| self.get(name))
    }

    pub fn get_env(&self, name: &str) -> Option<String> {
        find_var(&self.environment, name).map(|var| var.value.clone())
    }

    pub fn get_collection(&self, name: &str) -> Option<String> {
        find_var(&self.collection, name).map(|var| var.value.clone())
    }

    pub fn get_folder(&self, name: &str) -> Option<String> {
        find_var(&self.folder, name).map(|var| var.value.clone())
    }

    pub fn get_workspace(&self, name: &str) -> Option<String> {
        find_var(&self.workspace, name).map(|var| var.value.clone())
    }

    pub fn set_workspace(&mut self, name: &str, value: String) {
        set_var(&mut self.workspace, name, value);
    }

    pub fn delete_workspace(&mut self, name: &str) {
        delete_var(&mut self.workspace, name);
    }

    pub fn get_global(&self, name: &str) -> Option<String> {
        find_var(&self.global, name).map(|var| var.value.clone())
    }

    pub fn set_runtime(&mut self, name: &str, value: String) {
        self.runtime.insert(name.to_string(), value);
    }

    pub fn delete_runtime(&mut self, name: &str) {
        self.runtime.remove(name);
    }

    pub fn set_env(&mut self, name: &str, value: String) {
        set_var(&mut self.environment, name, value);
    }

    pub fn delete_env(&mut self, name: &str) {
        delete_var(&mut self.environment, name);
    }

    pub fn set_collection(&mut self, name: &str, value: String) {
        set_var(&mut self.collection, name, value);
    }

    pub fn delete_collection(&mut self, name: &str) {
        delete_var(&mut self.collection, name);
    }

    pub fn set_folder(&mut self, name: &str, value: String) {
        set_var(&mut self.folder, name, value);
    }

    pub fn set_global(&mut self, name: &str, value: String) {
        set_var(&mut self.global, name, value);
    }

    pub fn delete_global(&mut self, name: &str) {
        delete_var(&mut self.global, name);
    }

    /// Nama variabel secret di semua scope (untuk masking log/UI).
    pub fn secret_values(&self) -> Vec<String> {
        let mut values = Vec::new();
        for scope in [
            &self.global,
            &self.workspace,
            &self.environment,
            &self.collection,
            &self.folder,
        ] {
            for var in scope
                .iter()
                .filter(|var| var.secret && !var.value.is_empty())
            {
                values.push(var.value.clone());
            }
        }
        values
    }

    /// Ganti nilai secret yang muncul di teks (log script, hasil
    /// test, cetakan CLI) dengan `••••••`.
    pub fn mask_secrets(&self, text: &str) -> String {
        let mut out = text.to_string();
        for value in self.secret_values() {
            out = out.replace(&value, "••••••");
        }
        out
    }
}

/// Hasil satu test/assertion (dari `test(...)` script maupun
/// assertion no-code).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    #[serde(default)]
    pub detail: String,
}

impl TestResult {
    pub fn pass(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            passed: true,
            detail: String::new(),
        }
    }

    pub fn fail(name: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            passed: false,
            detail: detail.into(),
        }
    }
}

/// Hasil menjalankan satu script (satu fase, satu sumber:
/// collection/folder/request).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScriptOutcome {
    pub tests: Vec<TestResult>,
    pub logs: Vec<String>,
    pub error: Option<String>,
    /// `bru.setNextRequest(nama)` — runner melompat ke request itu.
    pub next_request: Option<String>,
    /// `bru.skipRequest()` — request ini tidak dikirim.
    pub skip_request: bool,
    /// `bru.stopExecution()` — runner berhenti sesudah request ini.
    pub stop_execution: bool,
    /// `bru.visualize(html)` — HTML untuk tab Preview response.
    pub visualize_html: Option<String>,
}

impl ScriptOutcome {
    pub fn merge(&mut self, other: ScriptOutcome) {
        self.tests.extend(other.tests);
        self.logs.extend(other.logs);
        if self.error.is_none() {
            self.error = other.error;
        }
        if other.next_request.is_some() {
            self.next_request = other.next_request;
        }
        self.skip_request |= other.skip_request;
        self.stop_execution |= other.stop_execution;
        if other.visualize_html.is_some() {
            self.visualize_html = other.visualize_html;
        }
    }

    pub fn all_passed(&self) -> bool {
        self.error.is_none() && self.tests.iter().all(|test| test.passed)
    }
}

/// State yang dibawa antar fase/request selama script berjalan:
/// scope variabel, cookie jar, token `OAuth2` tersimpan, dan
/// konfigurasi sandbox.
#[derive(Debug, Clone)]
pub struct ScriptState {
    pub scopes: VariableScopes,
    pub cookies: CookieJar,
    /// Token `OAuth2` dari token store: kunci -> access token.
    pub oauth2_tokens: BTreeMap<String, String>,
    pub mode: ScriptMode,
    pub timeout_secs: u64,
    pub memory_limit_bytes: usize,
    /// Direktori kerja collection (untuk `bru.cwd()` developer).
    pub cwd: String,
}

impl Default for ScriptState {
    fn default() -> Self {
        Self {
            scopes: VariableScopes::default(),
            cookies: CookieJar::default(),
            oauth2_tokens: BTreeMap::new(),
            mode: ScriptMode::Safe,
            timeout_secs: 10,
            memory_limit_bytes: 32 * 1024 * 1024,
            cwd: String::new(),
        }
    }
}

/// Hasil `bru.runRequest(nama)`: response + state sesudah request
/// bersarang itu (variabel/cookie/test ikut terbawa balik).
pub struct RunRequestOutcome {
    pub response: ApiResponse,
    pub scopes: VariableScopes,
    pub cookies: CookieJar,
    pub tests: Vec<TestResult>,
    pub logs: Vec<String>,
}

/// Callback host yang disediakan runner (CLI/GUI/core) ke mesin
/// script. Sinkron: `bru.sendRequest`/`bru.runRequest` versi
/// sinkron (callback opsional dipanggil sebelum kembali).
/// Callback `bru.sendRequest`.
pub type SendRequestFn = Rc<dyn Fn(&ApiRequest, &VariableScopes) -> Result<ApiResponse, String>>;
/// Callback `bru.runRequest`.
pub type RunRequestFn =
    Rc<dyn Fn(&str, &VariableScopes, &CookieJar) -> Result<RunRequestOutcome, String>>;
/// Callback prompt variable `{{?nama}}`.
pub type PromptFn = Rc<dyn Fn(&str) -> Option<String>>;

#[derive(Clone, Default)]
pub struct ScriptHost {
    /// Kirim request ad-hoc dari `bru.sendRequest`.
    pub send_request: Option<SendRequestFn>,
    /// Jalankan request bernama dari collection (`bru.runRequest`).
    pub run_request: Option<RunRequestFn>,
    /// Minta nilai prompt variable `{{?nama}}` (CLI stdin / field GUI).
    pub prompt: Option<PromptFn>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presedensi_scope_runtime_tertinggi() {
        let mut scopes = VariableScopes {
            global: vec![Variable::new("x", "global")],
            workspace: vec![Variable::new("x", "workspace")],
            environment: vec![Variable::new("x", "env")],
            collection: vec![Variable::new("x", "collection")],
            folder: vec![Variable::new("x", "folder")],
            runtime: BTreeMap::new(),
        };
        assert_eq!(scopes.get("x").as_deref(), Some("folder"));
        scopes.folder.clear();
        assert_eq!(scopes.get("x").as_deref(), Some("collection"));
        scopes.collection.clear();
        assert_eq!(scopes.get("x").as_deref(), Some("env"));
        scopes.environment.clear();
        assert_eq!(scopes.get("x").as_deref(), Some("workspace"));
        scopes.workspace.clear();
        assert_eq!(scopes.get("x").as_deref(), Some("global"));
        scopes.set_runtime("x", "runtime".to_string());
        assert_eq!(scopes.get("x").as_deref(), Some("runtime"));
        assert_eq!(scopes.get_global("x").as_deref(), Some("global"));
    }

    #[test]
    fn secret_dimask() {
        let scopes = VariableScopes {
            environment: vec![Variable::secret("token", "rahasia123")],
            ..VariableScopes::default()
        };
        assert_eq!(
            scopes.mask_secrets("token=rahasia123 ok"),
            "token=•••••• ok"
        );
        assert_eq!(scopes.environment[0].display_value(), "••••••");
    }
}
