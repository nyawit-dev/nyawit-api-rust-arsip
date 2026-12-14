//! Modul: `codec` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EditorView {
    pub fn build_request(&self) -> ApiRequest {
        let params = parse_key_value_lines(&self.params_text);
        let mut request = ApiRequest::new(
            self.name.clone(),
            self.method,
            join_query(&self.url, &params),
        );
        request.query_params = params;
        for line in self.headers_text.lines() {
            if let Some((name, value)) = line.split_once(':') {
                if !name.trim().is_empty() {
                    request.headers.push(Header::new(name.trim(), value.trim()));
                }
            }
        }
        request.auth = self.build_auth();
        request.body = self.build_body();
        request.pre_request_script =
            compose_pre_request_script(&self.vars_text, &self.pre_script_text);
        request
            .post_response_script
            .clone_from(&self.post_script_text);
        request.tests_script.clone_from(&self.tests_script_text);
        request.assertions = domain::assertions_from_lines(&self.assertions_text);
        request.folder.clone_from(&self.folder);
        request.docs.clone_from(&self.docs_text);
        request.tags = normalize_tags(&self.tags_text);
        request.settings = settings_from_text(&self.settings_text);
        request.examples.clone_from(&self.examples);
        request.kind = self.kind;
        request.grpc.clone_from(&self.grpc);
        request
    }
    pub(crate) fn build_auth(&self) -> Auth {
        auth_from_lines(self.auth_kind.kind_name(), &self.auth_text)
    }
    pub(crate) fn build_body(&self) -> RequestBody {
        match self.body_kind {
            BodyKind::None => RequestBody::None,
            BodyKind::Json => {
                if self.body_text.trim().is_empty() {
                    RequestBody::None
                } else {
                    RequestBody::Json(self.body_text.clone())
                }
            }
            BodyKind::Raw => RequestBody::Raw {
                content_type: self.raw_content_type.clone(),
                text: self.body_text.clone(),
            },
            BodyKind::Form => RequestBody::FormUrlEncoded(parse_key_value_lines(&self.body_text)),
            BodyKind::Multipart => RequestBody::Multipart(
                parse_key_value_lines(&self.body_text)
                    .into_iter()
                    .map(|row| {
                        let mut field = match row.value.strip_prefix('@') {
                            Some(path) => FormField::file(row.key, path),
                            None => FormField::text(row.key, row.value),
                        };
                        field.enabled = row.enabled;
                        field
                    })
                    .collect(),
            ),
            BodyKind::GraphQl => {
                let (query, variables) = match self.body_text.split_once("---variables---") {
                    Some((q, v)) => (q.trim().to_string(), v.trim().to_string()),
                    None => (self.body_text.clone(), String::new()),
                };
                RequestBody::GraphQl { query, variables }
            }
            BodyKind::Xml => RequestBody::Xml(self.body_text.clone()),
            BodyKind::Soap => {
                let (action, envelope) = match self.body_text.split_once("---envelope---") {
                    Some((head, envelope)) => {
                        let action = head
                            .lines()
                            .find_map(|line| {
                                line.trim()
                                    .strip_prefix("SOAPAction:")
                                    .map(|value| value.trim().to_string())
                            })
                            .unwrap_or_default();
                        (action, envelope.trim().to_string())
                    }
                    None => (String::new(), self.body_text.clone()),
                };
                RequestBody::Soap { action, envelope }
            }
            BodyKind::Sparql => RequestBody::Sparql(self.body_text.clone()),
            BodyKind::Binary => RequestBody::Binary {
                path: self.body_text.trim().to_string(),
                content_type: self.raw_content_type.clone(),
            },
        }
    }
    pub(crate) fn json_status(&self) -> Option<Result<(), String>> {
        match self.body_kind {
            BodyKind::Json => Some(domain::validate_json(&self.body_text)),
            _ => None,
        }
    }
}

/// Marker blok variabel tab Vars di pre-request script.
/// Domain belum punya field variabel per-request, jadi Vars
/// dipersist di snapshot request sebagai blok `bru.setVar`
/// ter-marker di awal pre-request script: saat Kirim blok ini
/// berjalan sebelum substitusi `{{variabel}}` (semantik
/// `vars:pre-request` Bruno, presedensi runtime tertinggi),
/// dan saat request dimuat blok diekstrak kembali ke tab Vars
/// sehingga tab Script tidak menampilkannya.
pub(crate) const VARS_BLOCK_START: &str =
    "// nyawit:vars-pre-request (tab Vars, jangan edit manual)";
pub(crate) const VARS_BLOCK_END: &str = "// nyawit:vars-end";

/// Gabung teks tab Vars + script pengguna menjadi satu
/// pre-request script snapshot. Baris nonaktif (`# nama=nilai`)
/// ikut tersimpan sebagai komentar `//~` agar tidak hilang
/// saat simpan/muat.
pub(crate) fn compose_pre_request_script(vars_text: &str, script: &str) -> String {
    let rows = parse_key_value_lines(vars_text);
    let rows: Vec<_> = rows.iter().filter(|row| !row.key.is_empty()).collect();
    if rows.is_empty() {
        return script.to_string();
    }
    let mut out = String::from(VARS_BLOCK_START);
    for row in rows {
        let call = format!(
            "bru.setVar({}, {});",
            serde_json::to_string(&row.key).unwrap_or_else(|_| "\"\"".to_string()),
            serde_json::to_string(&row.value).unwrap_or_else(|_| "\"\"".to_string()),
        );
        out.push('\n');
        if row.enabled {
            out.push_str(&call);
        } else {
            out.push_str("//~ ");
            out.push_str(&call);
        }
    }
    out.push('\n');
    out.push_str(VARS_BLOCK_END);
    if !script.trim().is_empty() {
        out.push('\n');
        out.push_str(script);
    }
    out
}

/// Pisah pre-request script snapshot menjadi (teks tab Vars,
/// script pengguna). Tanpa blok marker, script utuh dan Vars
/// kosong; `bru.setVar` manual pengguna tidak disentuh.
pub(crate) fn split_pre_request_script(script: &str) -> (String, String) {
    let mut lines = script.lines();
    if lines.next().map(str::trim) != Some(VARS_BLOCK_START) {
        return (String::new(), script.to_string());
    }
    let mut vars = Vec::new();
    let mut rest = Vec::new();
    let mut in_block = true;
    for line in lines {
        if in_block && line.trim() == VARS_BLOCK_END {
            in_block = false;
            continue;
        }
        if in_block {
            if let Some((name, value, enabled)) = parse_vars_block_line(line) {
                vars.push(if enabled {
                    format!("{name}={value}")
                } else {
                    format!("# {name}={value}")
                });
            }
        } else {
            rest.push(line);
        }
    }
    if in_block {
        return (String::new(), script.to_string());
    }
    (vars.join("\n"), rest.join("\n"))
}

fn parse_vars_block_line(line: &str) -> Option<(String, String, bool)> {
    let trimmed = line.trim();
    let (enabled, call) = match trimmed.strip_prefix("//~") {
        Some(rest) => (false, rest.trim()),
        None => (true, trimmed),
    };
    let args = call.strip_prefix("bru.setVar(")?.strip_suffix(");")?.trim();
    let (name_json, value_json) = split_json_args(args)?;
    let name: String = serde_json::from_str(name_json.trim()).ok()?;
    let value: String = serde_json::from_str(value_json.trim()).ok()?;
    Some((name, value, enabled))
}

/// Pisah dua argumen JSON string pada koma di luar string.
fn split_json_args(args: &str) -> Option<(&str, &str)> {
    let mut in_string = false;
    let mut escaped = false;
    for (index, ch) in args.char_indices() {
        match ch {
            _ if escaped => escaped = false,
            '\\' if in_string => escaped = true,
            '"' => in_string = !in_string,
            ',' if !in_string => return Some((&args[..index], &args[index + 1..])),
            _ => {}
        }
    }
    None
}

pub(crate) fn settings_to_text(settings: &RequestSettings) -> String {
    format!(
        "timeout={}\nmax_redirects={}\nfollow_redirects={}\nfollow_auth_redirect={}\nurl_encoding={}",
        settings
            .timeout_secs
            .map_or_default(|value| value.to_string()),
        settings
            .max_redirects
            .map_or_default(|value| value.to_string()),
        settings
            .follow_redirects
            .map_or_default(|value| value.to_string()),
        settings.follow_auth_redirect,
        settings.url_encoding
    )
}

pub(crate) fn settings_from_text(text: &str) -> RequestSettings {
    let mut settings = RequestSettings::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "timeout" => settings.timeout_secs = value.parse().ok(),
            "max_redirects" => settings.max_redirects = value.parse().ok(),
            "follow_redirects" => settings.follow_redirects = value.parse().ok(),
            "follow_auth_redirect" => {
                settings.follow_auth_redirect = value.parse().unwrap_or(false);
            }
            "url_encoding" => settings.url_encoding = value.parse().unwrap_or(true),
            _ => {}
        }
    }
    settings
}

/// Daftar field berlabel per jenis auth: (kunci baris
/// `kunci=nilai` di `auth_text`, label Indonesia, rahasia).
/// Urutan sama dengan `auth_to_lines` domain, jadi field
/// berlabel dan format teks yang dipersist tidak pernah
/// berbeda model.
pub(crate) fn auth_keys(kind: AuthKind) -> &'static [(&'static str, &'static str, bool)] {
    match kind {
        AuthKind::None | AuthKind::Inherit => &[],
        AuthKind::Bearer => &[("token", "Token", true)],
        AuthKind::Basic | AuthKind::Digest | AuthKind::Wsse => &[
            ("username", "Nama pengguna", false),
            ("password", "Kata sandi", true),
        ],
        AuthKind::ApiKey => &[
            ("key", "Nama kunci", false),
            ("value", "Nilai", true),
            ("placement", "Penempatan (header/query)", false),
        ],
        AuthKind::OAuth1 => &[
            ("consumer_key", "Consumer key", false),
            ("consumer_secret", "Consumer secret", true),
            ("token", "Token", true),
            ("token_secret", "Token secret", true),
        ],
        AuthKind::OAuth2 => &[
            (
                "grant",
                "Grant (client_credentials/password/authorization_code/implicit)",
                false,
            ),
            ("token_url", "URL token", false),
            ("auth_url", "URL otorisasi", false),
            ("client_id", "Client ID", false),
            ("client_secret", "Client secret", true),
            ("username", "Nama pengguna", false),
            ("password", "Kata sandi", true),
            ("scope", "Scope", false),
            ("redirect_uri", "Redirect URI", false),
            ("access_token", "Access token", true),
            ("refresh_token", "Refresh token", true),
            ("authorization_code", "Authorization code", true),
        ],
        AuthKind::AwsSigV4 => &[
            ("access_key", "Access key", false),
            ("secret_key", "Secret key", true),
            ("region", "Region", false),
            ("service", "Service", false),
            ("session_token", "Session token", true),
        ],
        AuthKind::EdgeGrid => &[
            ("client_token", "Client token", true),
            ("client_secret", "Client secret", true),
            ("access_token", "Access token", true),
        ],
        AuthKind::Ntlm => &[
            ("username", "Nama pengguna", false),
            ("password", "Kata sandi", true),
            ("domain", "Domain", false),
        ],
    }
}

impl EditorView {
    /// Nilai satu kunci auth dari `auth_text` (baris
    /// `kunci=nilai`); Bearer tanpa `=` berarti seluruh teks
    /// adalah token, sama seperti `auth_from_lines`.
    pub(crate) fn auth_value(&self, key: &str) -> String {
        let rows = parse_key_value_lines(&self.auth_text);
        if let Some(row) = rows.iter().find(|row| row.key == key) {
            return row.value.clone();
        }
        if key == "token" && !self.auth_text.contains('=') {
            return self.auth_text.trim().to_string();
        }
        String::new()
    }

    /// Tulis nilai satu kunci auth balik ke barisnya di
    /// `auth_text`, mempertahankan baris lain apa adanya.
    pub(crate) fn set_auth_value(&mut self, key: &str, value: &str) {
        if key == "token" && !self.auth_text.contains('=') {
            self.auth_text = format!("token={value}");
            return;
        }
        let mut lines: Vec<String> = self.auth_text.lines().map(str::to_string).collect();
        let mut replaced = false;
        for line in &mut lines {
            let trimmed = line.trim_start().trim_start_matches('#').trim_start();
            if trimmed
                .split_once('=')
                .is_some_and(|(name, _)| name.trim() == key)
            {
                *line = format!("{key}={value}");
                replaced = true;
                break;
            }
        }
        if !replaced {
            lines.push(format!("{key}={value}"));
        }
        self.auth_text = lines.join("\n");
    }

    /// Muat buffer field Auth aktif dari `auth_text` bila
    /// kuncinya berganti (klik/Tab ke field lain, ganti jenis).
    pub(crate) fn load_auth_buffer(&mut self, index: usize) {
        let Some((key, _, _)) = auth_keys(self.auth_kind).get(index) else {
            return;
        };
        if self.auth_edit_key != Some(key) {
            self.auth_edit = self.auth_value(key);
            self.auth_edit_key = Some(key);
        }
    }

    /// Tulis buffer field Auth aktif balik ke `auth_text`
    /// (dipanggil tiap perubahan teks buffer).
    pub(crate) fn sync_auth_buffer(&mut self) {
        if let Some(key) = self.auth_edit_key {
            let value = self.auth_edit.clone();
            self.set_auth_value(key, &value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{compose_pre_request_script, split_pre_request_script};

    #[test]
    fn vars_roundtrip_lewat_pre_request_script() {
        let script = compose_pre_request_script(
            "baseUrl=https://api.contoh.id\n# token=mati\npesan=halo, \"dunia\"",
            "bru.setVar('manual', 'tetap');",
        );
        assert!(script.contains("bru.setVar(\"baseUrl\", \"https://api.contoh.id\");"));
        assert!(script.contains("//~ bru.setVar(\"token\", \"mati\");"));
        let (vars, rest) = split_pre_request_script(&script);
        assert_eq!(
            vars,
            "baseUrl=https://api.contoh.id\n# token=mati\npesan=halo, \"dunia\""
        );
        assert_eq!(rest, "bru.setVar('manual', 'tetap');");
        assert_eq!(compose_pre_request_script(&vars, &rest), script);
    }

    #[test]
    fn vars_kosong_dan_script_manual_tidak_disentuh() {
        assert_eq!(compose_pre_request_script("", "x();"), "x();");
        assert_eq!(compose_pre_request_script("# =tanpa-nama", "x();"), "x();");
        let (vars, rest) = split_pre_request_script("bru.setVar('a', 'b');");
        assert_eq!(vars, "");
        assert_eq!(rest, "bru.setVar('a', 'b');");
    }
}
