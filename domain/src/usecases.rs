//! Use case: aturan aplikasi murni di atas model domain.

use crate::assertions::{check_assertions, AssertionResult};
use crate::models::{ApiRequest, ApiResponse, Environment, HistoryEntry};

/// Siapkan request untuk dikirim: substitusi variabel environment.
#[must_use]
pub fn prepare_request(request: &ApiRequest, env: &Environment) -> ApiRequest {
    request.with_environment(env)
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
