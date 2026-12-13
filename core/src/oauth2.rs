//! Pengambilan token `OAuth2` di core: client-credentials dan password
//! langsung ke token endpoint, authorization-code ditukar dari code
//! hasil paste browser, implicit memakai access token hasil paste.
//! Token disimpan di token store lokal (`oauth2-tokens.json`) dan
//! di-refresh otomatis saat kedaluwarsa atau ditolak (401).

use domain::auth::{
    oauth2_authorize_url, oauth2_token_body, oauth2_token_key, parse_oauth2_token_response,
    OAuth2Token, OAuth2TokenRecord,
};
use domain::models::{Auth, OAuth2Grant, Settings};

use crate::engine::EngineError;
use crate::storage::Storage;
use crate::tls::build_client;

/// POST ke token endpoint. `code` untuk tukar authorization code,
/// `refresh_token` untuk refresh; selain itu grant dari field auth.
pub async fn fetch_token(
    auth: &Auth,
    settings: &Settings,
    code: Option<&str>,
    refresh_token: Option<&str>,
) -> Result<OAuth2Token, EngineError> {
    let Auth::OAuth2 {
        token_url,
        client_id,
        client_secret,
        ..
    } = auth
    else {
        return Err(EngineError::Config("auth bukan OAuth2".to_string()));
    };
    if token_url.is_empty() {
        return Err(EngineError::Config("OAuth2: token_url kosong".to_string()));
    }
    let host = domain::cookies::split_url(token_url).map(|(_, host, _)| host);
    let client = build_client(settings, host.as_deref())?;
    let mut builder = client
        .post(token_url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Accept", "application/json")
        .body(oauth2_token_body(auth, code, refresh_token));
    if !client_secret.is_empty() {
        builder = builder.basic_auth(client_id, Some(client_secret));
    }
    let response = builder.send().await?;
    let status = response.status().as_u16();
    let text = response.text().await?;
    parse_oauth2_token_response(&text)
        .map_err(|message| EngineError::Config(format!("token endpoint HTTP {status}: {message}")))
}

/// Pastikan ada access token yang bisa dipakai; ambil/refresh bila
/// perlu dan simpan ke token store. `force` melewati token tersimpan
/// (dipakai engine sesudah 401).
pub async fn ensure_access_token(
    auth: &Auth,
    settings: &Settings,
    storage: Option<&Storage>,
    force: bool,
) -> Result<Option<String>, EngineError> {
    let Auth::OAuth2 {
        grant,
        access_token,
        refresh_token,
        authorization_code,
        ..
    } = auth
    else {
        return Ok(None);
    };
    let now = crate::now_unix();
    let key = oauth2_token_key(auth);
    let stored = storage
        .and_then(|storage| storage.load_oauth2_tokens().ok())
        .unwrap_or_default()
        .into_iter()
        .find(|record| record.key == key);

    if !force {
        if let Some(record) = &stored {
            if record.is_fresh(now) {
                return Ok(Some(record.access_token.clone()));
            }
        }
        if !access_token.is_empty() {
            return Ok(Some(access_token.clone()));
        }
    }

    // Urutan usaha: refresh -> tukar code -> grant langsung.
    let refresh_candidate = stored
        .as_ref()
        .map(|record| record.refresh_token.clone())
        .filter(|token| !token.is_empty())
        .or_else(|| {
            if refresh_token.is_empty() {
                None
            } else {
                Some(refresh_token.clone())
            }
        });
    let mut last_error: Option<EngineError> = None;
    if let Some(refresh) = &refresh_candidate {
        match fetch_token(auth, settings, None, Some(refresh)).await {
            Ok(token) => return Ok(Some(save_token(storage, &key, token, refresh))),
            Err(error) => last_error = Some(error),
        }
    }
    if !authorization_code.is_empty() {
        match fetch_token(auth, settings, Some(authorization_code), None).await {
            Ok(token) => return Ok(Some(save_token(storage, &key, token, ""))),
            Err(error) => last_error = Some(error),
        }
    }
    match grant {
        OAuth2Grant::ClientCredentials | OAuth2Grant::Password => {
            let token = fetch_token(auth, settings, None, None).await?;
            Ok(Some(save_token(storage, &key, token, "")))
        }
        OAuth2Grant::AuthorizationCode | OAuth2Grant::Implicit => {
            if let Some(error) = last_error {
                return Err(error);
            }
            let url = oauth2_authorize_url(auth, "nyawit").unwrap_or_default();
            Err(EngineError::Config(format!(
                "OAuth2 {}: buka URL otorisasi di browser lalu tempel {} ke field auth. URL: {url}",
                grant.label(),
                if *grant == OAuth2Grant::Implicit {
                    "access_token"
                } else {
                    "authorization_code"
                }
            )))
        }
    }
}

fn save_token(
    storage: Option<&Storage>,
    key: &str,
    token: OAuth2Token,
    previous_refresh: &str,
) -> String {
    let access_token = token.access_token.clone();
    if let Some(storage) = storage {
        let record = OAuth2TokenRecord {
            key: key.to_string(),
            access_token: token.access_token,
            refresh_token: if token.refresh_token.is_empty() {
                previous_refresh.to_string()
            } else {
                token.refresh_token
            },
            expires_at_unix: token.expires_in.map(|seconds| crate::now_unix() + seconds),
        };
        let _ = storage.upsert_oauth2_token(record);
    }
    access_token
}
