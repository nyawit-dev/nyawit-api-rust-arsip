//! `ManageCookiesUseCase`: CRUD cookie jar lewat contract
//! `CookieRepository` yang diinjeksi (setara use case Kotlin
//! dengan `CookieRepository` di constructor).

use crate::contract::{CookieRepository, RepositoryError};
use crate::model::cookies::{Cookie, CookieJar};

/// Perintah cookie; satu `execute()` untuk semua operasi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CookieCommand {
    List,
    Clear {
        domain: Option<String>,
    },
    Add {
        cookie: Cookie,
    },
    Delete {
        domain: String,
        name: String,
        path: String,
    },
}

/// Hasil perintah cookie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CookieOutcome {
    Listed(CookieJar),
    Cleared(usize),
    Added,
    Deleted(bool),
}

#[derive(Debug, Clone)]
pub struct ManageCookiesUseCase<R: CookieRepository> {
    cookies: R,
}

impl<R: CookieRepository> ManageCookiesUseCase<R> {
    pub fn new(cookies: R) -> Self {
        Self { cookies }
    }

    pub fn load(&self) -> Result<CookieJar, RepositoryError> {
        self.cookies.load_cookies()
    }

    pub fn save(&self, jar: &CookieJar) -> Result<(), RepositoryError> {
        self.cookies.save_cookies(jar)
    }

    pub fn execute(&self, command: CookieCommand) -> Result<CookieOutcome, RepositoryError> {
        let mut jar = self.cookies.load_cookies()?;
        match command {
            CookieCommand::List => Ok(CookieOutcome::Listed(jar)),
            CookieCommand::Clear { domain } => {
                let removed = jar.clear(domain.as_deref());
                self.cookies.save_cookies(&jar)?;
                Ok(CookieOutcome::Cleared(removed))
            }
            CookieCommand::Add { cookie } => {
                jar.upsert(cookie);
                self.cookies.save_cookies(&jar)?;
                Ok(CookieOutcome::Added)
            }
            CookieCommand::Delete { domain, name, path } => {
                let removed = jar.delete(&domain, &name, &path);
                self.cookies.save_cookies(&jar)?;
                Ok(CookieOutcome::Deleted(removed))
            }
        }
    }
}
