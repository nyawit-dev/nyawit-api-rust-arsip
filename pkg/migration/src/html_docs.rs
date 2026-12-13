//! Generate dokumentasi HTML mandiri (satu file, CSS inline)
//! dari collection: sidebar folder/request, detail method/URL/
//! headers/params/body/auth/docs/tags/examples per request.

use std::fmt::Write as _;

use domain::models::{ApiRequest, Collection, RequestBody};

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn anchor(index: usize) -> String {
    format!("request-{index}")
}

/// Render Markdown sangat sederhana (heading, list, code
/// block, paragraf) — cukup untuk docs request.
fn markdown_html(markdown: &str) -> String {
    let mut html = String::new();
    let mut in_code = false;
    let mut in_list = false;
    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            html.push_str(if in_code {
                "</code></pre>"
            } else {
                "<pre><code>"
            });
            in_code = !in_code;
            continue;
        }
        if in_code {
            let _ = writeln!(html, "{}", escape(line));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("### ") {
            let _ = write!(html, "<h4>{}</h4>", escape(rest));
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            let _ = write!(html, "<h3>{}</h3>", escape(rest));
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            let _ = write!(html, "<h2>{}</h2>", escape(rest));
        } else if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            if !in_list {
                html.push_str("<ul>");
                in_list = true;
            }
            let _ = write!(html, "<li>{}</li>", escape(rest));
            continue;
        } else if trimmed.is_empty() {
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
        } else {
            let _ = write!(html, "<p>{}</p>", escape(trimmed));
        }
        if in_list {
            html.push_str("</ul>");
            in_list = false;
        }
    }
    if in_code {
        html.push_str("</code></pre>");
    }
    if in_list {
        html.push_str("</ul>");
    }
    html
}

fn body_text(body: &RequestBody) -> String {
    body.editor_text()
}

fn request_section(index: usize, request: &ApiRequest) -> String {
    let mut html = String::new();
    let _ = write!(
        html,
        "<section id=\"{}\" class=\"request\"><h2>{}</h2>",
        anchor(index),
        escape(&request.name)
    );
    if let Some(folder) = &request.folder {
        let _ = write!(html, "<p class=\"folder\">Folder: {}</p>", escape(folder));
    }
    let _ = write!(
        html,
        "<p><span class=\"method m-{}\">{}</span> <code class=\"url\">{}</code></p>",
        request.method.to_string().to_ascii_lowercase(),
        request.method,
        escape(&request.url)
    );
    if !request.tags.is_empty() {
        let _ = write!(
            html,
            "<p class=\"tags\">{}</p>",
            request
                .tags
                .iter()
                .map(|tag| format!("<span class=\"tag\">{}</span>", escape(tag)))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    if !request.docs.trim().is_empty() {
        html.push_str(&markdown_html(&request.docs));
    }
    let _ = write!(
        html,
        "<p>Auth: <strong>{}</strong> · Body: <strong>{}</strong></p>",
        escape(request.auth.label()),
        request.body.label()
    );
    if !request.query_params.is_empty() {
        html.push_str("<h3>Query params</h3><table><tr><th>Nama</th><th>Nilai</th></tr>");
        for param in &request.query_params {
            let _ = write!(
                html,
                "<tr><td><code>{}</code></td><td><code>{}</code></td></tr>",
                escape(&param.key),
                escape(&param.value)
            );
        }
        html.push_str("</table>");
    }
    if !request.headers.is_empty() {
        html.push_str("<h3>Headers</h3><table><tr><th>Nama</th><th>Nilai</th></tr>");
        for header in &request.headers {
            let _ = write!(
                html,
                "<tr><td><code>{}</code></td><td><code>{}</code></td></tr>",
                escape(&header.name),
                escape(&header.value)
            );
        }
        html.push_str("</table>");
    }
    let body = body_text(&request.body);
    if !body.trim().is_empty() {
        let _ = write!(
            html,
            "<h3>Body</h3><pre><code>{}</code></pre>",
            escape(&body)
        );
    }
    if !request.examples.is_empty() {
        html.push_str("<h3>Contoh response</h3>");
        for example in &request.examples {
            let _ = write!(
                html,
                "<h4>{} — {}</h4><pre><code>{}</code></pre>",
                example.status,
                escape(&example.name),
                escape(&example.body)
            );
        }
    }
    html.push_str("</section>");
    html
}

/// Dokumentasi HTML lengkap satu file untuk collection.
pub fn generate_html_docs(collection: &Collection) -> String {
    let mut nav = String::new();
    let mut current_folder: Option<Option<String>> = None;
    for (index, request) in collection.requests.iter().enumerate() {
        if current_folder.as_ref() != Some(&request.folder) {
            current_folder = Some(request.folder.clone());
            if let Some(folder) = &request.folder {
                let _ = write!(nav, "<li class=\"nav-folder\">{}</li>", escape(folder));
            }
        }
        let _ = write!(
            nav,
            "<li><a href=\"#{}\"><span class=\"method m-{}\">{}</span> {}</a></li>",
            anchor(index),
            request.method.to_string().to_ascii_lowercase(),
            request.method,
            escape(&request.name)
        );
    }
    let sections: String = collection
        .requests
        .iter()
        .enumerate()
        .map(|(index, request)| request_section(index, request))
        .collect();
    format!(
        "<!DOCTYPE html>\n<html lang=\"id\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{title} — Dokumentasi API</title><style>\
         body{{font-family:system-ui,sans-serif;margin:0;display:flex;color:#17202a;background:#f7f9fb}}\
         nav{{width:280px;min-height:100vh;background:#0d1526;color:#dbe7f5;padding:20px;position:sticky;top:0;height:100vh;overflow:auto}}\
         nav a{{color:#dbe7f5;text-decoration:none}} nav ul{{list-style:none;padding:0}} nav li{{margin:8px 0}}\
         .nav-folder{{color:#7fd4e8;font-weight:700;margin-top:16px}}\
         main{{flex:1;padding:32px;max-width:900px}} .request{{background:#fff;border:1px solid #dde5ee;border-radius:12px;padding:20px;margin:0 0 20px}}\
         .method{{font-weight:800;font-size:12px;padding:2px 8px;border-radius:999px;background:#e3f2fd}}\
         .m-post{{background:#e8f5e9}} .m-put,.m-patch{{background:#fff3e0}} .m-delete{{background:#ffebee}}\
         code{{font-family:ui-monospace,monospace}} pre{{background:#0d1526;color:#dbe7f5;padding:14px;border-radius:8px;overflow:auto}}\
         table{{border-collapse:collapse}} td,th{{border:1px solid #dde5ee;padding:6px 10px;text-align:left}}\
         .tag{{background:#eef3f8;border-radius:999px;padding:2px 8px;font-size:12px}} .folder{{color:#5b6b7c}}\
         </style></head><body><nav><h1>{title}</h1><ul>{nav}</ul></nav>\
         <main><h1>{title}</h1>{docs}{sections}\
         <footer><p>Dibuat oleh Nyawit API (docs generate).</p></footer></main></body></html>",
        title = escape(&collection.name),
        nav = nav,
        docs = markdown_html(&collection.docs),
        sections = sections,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::models::{Method, ResponseExample};

    #[test]
    fn html_docs_berisi_request_dan_terescape() {
        let mut request = ApiRequest::new("daftar <produk>", Method::Get, "{{baseUrl}}/produk");
        request.docs = "# Daftar\n\n- satu\n- dua".to_string();
        request.examples.push(ResponseExample {
            name: "ok".to_string(),
            status: 200,
            headers: Vec::new(),
            body: "[]".to_string(),
            saved_at: String::new(),
        });
        let collection = Collection {
            name: "Toko & Co".to_string(),
            requests: vec![request],
            ..Collection::default()
        };
        let html = generate_html_docs(&collection);
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("Toko &amp; Co"));
        assert!(html.contains("daftar &lt;produk&gt;"));
        assert!(html.contains("GET"));
        assert!(html.contains("Contoh response"));
    }
}
