//! Menerapkan auth ke request: header Authorization / API key.
//! Murni dan teruji — core tinggal memakai hasilnya.

use crate::encoding::append_query_param;
use crate::models::{ApiKeyPlacement, ApiRequest, Auth, Header};

/// Hasil penerapan auth: header tambahan + URL akhir (API key query).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedAuth {
    pub headers: Vec<Header>,
    pub url: String,
}

#[must_use]
pub fn apply_auth(request: &ApiRequest) -> AppliedAuth {
    let mut headers = Vec::new();
    let mut url = request.url.clone();
    match &request.auth {
        Auth::None => {}
        Auth::Bearer { token } => {
            if !token.is_empty() {
                headers.push(Header::new("Authorization", format!("Bearer {token}")));
            }
        }
        Auth::Basic { username, password } => {
            let encoded = base64_encode(format!("{username}:{password}").as_bytes());
            headers.push(Header::new("Authorization", format!("Basic {encoded}")));
        }
        Auth::ApiKey {
            key,
            value,
            placement,
        } => match placement {
            ApiKeyPlacement::Header => headers.push(Header::new(key.clone(), value.clone())),
            ApiKeyPlacement::Query => url = append_query_param(&url, key, value),
        },
    }
    AppliedAuth { headers, url }
}

/// Base64 standar (RFC 4648) tanpa dependensi tambahan.
#[must_use]
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        out.push(TABLE[(b[0] >> 2) as usize] as char);
        out.push(TABLE[(((b[0] & 0x03) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(((b[1] & 0x0f) << 2) | (b[2] >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(b[2] & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Method;

    #[test]
    fn bearer_menjadi_header() {
        let mut req = ApiRequest::new("x", Method::Get, "https://a.b");
        req.auth = Auth::Bearer {
            token: "abc123".to_string(),
        };
        let applied = apply_auth(&req);
        assert_eq!(applied.headers[0].name, "Authorization");
        assert_eq!(applied.headers[0].value, "Bearer abc123");
        assert_eq!(applied.url, "https://a.b");
    }

    #[test]
    fn basic_base64_benar() {
        assert_eq!(base64_encode(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64_encode(b"a"), "YQ==");
        assert_eq!(base64_encode(b"ab"), "YWI=");
        let mut req = ApiRequest::new("x", Method::Get, "https://a.b");
        req.auth = Auth::Basic {
            username: "user".to_string(),
            password: "pass".to_string(),
        };
        assert_eq!(apply_auth(&req).headers[0].value, "Basic dXNlcjpwYXNz");
    }

    #[test]
    fn api_key_header_dan_query() {
        let mut req = ApiRequest::new("x", Method::Get, "https://a.b/p?x=1");
        req.auth = Auth::ApiKey {
            key: "X-Api-Key".to_string(),
            value: "k 1".to_string(),
            placement: ApiKeyPlacement::Header,
        };
        assert_eq!(apply_auth(&req).headers[0].name, "X-Api-Key");
        req.auth = Auth::ApiKey {
            key: "api_key".to_string(),
            value: "k 1".to_string(),
            placement: ApiKeyPlacement::Query,
        };
        let applied = apply_auth(&req);
        assert_eq!(applied.headers.len(), 0);
        assert_eq!(applied.url, "https://a.b/p?x=1&api_key=k+1");
    }
}
