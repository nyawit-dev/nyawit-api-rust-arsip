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
        request.pre_request_script.clone_from(&self.pre_script_text);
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
