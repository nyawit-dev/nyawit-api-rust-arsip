//! Code generation snippet dari request: cURL, `HTTPie`, JavaScript
//! `fetch`, Python `requests`, Go `net/http`, Rust `reqwest`.
//!
//! Auth sederhana (Bearer/Basic/API key) ditulis eksplisit;
//! auth signing/challenge (Digest/NTLM/OAuth/AWS/...) diberi
//! komentar di snippet karena butuh perhitungan saat kirim.

use domain::encoding::join_query;
use domain::models::{ApiKeyPlacement, ApiRequest, Auth, FormValue, Header, RequestBody};

use crate::curl::base64_encode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodegenTarget {
    Curl,
    Httpie,
    JsFetch,
    PythonRequests,
    Go,
    RustReqwest,
}

impl CodegenTarget {
    pub fn from_label(label: &str) -> Result<Self, String> {
        match label.trim().to_ascii_lowercase().as_str() {
            "curl" => Ok(Self::Curl),
            "httpie" | "http" => Ok(Self::Httpie),
            "js" | "javascript" | "fetch" | "js-fetch" => Ok(Self::JsFetch),
            "python" | "requests" | "python-requests" => Ok(Self::PythonRequests),
            "go" | "golang" => Ok(Self::Go),
            "rust" | "reqwest" | "rust-reqwest" => Ok(Self::RustReqwest),
            other => Err(format!(
                "target codegen tidak dikenal: {other} (curl|httpie|js|python|go|rust)"
            )),
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Curl => "curl",
            Self::Httpie => "httpie",
            Self::JsFetch => "js-fetch",
            Self::PythonRequests => "python-requests",
            Self::Go => "go",
            Self::RustReqwest => "rust-reqwest",
        }
    }
}

/// URL akhir (query params aktif digabung) + header efektif
/// (header request + auth sederhana + content-type body).
struct Effective {
    url: String,
    headers: Vec<Header>,
    auth_note: Option<String>,
}

fn effective(request: &ApiRequest) -> Effective {
    let mut url = join_query(&request.url, &request.query_params);
    let mut headers = request.headers.clone();
    let mut auth_note = None;
    match &request.auth {
        Auth::None | Auth::Inherit => {}
        Auth::Bearer { token } => {
            headers.push(Header::new("Authorization", format!("Bearer {token}")));
        }
        Auth::Basic { username, password } => {
            headers.push(Header::new(
                "Authorization",
                format!("Basic {}", base64_encode(&format!("{username}:{password}"))),
            ));
        }
        Auth::ApiKey {
            key,
            value,
            placement,
        } => match placement {
            ApiKeyPlacement::Header => headers.push(Header::new(key, value)),
            ApiKeyPlacement::Query => {
                url = domain::encoding::append_query_param(&url, key, value);
            }
        },
        other => {
            auth_note = Some(format!(
                "auth {} dihitung saat kirim (signing/challenge), tidak ditulis di snippet",
                other.label()
            ));
        }
    }
    let content_type = match &request.body {
        RequestBody::Json(_) | RequestBody::GraphQl { .. } => Some("application/json"),
        RequestBody::FormUrlEncoded(_) => Some("application/x-www-form-urlencoded"),
        RequestBody::Xml(_) | RequestBody::Soap { .. } => Some("text/xml"),
        RequestBody::Raw { content_type, .. } | RequestBody::Binary { content_type, .. } => {
            Some(content_type.as_str())
        }
        RequestBody::Sparql(_) => Some("application/sparql-query"),
        RequestBody::None | RequestBody::Multipart(_) => None,
    };
    if let Some(content_type) = content_type {
        if !headers
            .iter()
            .any(|header| header.name.eq_ignore_ascii_case("content-type"))
        {
            headers.push(Header::new("Content-Type", content_type));
        }
    }
    if let RequestBody::Soap { action, .. } = &request.body {
        if !action.is_empty() {
            headers.push(domain::models::soap_action_header(action));
        }
    }
    Effective {
        url,
        headers,
        auth_note,
    }
}

/// Teks body mentah untuk target yang mengirim string.
fn body_text(request: &ApiRequest) -> Option<String> {
    match &request.body {
        RequestBody::None
        | RequestBody::FormUrlEncoded(_)
        | RequestBody::Multipart(_)
        | RequestBody::Binary { .. } => None,
        RequestBody::Json(text)
        | RequestBody::Xml(text)
        | RequestBody::Sparql(text)
        | RequestBody::Raw { text, .. } => Some(text.clone()),
        RequestBody::Soap { envelope, .. } => Some(envelope.clone()),
        RequestBody::GraphQl { query, variables } => {
            let variables: serde_json::Value =
                serde_json::from_str(variables).unwrap_or_else(|_| serde_json::json!({}));
            Some(serde_json::json!({ "query": query, "variables": variables }).to_string())
        }
    }
}

fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn js_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string())
}

fn generate_curl(request: &ApiRequest, eff: &Effective) -> String {
    let mut lines = vec![format!(
        "curl -X {} {}",
        request.method,
        shell_quote(&eff.url)
    )];
    for header in &eff.headers {
        lines.push(format!(
            "  -H {}",
            shell_quote(&format!("{}: {}", header.name, header.value))
        ));
    }
    match &request.body {
        RequestBody::FormUrlEncoded(rows) => {
            for row in rows.iter().filter(|row| row.enabled) {
                lines.push(format!(
                    "  --data-urlencode {}",
                    shell_quote(&format!("{}={}", row.key, row.value))
                ));
            }
        }
        RequestBody::Multipart(fields) => {
            for field in fields.iter().filter(|field| field.enabled) {
                let value = match &field.value {
                    FormValue::Text { value } => format!("{}={value}", field.name),
                    FormValue::File { path } => format!("{}=@{path}", field.name),
                };
                lines.push(format!("  -F {}", shell_quote(&value)));
            }
        }
        _ => {
            if let Some(text) = body_text(request) {
                lines.push(format!("  --data-raw {}", shell_quote(&text)));
            }
        }
    }
    lines.join(" \\\n")
}

fn generate_httpie(request: &ApiRequest, eff: &Effective) -> String {
    let mut parts = vec!["http".to_string()];
    match &request.body {
        RequestBody::FormUrlEncoded(_) => parts.push("--form".to_string()),
        RequestBody::Multipart(_) => parts.push("--multipart".to_string()),
        _ => {}
    }
    parts.push(request.method.to_string());
    parts.push(shell_quote(&eff.url));
    for header in &eff.headers {
        if header.name.eq_ignore_ascii_case("content-type")
            && matches!(
                request.body,
                RequestBody::Json(_) | RequestBody::GraphQl { .. }
            )
        {
            continue;
        }
        parts.push(shell_quote(&format!("{}:{}", header.name, header.value)));
    }
    match &request.body {
        RequestBody::FormUrlEncoded(rows) => {
            for row in rows.iter().filter(|row| row.enabled) {
                parts.push(shell_quote(&format!("{}={}", row.key, row.value)));
            }
        }
        RequestBody::Multipart(fields) => {
            for field in fields.iter().filter(|field| field.enabled) {
                match &field.value {
                    FormValue::Text { value } => {
                        parts.push(shell_quote(&format!("{}={value}", field.name)));
                    }
                    FormValue::File { path } => {
                        parts.push(shell_quote(&format!("{}@{path}", field.name)));
                    }
                }
            }
        }
        _ => {
            if let Some(text) = body_text(request) {
                if matches!(
                    request.body,
                    RequestBody::Json(_) | RequestBody::GraphQl { .. }
                ) && serde_json::from_str::<serde_json::Value>(&text)
                    .is_ok_and(|value| value.is_object())
                {
                    let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                    if let Some(object) = value.as_object() {
                        for (key, field) in object {
                            let rendered = match field {
                                serde_json::Value::String(s) => format!("{key}={s}"),
                                other => format!("{key}:={other}"),
                            };
                            parts.push(shell_quote(&rendered));
                        }
                    }
                } else {
                    parts.push(format!("--raw={}", shell_quote(&text)));
                }
            }
        }
    }
    parts.join(" ")
}

fn generate_js(request: &ApiRequest, eff: &Effective) -> String {
    let mut lines = Vec::new();
    if let RequestBody::Multipart(fields) = &request.body {
        lines.push("const form = new FormData();".to_string());
        for field in fields.iter().filter(|field| field.enabled) {
            match &field.value {
                FormValue::Text { value } => lines.push(format!(
                    "form.append({}, {});",
                    js_string(&field.name),
                    js_string(value)
                )),
                FormValue::File { path } => lines.push(format!(
                    "// form.append({}, fileDariDisk({})); // sesuaikan sumber file",
                    js_string(&field.name),
                    js_string(path)
                )),
            }
        }
    }
    lines.push(format!(
        "const response = await fetch({}, {{",
        js_string(&eff.url)
    ));
    lines.push(format!(
        "  method: {},",
        js_string(&request.method.to_string())
    ));
    if !eff.headers.is_empty() {
        lines.push("  headers: {".to_string());
        for header in &eff.headers {
            lines.push(format!(
                "    {}: {},",
                js_string(&header.name),
                js_string(&header.value)
            ));
        }
        lines.push("  },".to_string());
    }
    match &request.body {
        RequestBody::FormUrlEncoded(rows) => {
            let pairs: Vec<String> = rows
                .iter()
                .filter(|row| row.enabled)
                .map(|row| format!("[{}, {}]", js_string(&row.key), js_string(&row.value)))
                .collect();
            lines.push(format!(
                "  body: new URLSearchParams([{}]),",
                pairs.join(", ")
            ));
        }
        RequestBody::Multipart(_) => lines.push("  body: form,".to_string()),
        _ => {
            if let Some(text) = body_text(request) {
                lines.push(format!("  body: {},", js_string(&text)));
            }
        }
    }
    lines.push("});".to_string());
    lines.push("console.log(response.status, await response.text());".to_string());
    lines.join("\n")
}

fn generate_python(request: &ApiRequest, eff: &Effective) -> String {
    let mut lines = vec!["import requests".to_string(), String::new()];
    if !eff.headers.is_empty() {
        lines.push("headers = {".to_string());
        for header in &eff.headers {
            lines.push(format!(
                "    {}: {},",
                js_string(&header.name),
                js_string(&header.value)
            ));
        }
        lines.push("}".to_string());
    }
    let mut args = vec![js_string(&request.method.to_string()), js_string(&eff.url)];
    if !eff.headers.is_empty() {
        args.push("headers=headers".to_string());
    }
    match &request.body {
        RequestBody::FormUrlEncoded(rows) => {
            let pairs: Vec<String> = rows
                .iter()
                .filter(|row| row.enabled)
                .map(|row| format!("{}: {}", js_string(&row.key), js_string(&row.value)))
                .collect();
            args.push(format!("data={{{}}}", pairs.join(", ")));
        }
        RequestBody::Multipart(fields) => {
            let mut data = Vec::new();
            let mut files = Vec::new();
            for field in fields.iter().filter(|field| field.enabled) {
                match &field.value {
                    FormValue::Text { value } => {
                        data.push(format!("{}: {}", js_string(&field.name), js_string(value)));
                    }
                    FormValue::File { path } => files.push(format!(
                        "{}: open({}, \"rb\")",
                        js_string(&field.name),
                        js_string(path)
                    )),
                }
            }
            if !data.is_empty() {
                args.push(format!("data={{{}}}", data.join(", ")));
            }
            if !files.is_empty() {
                args.push(format!("files={{{}}}", files.join(", ")));
            }
        }
        _ => {
            if let Some(text) = body_text(request) {
                if matches!(
                    request.body,
                    RequestBody::Json(_) | RequestBody::GraphQl { .. }
                ) {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                        args.push(format!("json={}", python_literal(&value)));
                    } else {
                        args.push(format!("data={}", js_string(&text)));
                    }
                } else {
                    args.push(format!("data={}", js_string(&text)));
                }
            }
        }
    }
    lines.push(format!("response = requests.request({})", args.join(", ")));
    lines.push("print(response.status_code, response.text)".to_string());
    lines.join("\n")
}

fn python_literal(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => "None".to_string(),
        serde_json::Value::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => js_string(s),
        serde_json::Value::Array(items) => format!(
            "[{}]",
            items
                .iter()
                .map(python_literal)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        serde_json::Value::Object(object) => format!(
            "{{{}}}",
            object
                .iter()
                .map(|(key, value)| format!("{}: {}", js_string(key), python_literal(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn generate_go(request: &ApiRequest, eff: &Effective) -> String {
    let mut lines = vec![
        "package main".to_string(),
        String::new(),
        "import (".to_string(),
        "\t\"fmt\"".to_string(),
        "\t\"io\"".to_string(),
        "\t\"net/http\"".to_string(),
    ];
    let has_body = !request.body.is_empty();
    if has_body {
        lines.push("\t\"strings\"".to_string());
    }
    if matches!(request.body, RequestBody::FormUrlEncoded(_)) {
        lines.push("\t\"net/url\"".to_string());
    }
    lines.push(")".to_string());
    lines.push(String::new());
    lines.push("func main() {".to_string());
    let body_expr = match &request.body {
        RequestBody::FormUrlEncoded(rows) => {
            lines.push("\tform := url.Values{}".to_string());
            for row in rows.iter().filter(|row| row.enabled) {
                lines.push(format!(
                    "\tform.Set({}, {})",
                    js_string(&row.key),
                    js_string(&row.value)
                ));
            }
            "strings.NewReader(form.Encode())".to_string()
        }
        RequestBody::Multipart(fields) => {
            lines.push("\t// multipart: bangun dengan mime/multipart (file: os.Open)".to_string());
            for field in fields.iter().filter(|field| field.enabled) {
                if let FormValue::File { path } = &field.value {
                    lines.push(format!("\t// field file {} dari {}", field.name, path));
                }
            }
            "nil".to_string()
        }
        _ => body_text(request).map_or_else(
            || "nil".to_string(),
            |text| format!("strings.NewReader({})", js_string(&text)),
        ),
    };
    lines.push(format!(
        "\treq, err := http.NewRequest({}, {}, {body_expr})",
        js_string(&request.method.to_string()),
        js_string(&eff.url)
    ));
    lines.push("\tif err != nil { panic(err) }".to_string());
    for header in &eff.headers {
        lines.push(format!(
            "\treq.Header.Set({}, {})",
            js_string(&header.name),
            js_string(&header.value)
        ));
    }
    lines.push("\tresp, err := http.DefaultClient.Do(req)".to_string());
    lines.push("\tif err != nil { panic(err) }".to_string());
    lines.push("\tdefer resp.Body.Close()".to_string());
    lines.push("\tbody, _ := io.ReadAll(resp.Body)".to_string());
    lines.push("\tfmt.Println(resp.Status, string(body))".to_string());
    lines.push("}".to_string());
    lines.join("\n")
}

fn generate_rust(request: &ApiRequest, eff: &Effective) -> String {
    let method = match request.method {
        domain::models::Method::Get => "GET",
        domain::models::Method::Post => "POST",
        domain::models::Method::Put => "PUT",
        domain::models::Method::Patch => "PATCH",
        domain::models::Method::Delete => "DELETE",
        domain::models::Method::Head => "HEAD",
        domain::models::Method::Options => "OPTIONS",
    };
    let mut lines = vec![
        "#[tokio::main]".to_string(),
        "async fn main() -> Result<(), reqwest::Error> {".to_string(),
        "    let client = reqwest::Client::new();".to_string(),
        format!(
            "    let response = client.request(reqwest::Method::{method}, {})",
            js_string(&eff.url)
        ),
    ];
    for header in &eff.headers {
        lines.push(format!(
            "        .header({}, {})",
            js_string(&header.name),
            js_string(&header.value)
        ));
    }
    match &request.body {
        RequestBody::FormUrlEncoded(rows) => {
            let pairs: Vec<String> = rows
                .iter()
                .filter(|row| row.enabled)
                .map(|row| format!("({}, {})", js_string(&row.key), js_string(&row.value)))
                .collect();
            lines.push(format!("        .form(&[{}])", pairs.join(", ")));
        }
        RequestBody::Multipart(fields) => {
            lines.push(
                "        // multipart: aktifkan fitur reqwest/multipart lalu .multipart(form)"
                    .to_string(),
            );
            for field in fields.iter().filter(|field| field.enabled) {
                if let FormValue::File { path } = &field.value {
                    lines.push(format!("        // field file {} dari {path}", field.name));
                }
            }
        }
        _ => {
            if let Some(text) = body_text(request) {
                lines.push(format!("        .body({})", js_string(&text)));
            }
        }
    }
    lines.push("        .send()".to_string());
    lines.push("        .await?;".to_string());
    lines.push("    println!(\"{} {}\", response.status(), response.text().await?);".to_string());
    lines.push("    Ok(())".to_string());
    lines.push("}".to_string());
    lines.join("\n")
}

/// Buat snippet code untuk satu request.
#[must_use]
pub fn generate_code(request: &ApiRequest, target: CodegenTarget) -> String {
    let eff = effective(request);
    let code = match target {
        CodegenTarget::Curl => generate_curl(request, &eff),
        CodegenTarget::Httpie => generate_httpie(request, &eff),
        CodegenTarget::JsFetch => generate_js(request, &eff),
        CodegenTarget::PythonRequests => generate_python(request, &eff),
        CodegenTarget::Go => generate_go(request, &eff),
        CodegenTarget::RustReqwest => generate_rust(request, &eff),
    };
    match &eff.auth_note {
        Some(note) => {
            let comment = match target {
                CodegenTarget::Curl | CodegenTarget::Httpie | CodegenTarget::PythonRequests => {
                    format!("# {note}\n")
                }
                _ => format!("// {note}\n"),
            };
            format!("{comment}{code}")
        }
        None => code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::models::{KeyValue, Method};

    fn contoh() -> ApiRequest {
        let mut request = ApiRequest::new("Login", Method::Post, "https://api.contoh.id/login");
        request.query_params.push(KeyValue::new("next", "/home"));
        request.auth = Auth::Bearer {
            token: "rahasia".to_string(),
        };
        request.body = RequestBody::Json("{\"email\":\"a@b.id\",\"ingat\":true}".to_string());
        request
    }

    #[test]
    fn snapshot_curl() {
        assert_eq!(
            generate_code(&contoh(), CodegenTarget::Curl),
            "curl -X POST 'https://api.contoh.id/login?next=%2Fhome' \\\n  -H 'Authorization: Bearer rahasia' \\\n  -H 'Content-Type: application/json' \\\n  --data-raw '{\"email\":\"a@b.id\",\"ingat\":true}'"
        );
    }

    #[test]
    fn snapshot_httpie_dan_js() {
        assert_eq!(
            generate_code(&contoh(), CodegenTarget::Httpie),
            "http POST 'https://api.contoh.id/login?next=%2Fhome' 'Authorization:Bearer rahasia' 'email=a@b.id' 'ingat:=true'"
        );
        let js = generate_code(&contoh(), CodegenTarget::JsFetch);
        assert!(
            js.contains("await fetch(\"https://api.contoh.id/login?next=%2Fhome\""),
            "{js}"
        );
        assert!(js.contains("\"Authorization\": \"Bearer rahasia\""), "{js}");
    }

    #[test]
    fn snapshot_python_go_rust() {
        let python = generate_code(&contoh(), CodegenTarget::PythonRequests);
        assert!(python.contains("import requests"), "{python}");
        assert!(
            python.contains("json={\"email\": \"a@b.id\", \"ingat\": True}"),
            "{python}"
        );
        let go = generate_code(&contoh(), CodegenTarget::Go);
        assert!(go.contains("http.NewRequest(\"POST\""), "{go}");
        assert!(go.contains("req.Header.Set(\"Authorization\""), "{go}");
        let rust = generate_code(&contoh(), CodegenTarget::RustReqwest);
        assert!(rust.contains("reqwest::Method::POST"), "{rust}");
        assert!(
            rust.contains(".header(\"Authorization\", \"Bearer rahasia\")"),
            "{rust}"
        );
    }

    #[test]
    fn curl_roundtrip_codegen_parse() {
        let code = generate_code(&contoh(), CodegenTarget::Curl);
        let back = crate::curl::parse_curl(&code).expect("parse ulang");
        assert_eq!(back.method, Method::Post);
        assert_eq!(back.url, "https://api.contoh.id/login");
        assert_eq!(
            back.auth,
            Auth::Bearer {
                token: "rahasia".to_string()
            }
        );
        assert!(matches!(back.body, RequestBody::Json(_)));
    }
}
