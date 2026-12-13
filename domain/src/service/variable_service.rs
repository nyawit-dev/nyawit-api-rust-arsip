//! `VariableService`: substitusi placeholder `{{variabel}}` dari
//! scope berlapis (runtime > folder > collection > environment >
//! global > dynamic) ke request, dynamic variable
//! (`{{$randomUUID}}` dst), dan prompt variable (`{{?nama}}`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::models::{prompt_variables_in, substitute_with, ApiRequest, Auth, Environment};
use crate::model::scripting::VariableScopes;
use crate::service::auth_service::AuthService;

#[derive(Debug, Default, Clone, Copy)]
pub struct VariableService;

impl VariableService {
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Ganti `{{kunci}}` pada satu teks; kunci tak dikenal dibiarkan.
    #[must_use]
    pub fn substitute(&self, input: &str, env: &Environment) -> String {
        crate::model::models::substitute(input, env)
    }

    /// Substitusi dengan scope berlapis + dynamic var + prompt.
    /// `prompt` dipanggil untuk `{{?nama}}`; `None` membiarkan
    /// placeholder apa adanya.
    pub fn substitute_scopes(
        &self,
        input: &str,
        scopes: &VariableScopes,
        prompt: &mut dyn FnMut(&str) -> Option<String>,
    ) -> String {
        substitute_with(input, &mut |name| resolve_name(name, scopes, prompt))
    }

    /// Siapkan request untuk dikirim: substitusi variabel environment.
    #[must_use]
    pub fn prepare_request(&self, request: &ApiRequest, env: &Environment) -> ApiRequest {
        request.with_environment(env)
    }

    /// Siapkan request dari collection: substitusi env + resolusi
    /// inherit (auth collection ikut disubstitusi variabel env).
    #[must_use]
    pub fn prepare_collection_request(
        &self,
        request: &ApiRequest,
        env: &Environment,
        collection_auth: Option<&Auth>,
    ) -> ApiRequest {
        let scopes = VariableScopes::from_environment(env, Vec::new());
        self.prepare_with_scopes(request, &scopes, collection_auth, &mut |_| None)
    }

    /// Siapkan request dengan scope berlapis + inherit auth +
    /// dynamic/prompt variable. Ini jalur scripting/runner.
    pub fn prepare_with_scopes(
        &self,
        request: &ApiRequest,
        scopes: &VariableScopes,
        collection_auth: Option<&Auth>,
        prompt: &mut dyn FnMut(&str) -> Option<String>,
    ) -> ApiRequest {
        let mut prepared = request.with_resolver(&mut |name| resolve_name(name, scopes, prompt));
        if matches!(prepared.auth, Auth::Inherit) {
            let resolved = AuthService.resolve_inherit(&prepared.auth, collection_auth);
            let mut carrier = prepared.clone();
            carrier.auth = resolved;
            prepared.auth = carrier
                .with_resolver(&mut |name| resolve_name(name, scopes, prompt))
                .auth;
        }
        prepared
    }

    /// Nama prompt variable di seluruh field request (untuk
    /// diminta sekali sebelum kirim/run).
    #[must_use]
    pub fn prompt_variables(&self, request: &ApiRequest) -> Vec<String> {
        let mut names = Vec::new();
        let mut collect = |text: &str| {
            for name in prompt_variables_in(text) {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        };
        collect(&request.url);
        for header in &request.headers {
            collect(&header.name);
            collect(&header.value);
        }
        for param in &request.query_params {
            collect(&param.key);
            collect(&param.value);
        }
        collect(&request.body.editor_text());
        names
    }
}

fn resolve_name(
    name: &str,
    scopes: &VariableScopes,
    prompt: &mut dyn FnMut(&str) -> Option<String>,
) -> Option<String> {
    if let Some(prompt_name) = name.strip_prefix('?') {
        let prompt_name = prompt_name.trim();
        // Nilai yang sudah ada di scope menang atas prompt.
        return scopes.get(prompt_name).or_else(|| prompt(prompt_name));
    }
    if name.starts_with('$') {
        // Variabel pengguna bernama $x tetap menang bila ada.
        return scopes.get(name).or_else(|| dynamic_variable(name));
    }
    scopes.get(name)
}

/// Dynamic variable ala Bruno/Postman. Setiap kemunculan
/// menghasilkan nilai baru.
#[must_use]
pub fn dynamic_variable(name: &str) -> Option<String> {
    match name {
        "$randomUUID" | "$guid" => Some(random_uuid()),
        "$randomInt" => Some((next_random() % 1001).to_string()),
        "$randomIP" => {
            let bytes = next_random().to_le_bytes();
            Some(format!(
                "{}.{}.{}.{}",
                bytes[0], bytes[1], bytes[2], bytes[3]
            ))
        }
        "$isoTimestamp" => Some(iso_timestamp_now()),
        "$timestamp" => Some(unix_now().to_string()),
        "$randomString" => Some(random_string(10)),
        _ => None,
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs().cast_signed())
}

/// ISO-8601 UTC dari unix timestamp (algoritma civil-from-days,
/// tanpa dependensi chrono di domain).
fn iso_timestamp_now() -> String {
    let secs = unix_now();
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (hour, minute, second) = (tod / 3600, (tod % 3600) / 60, tod % 60);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

static RANDOM_STATE: AtomicU64 = AtomicU64::new(0);

/// xorshift64* di-seed waktu + counter proses. Cukup untuk
/// dynamic variable (bukan kriptografi).
fn next_random() -> u64 {
    let mut state = RANDOM_STATE.load(Ordering::Relaxed);
    if state == 0 {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0x9e37_79b9_7f4a_7c15, |d| {
                (d.as_secs() << 32) ^ u64::from(d.subsec_nanos()) ^ 0x9e37_79b9_7f4a_7c15
            });
        state = seed | 1;
    }
    let mut x = state ^ state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    let next = x.wrapping_mul(0x2545_f491_4f6c_dd1d);
    RANDOM_STATE.store(next | 1, Ordering::Relaxed);
    next
}

fn random_uuid() -> String {
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&next_random().to_le_bytes());
    bytes[8..].copy_from_slice(&next_random().to_le_bytes());
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

fn random_string(len: usize) -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    (0..len)
        .map(|_| CHARS[(next_random() % CHARS.len() as u64) as usize] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::models::Method;
    use crate::model::scripting::Variable;

    #[test]
    fn dynamic_vars_dan_prompt() {
        let scopes = VariableScopes::default();
        let text = VariableService.substitute_scopes(
            "{{$randomUUID}} {{$guid}} {{$randomInt}} {{$randomIP}} {{$isoTimestamp}} {{$timestamp}} {{$randomString}}",
            &scopes,
            &mut |_| None,
        );
        let parts: Vec<&str> = text.split(' ').collect();
        assert_eq!(parts.len(), 7, "{text}");
        assert_eq!(parts[0].len(), 36);
        assert_eq!(&parts[0][14..15], "4");
        assert!(parts[2].parse::<u64>().expect("int") <= 1000);
        assert_eq!(parts[3].split('.').count(), 4);
        assert!(
            parts[4].ends_with('Z') && parts[4].contains('T'),
            "{}",
            parts[4]
        );
        assert!(parts[5].parse::<i64>().expect("ts") > 1_700_000_000);
        assert_eq!(parts[6].len(), 10);

        let prompted =
            VariableService.substitute_scopes("halo {{?nama}} {{?lain}}", &scopes, &mut |name| {
                (name == "nama").then(|| "Ringga".to_string())
            });
        assert_eq!(prompted, "halo Ringga {{?lain}}");
    }

    #[test]
    fn scope_dan_prompt_variables_request() {
        let mut scopes = VariableScopes {
            global: vec![Variable::new("host", "global.example")],
            environment: vec![Variable::new("host", "env.example")],
            ..VariableScopes::default()
        };
        scopes.set_runtime("token", "abc".to_string());
        let mut request = ApiRequest::new("x", Method::Get, "https://{{host}}/{{?id}}");
        request.headers.push(crate::model::models::Header::new(
            "Authorization",
            "Bearer {{token}}",
        ));
        assert_eq!(VariableService.prompt_variables(&request), vec!["id"]);
        let prepared = VariableService
            .prepare_with_scopes(&request, &scopes, None, &mut |_| Some("42".to_string()));
        assert_eq!(prepared.url, "https://env.example/42");
        assert_eq!(prepared.headers[0].value, "Bearer abc");
    }
}
