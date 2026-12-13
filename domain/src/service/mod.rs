//! Domain service: aturan bisnis murni yang tidak melekat pada satu
//! model (signing auth, substitusi variabel, assertion, encoding,
//! import/export Postman, tokenizer JSON).
//!
//! Setara kelas `*Service` di Kotlin. Karena tidak punya state,
//! service di sini unit struct (`AuthService`, `VariableService`,
//! `AssertionService`) yang mendelegasikan ke fungsi bebas di
//! submodulnya — di Rust fungsi bebas memang idiomatik, struct
//! service memberi nama/titik injeksi yang eksplisit untuk DI.

pub mod assertion_service;
pub mod assertions;
pub mod auth;
pub mod auth_service;
pub mod encoding;
pub mod highlight;
pub mod ntlm;
pub mod postman;
pub mod postman_script;
pub mod variable_service;

pub use assertion_service::AssertionService;
pub use auth_service::AuthService;
pub use variable_service::VariableService;
