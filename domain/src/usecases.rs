//! Use case: aturan aplikasi murni di atas model domain.

use crate::assertions::{check_assertions, AssertionResult};
use crate::models::{ApiRequest, ApiResponse, Auth, Environment, HistoryEntry};

/// Siapkan request untuk dikirim: substitusi variabel environment.
#[must_use]
pub fn prepare_request(request: &ApiRequest, env: &Environment) -> ApiRequest {
    request.with_environment(env)
}

/// Resolusi inherit: request `Auth::Inherit` memakai auth collection;
/// collection yang juga inherit (atau kosong) berarti tanpa auth.
#[must_use]
pub fn resolve_auth(request_auth: &Auth, collection_auth: Option<&Auth>) -> Auth {
    match request_auth {
        Auth::Inherit => match collection_auth {
            Some(Auth::Inherit) | None => Auth::None,
            Some(auth) => auth.clone(),
        },
        auth => auth.clone(),
    }
}

/// Siapkan request dari collection: substitusi env + resolusi inherit.
/// Auth collection ikut disubstitusi variabel environment.
#[must_use]
pub fn prepare_collection_request(
    request: &ApiRequest,
    env: &Environment,
    collection_auth: Option<&Auth>,
) -> ApiRequest {
    let mut prepared = request.with_environment(env);
    if matches!(prepared.auth, Auth::Inherit) {
        let resolved = resolve_auth(&prepared.auth, collection_auth);
        // Substitusi env pada auth collection lewat request boneka.
        let mut carrier = prepared.clone();
        carrier.auth = resolved;
        prepared.auth = carrier.with_environment(env).auth;
    }
    prepared
}

/// Nilai response terhadap assertion request-nya.
#[must_use]
pub fn evaluate(request: &ApiRequest, response: &ApiResponse) -> Vec<AssertionResult> {
    check_assertions(&request.assertions, response)
}

#[must_use]
pub fn all_passed(results: &[AssertionResult]) -> bool {
    results.iter().all(|r| r.passed)
}

/// Buat entri riwayat; `at` dari pemanggil (infrastruktur membaca jam).
#[must_use]
pub fn record_history(at: String, request: ApiRequest, response: &ApiResponse) -> HistoryEntry {
    HistoryEntry::new(at, request, response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Method;

    #[test]
    fn inherit_diresolusi_ke_collection() {
        let collection = Auth::Bearer {
            token: "{{token}}".to_string(),
        };
        assert_eq!(resolve_auth(&Auth::Inherit, Some(&collection)), collection);
        assert_eq!(resolve_auth(&Auth::Inherit, None), Auth::None);
        assert_eq!(
            resolve_auth(&Auth::Inherit, Some(&Auth::Inherit)),
            Auth::None
        );
        let own = Auth::Basic {
            username: "u".to_string(),
            password: "p".to_string(),
        };
        assert_eq!(resolve_auth(&own, Some(&collection)), own);

        let mut env = Environment::new("lokal");
        env.variables.insert("token".to_string(), "abc".to_string());
        let mut request = ApiRequest::new("x", Method::Get, "https://a.b");
        request.auth = Auth::Inherit;
        let prepared = prepare_collection_request(&request, &env, Some(&collection));
        assert_eq!(
            prepared.auth,
            Auth::Bearer {
                token: "abc".to_string()
            }
        );
    }
}
