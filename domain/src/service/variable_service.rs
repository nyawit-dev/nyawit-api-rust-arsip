//! `VariableService`: substitusi placeholder `{{variabel}}` dari
//! environment ke request (URL/header/params/auth/body).

use crate::model::models::{ApiRequest, Auth, Environment};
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
        let mut prepared = request.with_environment(env);
        if matches!(prepared.auth, Auth::Inherit) {
            let resolved = AuthService.resolve_inherit(&prepared.auth, collection_auth);
            // Substitusi env pada auth collection lewat request boneka.
            let mut carrier = prepared.clone();
            carrier.auth = resolved;
            prepared.auth = carrier.with_environment(env).auth;
        }
        prepared
    }
}
