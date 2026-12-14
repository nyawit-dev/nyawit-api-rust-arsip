//! Format YAML milik sendiri (keputusan pengguna 2026-12-14):
//! collection `nama.nyawit.yaml`, environment
//! `nama.nyawit-env.yaml`, data aplikasi `settings.yaml` /
//! `history.yaml` / `cookies.yaml` / `oauth2-tokens.yaml`.
//!
//! Isinya adalah model domain yang diserialisasi apa adanya
//! (serde), jadi YAML dan JSON lama adalah dua ejaan dari data
//! yang sama — itulah yang membuat baca-mundur JSON lama trivial:
//! coba YAML, gagal coba JSON (JSON adalah subset YAML 1.2, tetapi
//! parser YAML ketat soal beberapa hal, jadi fallback eksplisit).
//!
//! Pelajaran: satu model + dua serializer serde berarti format
//! file tidak pernah drift dari model; menambah field model =
//! format ikut, dengan `#[serde(default)]` untuk file lama.

use domain::models::{Collection, Environment};
use serde::de::DeserializeOwned;
use serde::Serialize;

/// Serialisasi nilai apa pun (model domain) ke teks YAML.
pub fn to_yaml<T: Serialize>(value: &T) -> Result<String, String> {
    serde_yaml::to_string(value).map_err(|e| format!("gagal menulis YAML: {e}"))
}

/// Baca teks YAML menjadi model domain.
pub fn from_yaml<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_yaml::from_str(text).map_err(|e| format!("YAML tidak valid: {e}"))
}

/// Baca YAML, atau JSON lama bila YAML gagal (migrasi baca-mundur).
pub fn from_yaml_or_json<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    match serde_yaml::from_str(text) {
        Ok(value) => Ok(value),
        Err(yaml_error) => serde_json::from_str(text)
            .map_err(|json_error| format!("YAML tidak valid: {yaml_error}; JSON: {json_error}")),
    }
}

/// Collection -> teks `*.nyawit.yaml`.
pub fn collection_to_yaml(collection: &Collection) -> Result<String, String> {
    to_yaml(collection)
}

/// Teks `*.nyawit.yaml` (atau JSON collection lama) -> Collection.
pub fn collection_from_yaml(text: &str) -> Result<Collection, String> {
    let collection: Collection = from_yaml_or_json(text)?;
    if collection.name.trim().is_empty() && collection.requests.is_empty() {
        return Err("bukan file collection Nyawit (name/requests kosong)".to_string());
    }
    Ok(collection)
}

/// Environment -> teks `*.nyawit-env.yaml`.
pub fn environment_to_yaml(env: &Environment) -> Result<String, String> {
    to_yaml(env)
}

/// Teks `*.nyawit-env.yaml` (atau JSON environment lama) -> Environment.
pub fn environment_from_yaml(text: &str) -> Result<Environment, String> {
    from_yaml_or_json(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::models::{
        ApiRequest, Auth, FormField, HistoryEntry, KeyValue, Method, RequestBody, Settings,
    };
    use domain::scripting::Variable;
    use domain::Assertion;

    fn contoh_collection() -> Collection {
        let mut request = ApiRequest::new("Login", Method::Post, "{{baseUrl}}/login");
        request.headers.push(domain::models::Header::new(
            "Content-Type",
            "application/json",
        ));
        request.query_params.push(KeyValue::new("next", "/home"));
        request.auth = Auth::Bearer {
            token: "{{token}}".to_string(),
        };
        request.body = RequestBody::Json("{\"email\":\"a@b.id\"}".to_string());
        request.assertions = vec![
            Assertion::Status { expected: 200 },
            Assertion::JsonPathEquals {
                path: "data.id".to_string(),
                expected: serde_json::json!(42),
            },
            Assertion::ResponseTimeBelow { max_ms: 1500 },
        ];
        request.tests_script = "test('ok', () => expect(res.status).to.equal(200));".to_string();
        let mut multipart = ApiRequest::new("Upload", Method::Post, "{{baseUrl}}/upload");
        multipart.body = RequestBody::Multipart(vec![
            FormField::text("judul", "halo"),
            FormField::file("berkas", "/tmp/foto.png"),
        ]);
        let mut form = ApiRequest::new("Form", Method::Post, "{{baseUrl}}/form");
        form.body = RequestBody::FormUrlEncoded(vec![KeyValue::new("a", "1")]);
        Collection {
            name: "API Toko".to_string(),
            auth: Auth::Inherit,
            variables: vec![Variable {
                name: "baseUrl".to_string(),
                value: "https://api.contoh.id".to_string(),
                secret: false,
                enabled: true,
            }],
            requests: vec![request, multipart, form],
            ..Collection::default()
        }
    }

    #[test]
    fn yaml_collection_roundtrip() {
        let collection = contoh_collection();
        let text = collection_to_yaml(&collection).expect("tulis yaml");
        assert!(text.contains("name: API Toko"), "{text}");
        assert!(text.contains("method: POST"), "{text}");
        let back = collection_from_yaml(&text).expect("baca yaml");
        assert_eq!(back, collection);
    }

    #[test]
    fn yaml_environment_settings_history_roundtrip() {
        let mut env = Environment::new("lokal");
        env.variables
            .insert("baseUrl".to_string(), "http://localhost:3000".to_string());
        env.secrets.push("token".to_string());
        let text = environment_to_yaml(&env).expect("env yaml");
        assert_eq!(environment_from_yaml(&text).expect("env baca"), env);

        let settings = Settings::default();
        let text = to_yaml(&settings).expect("settings yaml");
        let back: Settings = from_yaml(&text).expect("settings baca");
        assert_eq!(back, settings);

        let entry = HistoryEntry::new(
            "2026-12-14 01:00:00".to_string(),
            ApiRequest::new("ambil", Method::Get, "https://a.b"),
            &domain::models::ApiResponse {
                status: 200,
                headers: vec![domain::models::Header::new("x-uji", "1")],
                body: "{\"ok\":true}".to_string(),
                duration_ms: 123,
                size_bytes: 11,
                timing: None,
            },
        );
        let text = to_yaml(&vec![entry.clone()]).expect("history yaml");
        let back: Vec<HistoryEntry> = from_yaml(&text).expect("history baca");
        assert_eq!(back, vec![entry]);
    }

    #[test]
    fn json_lama_tetap_terbaca() {
        let collection = contoh_collection();
        let json = serde_json::to_string_pretty(&collection).expect("json lama");
        let back = collection_from_yaml(&json).expect("baca json lama");
        assert_eq!(back, collection);

        // Format paling lama: body string polos.
        let lama = r#"{"name":"Lama","requests":[{"name":"x","method":"POST","url":"https://a.b","body":"{\"a\":1}"}]}"#;
        let back = collection_from_yaml(lama).expect("baca format lama");
        assert_eq!(
            back.requests[0].body,
            RequestBody::Json("{\"a\":1}".to_string())
        );
    }
}
