//! Use case: alur aplikasi di atas contract + service.
//!
//! Pola yang sama seperti repo Kotlin pengguna: satu struct per
//! use case (`SendRequestUseCase`, `RunCollectionUseCase`,
//! `ImportCollectionUseCase`, `ExportCollectionUseCase`,
//! `ManageCookiesUseCase`, `ManageCollectionsUseCase`,
//! `ManageEnvironmentsUseCase`, `ManageHistoryUseCase`,
//! `ManageSettingsUseCase`), dependensi (contract) diinjeksi lewat
//! `new()` — setara constructor injection `@Inject` — dan operasi
//! utamanya `execute()` — setara `operator fun invoke()`.
//!
//! Fungsi bebas lama di bawah dipertahankan sebagai delegasi tipis
//! ke service agar pemanggil lama tidak berubah perilaku.

pub mod execute_script;
pub mod import_export;
pub mod manage_cookies;
pub mod manage_data;
pub mod run_collection;
pub mod send_request;

pub use execute_script::ExecuteScriptUseCase;
pub use import_export::{ExportCollectionUseCase, ImportCollectionUseCase};
pub use manage_cookies::{CookieCommand, CookieOutcome, ManageCookiesUseCase};
pub use manage_data::{
    ManageCollectionsUseCase, ManageEnvironmentsUseCase, ManageHistoryUseCase,
    ManageSettingsUseCase,
};
pub use run_collection::RunCollectionUseCase;
pub use send_request::SendRequestUseCase;

use crate::model::models::{ApiRequest, ApiResponse, Auth, Environment, HistoryEntry};
use crate::service::assertions::AssertionResult;
use crate::service::{AssertionService, AuthService, VariableService};

/// Siapkan request untuk dikirim: substitusi variabel environment.
#[must_use]
pub fn prepare_request(request: &ApiRequest, env: &Environment) -> ApiRequest {
    VariableService.prepare_request(request, env)
}

/// Resolusi inherit: request `Auth::Inherit` memakai auth collection;
/// collection yang juga inherit (atau kosong) berarti tanpa auth.
#[must_use]
pub fn resolve_auth(request_auth: &Auth, collection_auth: Option<&Auth>) -> Auth {
    AuthService.resolve_inherit(request_auth, collection_auth)
}

/// Siapkan request dari collection: substitusi env + resolusi inherit.
/// Auth collection ikut disubstitusi variabel environment.
#[must_use]
pub fn prepare_collection_request(
    request: &ApiRequest,
    env: &Environment,
    collection_auth: Option<&Auth>,
) -> ApiRequest {
    VariableService.prepare_collection_request(request, env, collection_auth)
}

/// Nilai response terhadap assertion request-nya.
#[must_use]
pub fn evaluate(request: &ApiRequest, response: &ApiResponse) -> Vec<AssertionResult> {
    AssertionService.evaluate(request, response)
}

#[must_use]
pub fn all_passed(results: &[AssertionResult]) -> bool {
    AssertionService.all_passed(results)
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
