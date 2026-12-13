//! Model asisten AI (batch 7): penyedia `OpenAI`-compatible
//! (endpoint + model + API key di Settings), pembangunan request
//! chat-completions dan parsing responsnya murni di sini agar
//! bisa dites tanpa jaringan. API key tidak pernah masuk log/
//! export: header Authorization hanya dibangun saat kirim dan
//! `mask_secret` dipakai semua tampilan.

use serde::{Deserialize, Serialize};

/// Konfigurasi penyedia AI dari Settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AiProvider {
    /// Base endpoint, mis. `https://api.openai.com/v1` (boleh
    /// juga URL penuh `.../chat/completions`).
    #[serde(default)]
    pub endpoint: String,
    #[serde(default)]
    pub model: String,
    /// API key; tersimpan hanya di settings.yaml lokal, dimask
    /// di UI/log, tidak ikut export collection/workspace.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub api_key: String,
}

impl AiProvider {
    pub fn is_configured(&self) -> bool {
        !self.endpoint.trim().is_empty() && !self.model.trim().is_empty()
    }

    /// URL chat completions dari endpoint yang diisi pengguna.
    pub fn chat_url(&self) -> String {
        let base = self.endpoint.trim().trim_end_matches('/');
        if base.ends_with("/chat/completions") {
            base.to_string()
        } else {
            format!("{base}/chat/completions")
        }
    }

    /// URL daftar model untuk tes koneksi.
    pub fn models_url(&self) -> String {
        let base = self.endpoint.trim().trim_end_matches('/');
        let base = base.strip_suffix("/chat/completions").unwrap_or(base);
        format!("{base}/models")
    }

    pub fn masked_key(&self) -> String {
        mask_secret(&self.api_key)
    }
}

/// Mask secret untuk UI/log: `••••` + 4 karakter terakhir.
pub fn mask_secret(secret: &str) -> String {
    let secret = secret.trim();
    if secret.is_empty() {
        return "(kosong)".to_string();
    }
    let tail: String = secret
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("••••{tail}")
}

/// Ganti kemunculan API key di teks (error/log) dengan mask.
pub fn redact_secret(text: &str, secret: &str) -> String {
    let secret = secret.trim();
    if secret.len() < 4 {
        text.to_string()
    } else {
        text.replace(secret, &mask_secret(secret))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AiRole {
    System,
    User,
    Assistant,
}

impl AiRole {
    pub fn label(self) -> &'static str {
        match self {
            AiRole::System => "system",
            AiRole::User => "user",
            AiRole::Assistant => "assistant",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiMessage {
    pub role: AiRole,
    pub content: String,
}

impl AiMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: AiRole::System,
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: AiRole::User,
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: AiRole::Assistant,
            content: content.into(),
        }
    }
}

/// Request chat-completions yang siap dikirim core: URL, header
/// (termasuk Authorization bila key ada), body JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiChatRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body_json: String,
}

impl AiChatRequest {
    /// Ringkasan aman-log (key dimask).
    pub fn summary(&self) -> String {
        let auth = self
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
            .map_or_else(
                || "tanpa auth".to_string(),
                |(_, value)| {
                    format!(
                        "Authorization: Bearer {}",
                        mask_secret(value.trim_start_matches("Bearer "))
                    )
                },
            );
        format!("POST {} ({auth})", self.url)
    }
}

/// Bangun request chat-completions `OpenAI`-compatible.
pub fn build_chat_request(
    provider: &AiProvider,
    messages: &[AiMessage],
) -> Result<AiChatRequest, String> {
    if provider.endpoint.trim().is_empty() {
        return Err("endpoint AI kosong; isi di Preferences > AI".to_string());
    }
    if provider.model.trim().is_empty() {
        return Err("model AI kosong; isi di Preferences > AI".to_string());
    }
    if messages.is_empty() {
        return Err("tidak ada pesan untuk AI".to_string());
    }
    let body = serde_json::json!({
        "model": provider.model.trim(),
        "messages": messages.iter().map(|message| {
            serde_json::json!({"role": message.role.label(), "content": message.content})
        }).collect::<Vec<_>>(),
        "temperature": 0.2,
    });
    let mut headers = vec![("Content-Type".to_string(), "application/json".to_string())];
    if !provider.api_key.trim().is_empty() {
        headers.push((
            "Authorization".to_string(),
            format!("Bearer {}", provider.api_key.trim()),
        ));
    }
    Ok(AiChatRequest {
        url: provider.chat_url(),
        headers,
        body_json: body.to_string(),
    })
}

/// Ambil teks balasan dari respons chat-completions; error
/// penyedia (`error.message`) diteruskan apa adanya (tanpa key).
pub fn parse_chat_response(body: &str) -> Result<String, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("respons AI bukan JSON: {e}"))?;
    if let Some(message) = value
        .pointer("/error/message")
        .and_then(serde_json::Value::as_str)
    {
        return Err(format!("penyedia AI menolak: {message}"));
    }
    value
        .pointer("/choices/0/message/content")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "respons AI tanpa choices[0].message.content".to_string())
}

/// Ambil blok kode pertama dari balasan AI (untuk generate
/// script); tanpa fence, seluruh teks dipakai.
pub fn extract_code_block(text: &str) -> String {
    let mut lines = text.lines();
    for line in &mut lines {
        if line.trim_start().starts_with("```") {
            let mut code = Vec::new();
            for inner in lines.by_ref() {
                if inner.trim_start().starts_with("```") {
                    return code.join("\n");
                }
                code.push(inner);
            }
            return code.join("\n");
        }
    }
    text.trim().to_string()
}

const SYSTEM_PROMPT: &str = "Kamu asisten di Nyawit API (penguji API local-first). \
Script memakai API bru.* (bru.getVar/setVar, bru.sendRequest, test/expect). \
Jawab ringkas dalam Bahasa Indonesia kecuali kode.";

/// Pesan untuk chat bebas (riwayat + pertanyaan baru).
pub fn chat_messages(history: &[AiMessage], question: &str) -> Vec<AiMessage> {
    let mut messages = vec![AiMessage::system(SYSTEM_PROMPT)];
    messages.extend(history.iter().cloned());
    messages.push(AiMessage::user(question));
    messages
}

/// Pesan generate script `bru.*` dari prompt pengguna.
pub fn generate_script_messages(prompt: &str, context: &str) -> Vec<AiMessage> {
    vec![
        AiMessage::system(SYSTEM_PROMPT),
        AiMessage::user(format!(
            "Buat script JavaScript bru.* untuk: {prompt}\n\
             Konteks request saat ini:\n{context}\n\
             Balas HANYA satu blok kode ```js ... ``` tanpa penjelasan."
        )),
    ]
}

/// Pesan inline assist: jelaskan script.
pub fn explain_script_messages(script: &str) -> Vec<AiMessage> {
    vec![
        AiMessage::system(SYSTEM_PROMPT),
        AiMessage::user(format!(
            "Jelaskan script bru.* berikut baris demi baris secara ringkas:\n```js\n{script}\n```"
        )),
    ]
}

/// Pesan inline assist: perbaiki script (balasan hanya kode).
pub fn fix_script_messages(script: &str, problem: &str) -> Vec<AiMessage> {
    vec![
        AiMessage::system(SYSTEM_PROMPT),
        AiMessage::user(format!(
            "Perbaiki script bru.* berikut. Masalah: {problem}\n\
             ```js\n{script}\n```\n\
             Balas HANYA blok kode ```js ... ``` hasil perbaikan."
        )),
    ]
}

/// Model yang dikenal untuk autocomplete field model (penyedia
/// `OpenAI`-compatible umum); pengguna bebas menulis model lain.
pub const KNOWN_MODELS: [&str; 12] = [
    "gpt-4o",
    "gpt-4o-mini",
    "gpt-4.1",
    "gpt-4.1-mini",
    "o4-mini",
    "claude-sonnet-4-5",
    "claude-haiku-4-5",
    "gemini-2.5-pro",
    "gemini-2.5-flash",
    "llama-3.3-70b-versatile",
    "deepseek-chat",
    "qwen2.5-coder-32b-instruct",
];

/// Saran autocomplete model dari awalan yang diketik.
pub fn model_suggestions(prefix: &str) -> Vec<&'static str> {
    let prefix = prefix.trim().to_ascii_lowercase();
    KNOWN_MODELS
        .into_iter()
        .filter(|model| prefix.is_empty() || model.starts_with(&prefix))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider() -> AiProvider {
        AiProvider {
            endpoint: "https://api.example.com/v1/".to_string(),
            model: "gpt-4o-mini".to_string(),
            api_key: "sk-rahasia-1234".to_string(),
        }
    }

    #[test]
    fn bangun_request_chat_dan_mask_key() {
        let request = build_chat_request(&provider(), &[AiMessage::user("halo")]).expect("request");
        assert_eq!(request.url, "https://api.example.com/v1/chat/completions");
        assert!(request.body_json.contains("\"model\":\"gpt-4o-mini\""));
        assert!(request
            .headers
            .iter()
            .any(|(name, value)| name == "Authorization" && value == "Bearer sk-rahasia-1234"));
        // Ringkasan log tidak membocorkan key.
        assert!(!request.summary().contains("sk-rahasia"));
        assert!(request.summary().contains("••••1234"));
        assert_eq!(provider().masked_key(), "••••1234");
        assert_eq!(
            redact_secret("gagal sk-rahasia-1234 bocor", "sk-rahasia-1234"),
            "gagal ••••1234 bocor"
        );
        assert_eq!(provider().models_url(), "https://api.example.com/v1/models");
        assert!(build_chat_request(&AiProvider::default(), &[AiMessage::user("x")]).is_err());
    }

    #[test]
    fn parse_respons_dan_ekstrak_kode() {
        let body = r#"{"choices":[{"message":{"content":"```js\nbru.setVar('a',1);\n```"}}]}"#;
        let text = parse_chat_response(body).expect("parse");
        assert_eq!(extract_code_block(&text), "bru.setVar('a',1);");
        assert_eq!(extract_code_block("polos"), "polos");
        let error = parse_chat_response(r#"{"error":{"message":"key salah"}}"#);
        assert!(error.expect_err("error").contains("key salah"));
        assert!(parse_chat_response("{}").is_err());
        assert_eq!(model_suggestions("gpt-4o"), vec!["gpt-4o", "gpt-4o-mini"]);
        assert_eq!(model_suggestions("").len(), KNOWN_MODELS.len());
    }
}
