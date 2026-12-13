//! Cookie jar murni (RFC 6265 subset): parse `Set-Cookie`, simpan per
//! domain/path, dan hasilkan header `Cookie` untuk request berikutnya.
//! Persistensi file ada di core; logika pencocokan di sini agar teruji
//! tanpa jaringan.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    /// Domain pemilik, huruf kecil, tanpa titik di depan.
    pub domain: String,
    /// `true` bila cookie hanya untuk host persis (tanpa atribut Domain).
    #[serde(default)]
    pub host_only: bool,
    #[serde(default = "default_path")]
    pub path: String,
    #[serde(default)]
    pub secure: bool,
    #[serde(default)]
    pub http_only: bool,
    /// Kedaluwarsa sebagai unix timestamp; `None` = cookie sesi.
    #[serde(default)]
    pub expires_unix: Option<i64>,
}

fn default_path() -> String {
    "/".to_string()
}

impl Cookie {
    pub fn new(
        name: impl Into<String>,
        value: impl Into<String>,
        domain: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            domain: domain.into().trim_start_matches('.').to_ascii_lowercase(),
            host_only: false,
            path: default_path(),
            secure: false,
            http_only: false,
            expires_unix: None,
        }
    }

    fn is_expired(&self, now_unix: i64) -> bool {
        self.expires_unix.is_some_and(|expires| expires <= now_unix)
    }

    fn matches(&self, scheme: &str, host: &str, path: &str, now_unix: i64) -> bool {
        if self.is_expired(now_unix) {
            return false;
        }
        if self.secure && scheme != "https" {
            return false;
        }
        let host = host.to_ascii_lowercase();
        let domain_ok = if self.host_only {
            host == self.domain
        } else {
            host == self.domain || host.ends_with(&format!(".{}", self.domain))
        };
        if !domain_ok {
            return false;
        }
        // RFC 6265 path-match: sama persis, atau prefix yang berakhir
        // dengan '/', atau karakter berikutnya '/'.
        let cookie_path = if self.path.is_empty() {
            "/"
        } else {
            &self.path
        };
        path == cookie_path
            || (path.starts_with(cookie_path)
                && (cookie_path.ends_with('/')
                    || path.as_bytes().get(cookie_path.len()) == Some(&b'/')))
    }
}

/// Kumpulan cookie persisten (`~/.nyawit-api/cookies.json` di core).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CookieJar {
    #[serde(default)]
    pub cookies: Vec<Cookie>,
}

impl CookieJar {
    /// Terima satu header `Set-Cookie` dari response untuk URL request.
    /// Mengembalikan `true` bila cookie diterima (atau menghapus yang
    /// kedaluwarsa). Atribut Domain yang bukan suffix host ditolak.
    pub fn store_set_cookie(&mut self, header: &str, request_url: &str, now_unix: i64) -> bool {
        let Some((scheme, host, request_path)) = split_url(request_url) else {
            return false;
        };
        let _ = scheme;
        let mut parts = header.split(';');
        let Some(first) = parts.next() else {
            return false;
        };
        let Some((name, value)) = first.split_once('=') else {
            return false;
        };
        let name = name.trim().to_string();
        if name.is_empty() {
            return false;
        }
        let mut cookie = Cookie {
            name,
            value: value.trim().trim_matches('"').to_string(),
            domain: host.clone(),
            host_only: true,
            path: default_cookie_path(&request_path),
            secure: false,
            http_only: false,
            expires_unix: None,
        };
        let mut max_age: Option<i64> = None;
        for attribute in parts {
            let attribute = attribute.trim();
            let (key, attr_value) = match attribute.split_once('=') {
                Some((k, v)) => (k.trim().to_ascii_lowercase(), v.trim().to_string()),
                None => (attribute.to_ascii_lowercase(), String::new()),
            };
            match key.as_str() {
                "domain" => {
                    let domain = attr_value.trim_start_matches('.').to_ascii_lowercase();
                    if domain.is_empty()
                        || !(host == domain || host.ends_with(&format!(".{domain}")))
                    {
                        return false;
                    }
                    cookie.domain = domain;
                    cookie.host_only = false;
                }
                "path" => {
                    if attr_value.starts_with('/') {
                        cookie.path = attr_value;
                    }
                }
                "secure" => cookie.secure = true,
                "httponly" => cookie.http_only = true,
                "max-age" => max_age = attr_value.parse::<i64>().ok(),
                "expires" => cookie.expires_unix = parse_http_date(&attr_value),
                _ => {}
            }
        }
        if let Some(seconds) = max_age {
            cookie.expires_unix = Some(now_unix + seconds);
        }
        self.cookies.retain(|existing| {
            !(existing.name == cookie.name
                && existing.domain == cookie.domain
                && existing.path == cookie.path)
        });
        if cookie.is_expired(now_unix) {
            return true;
        }
        self.cookies.push(cookie);
        true
    }

    /// Header `Cookie` untuk URL, atau `None` bila tidak ada yang cocok.
    /// Cookie path terpanjang dikirim duluan (urutan RFC 6265).
    pub fn cookie_header(&self, url: &str, now_unix: i64) -> Option<String> {
        let (scheme, host, path) = split_url(url)?;
        let mut matching: Vec<&Cookie> = self
            .cookies
            .iter()
            .filter(|cookie| cookie.matches(&scheme, &host, &path, now_unix))
            .collect();
        if matching.is_empty() {
            return None;
        }
        matching.sort_by_key(|cookie| std::cmp::Reverse(cookie.path.len()));
        Some(
            matching
                .iter()
                .map(|cookie| format!("{}={}", cookie.name, cookie.value))
                .collect::<Vec<_>>()
                .join("; "),
        )
    }

    /// Tambah/ganti cookie manual (GUI/CLI CRUD).
    pub fn upsert(&mut self, cookie: Cookie) {
        self.cookies.retain(|existing| {
            !(existing.name == cookie.name
                && existing.domain == cookie.domain
                && existing.path == cookie.path)
        });
        self.cookies.push(cookie);
    }

    pub fn delete(&mut self, domain: &str, name: &str, path: &str) -> bool {
        let before = self.cookies.len();
        self.cookies.retain(|cookie| {
            !(cookie.domain.eq_ignore_ascii_case(domain)
                && cookie.name == name
                && cookie.path == path)
        });
        self.cookies.len() != before
    }

    /// Hapus semua cookie, atau hanya satu domain bila diberikan.
    pub fn clear(&mut self, domain: Option<&str>) -> usize {
        let before = self.cookies.len();
        match domain {
            Some(domain) => self
                .cookies
                .retain(|cookie| !cookie.domain.eq_ignore_ascii_case(domain)),
            None => self.cookies.clear(),
        }
        before - self.cookies.len()
    }

    pub fn purge_expired(&mut self, now_unix: i64) {
        self.cookies.retain(|cookie| !cookie.is_expired(now_unix));
    }
}

/// Pecah URL menjadi (scheme, host, path). Port dan userinfo dibuang.
#[must_use]
pub fn split_url(url: &str) -> Option<(String, String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let (authority, path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let host = if let Some(stripped) = authority.strip_prefix('[') {
        stripped.split(']').next().unwrap_or(stripped).to_string()
    } else {
        authority
            .split(':')
            .next()
            .unwrap_or(authority)
            .to_ascii_lowercase()
    };
    if host.is_empty() {
        return None;
    }
    let path = path.split(['?', '#']).next().unwrap_or("/").to_string();
    Some((
        scheme,
        host,
        if path.is_empty() {
            "/".to_string()
        } else {
            path
        },
    ))
}

fn default_cookie_path(request_path: &str) -> String {
    if !request_path.starts_with('/') {
        return "/".to_string();
    }
    match request_path.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(index) => request_path[..index].to_string(),
    }
}

/// Parse tanggal HTTP (IMF-fixdate, mis. `Wed, 21 Oct 2015 07:28:00 GMT`)
/// menjadi unix timestamp, tanpa crate tanggal di domain.
#[must_use]
pub fn parse_http_date(text: &str) -> Option<i64> {
    let cleaned = text.replace(',', " ");
    let fields: Vec<&str> = cleaned.split_whitespace().collect();
    // [hari, tanggal, bulan, tahun, jam, GMT] atau varian RFC 850/asctime
    // disederhanakan: cari pola tanggal-bulan-tahun-jam di mana pun.
    let month = |name: &str| -> Option<i64> {
        Some(match name.get(..3)?.to_ascii_lowercase().as_str() {
            "jan" => 1,
            "feb" => 2,
            "mar" => 3,
            "apr" => 4,
            "may" => 5,
            "jun" => 6,
            "jul" => 7,
            "aug" => 8,
            "sep" => 9,
            "oct" => 10,
            "nov" => 11,
            "dec" => 12,
            _ => return None,
        })
    };
    let mut day = None;
    let mut month_value = None;
    let mut year = None;
    let mut time = None;
    for field in &fields {
        if field.contains(':') {
            time = Some(*field);
        } else if let Some(m) = month(field) {
            month_value = Some(m);
        } else if let Ok(number) = field.parse::<i64>() {
            if number > 31 {
                year = Some(if number < 100 { number + 2000 } else { number });
            } else if day.is_none() {
                day = Some(number);
            }
        }
    }
    let (day, month_value, year, time) = (day?, month_value?, year?, time?);
    let mut time_parts = time.split(':');
    let hour: i64 = time_parts.next()?.parse().ok()?;
    let minute: i64 = time_parts.next()?.parse().ok()?;
    let second: i64 = time_parts.next().unwrap_or("0").parse().ok()?;
    Some(days_from_civil(year, month_value, day) * 86_400 + hour * 3_600 + minute * 60 + second)
}

/// Hari sejak epoch untuk tanggal sipil (algoritma Howard Hinnant).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = (month + 9) % 12;
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_cookie_dan_kirim_otomatis_per_domain() {
        let mut jar = CookieJar::default();
        assert!(jar.store_set_cookie(
            "sesi=abc; Path=/; HttpOnly",
            "https://api.example.com/login",
            1_000
        ));
        assert!(jar.store_set_cookie(
            "tema=gelap; Domain=example.com; Path=/",
            "https://api.example.com/login",
            1_000
        ));
        // Host-only tidak bocor ke subdomain lain, Domain=example.com iya.
        let header = jar
            .cookie_header("https://www.example.com/", 1_001)
            .expect("header");
        assert_eq!(header, "tema=gelap");
        let header = jar
            .cookie_header("https://api.example.com/data", 1_001)
            .expect("header");
        assert!(header.contains("sesi=abc"));
        assert!(header.contains("tema=gelap"));
        assert!(jar.cookie_header("https://lain.id/", 1_001).is_none());
    }

    #[test]
    fn domain_asing_ditolak_secure_dan_kedaluwarsa() {
        let mut jar = CookieJar::default();
        assert!(!jar.store_set_cookie("x=1; Domain=jahat.id", "https://example.com/", 0));
        assert!(jar.store_set_cookie("aman=1; Secure; Path=/", "https://example.com/", 0));
        assert!(jar.cookie_header("http://example.com/", 1).is_none());
        assert!(jar.cookie_header("https://example.com/", 1).is_some());
        // Max-Age=0 menghapus cookie lama.
        assert!(jar.store_set_cookie("aman=; Max-Age=0; Path=/", "https://example.com/", 2));
        assert!(jar.cookie_header("https://example.com/", 3).is_none());
    }

    #[test]
    fn expires_http_date_dan_path() {
        assert_eq!(
            parse_http_date("Wed, 21 Oct 2015 07:28:00 GMT"),
            Some(1_445_412_480)
        );
        let mut jar = CookieJar::default();
        assert!(jar.store_set_cookie("dalam=1; Path=/api", "https://example.com/api/login", 0));
        assert!(jar.cookie_header("https://example.com/web", 1).is_none());
        assert!(jar
            .cookie_header("https://example.com/api/data", 1)
            .is_some());
        assert!(jar.cookie_header("https://example.com/apix", 1).is_none());
    }

    #[test]
    fn crud_jar() {
        let mut jar = CookieJar::default();
        jar.upsert(Cookie::new("a", "1", "example.com"));
        jar.upsert(Cookie::new("b", "2", "example.com"));
        jar.upsert(Cookie::new("a", "9", "example.com"));
        assert_eq!(jar.cookies.len(), 2);
        assert!(jar.delete("example.com", "a", "/"));
        assert_eq!(jar.clear(Some("example.com")), 1);
        assert_eq!(jar.cookies.len(), 0);
    }
}
