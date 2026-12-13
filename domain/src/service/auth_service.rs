//! `AuthService`: domain service untuk signing/apply auth.
//!
//! Di Kotlin ini kelas `@Inject constructor()` berisi aturan murni;
//! di Rust cukup struct tanpa state (unit struct) dengan method —
//! fungsi bebas di `super::auth` tetap ada sebagai implementasinya,
//! service ini pintu masuk bernama yang dipakai use case/DI.

use crate::model::models::{ApiRequest, Auth};
use crate::service::auth::{apply_auth, apply_auth_with_context, AppliedAuth, AuthContext};

#[derive(Debug, Default, Clone, Copy)]
pub struct AuthService;

impl AuthService {
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Terapkan auth request (header/query hasil signing).
    #[must_use]
    pub fn apply(&self, request: &ApiRequest) -> AppliedAuth {
        apply_auth(request)
    }

    /// Terapkan auth dengan konteks handshake (Digest/NTLM/OAuth2).
    #[must_use]
    pub fn apply_with_context(&self, request: &ApiRequest, context: &AuthContext) -> AppliedAuth {
        apply_auth_with_context(request, context)
    }

    /// Resolusi `Auth::Inherit`: pakai auth collection; collection
    /// yang juga inherit (atau kosong) berarti tanpa auth.
    #[must_use]
    pub fn resolve_inherit(&self, request_auth: &Auth, collection_auth: Option<&Auth>) -> Auth {
        match request_auth {
            Auth::Inherit => match collection_auth {
                Some(Auth::Inherit) | None => Auth::None,
                Some(auth) => auth.clone(),
            },
            auth => auth.clone(),
        }
    }
}
