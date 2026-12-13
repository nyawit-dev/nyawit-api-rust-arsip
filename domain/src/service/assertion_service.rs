//! `AssertionService`: menilai response terhadap assertion request.

use crate::model::models::{ApiRequest, ApiResponse};
use crate::service::assertions::{check_assertions, AssertionResult};

#[derive(Debug, Default, Clone, Copy)]
pub struct AssertionService;

impl AssertionService {
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    #[must_use]
    pub fn evaluate(&self, request: &ApiRequest, response: &ApiResponse) -> Vec<AssertionResult> {
        check_assertions(&request.assertions, response)
    }

    #[must_use]
    pub fn all_passed(&self, results: &[AssertionResult]) -> bool {
        results.iter().all(|r| r.passed)
    }
}
