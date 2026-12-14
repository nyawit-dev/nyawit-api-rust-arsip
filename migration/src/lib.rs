//! migration: konverter format Nyawit API (keputusan pengguna
//! 2026-12-14) — modul sendiri di `pkg/migration/`.
//!
//! Isi: import Postman (collection + environment), import Bruno
//! (folder `.bru` sebagai sumber import saja, BUKAN format simpan),
//! import Insomnia v4, import `OpenAPI` 3/Swagger 2, import WSDL
//! (SOAP), paste cURL, format YAML milik sendiri
//! (`nama.nyawit.yaml` / `nama.nyawit-env.yaml`), export
//! Postman/YAML/OpenAPI, dan codegen snippet
//! (curl/httpie/JS fetch/Python requests/Go/Rust reqwest).
//!
//! Aturan arsitektur: crate ini HANYA bergantung model domain
//! (`domain::models` dst) — tidak tahu core/app/CLI/GPUI.
//! App/CLI/core memakai crate ini untuk import/export dan
//! baca/tulis YAML; use case import/export tinggal di sini
//! (`usecase`) karena konverter bukan aturan bisnis domain dan
//! domain tidak boleh bergantung ke crate ini (siklus).

use std::path::Path;

use domain::models::{Collection, Environment};

pub mod bruno;
pub mod codegen;
pub mod curl;
pub mod html_docs;
pub mod insomnia;
pub mod openapi;
pub mod opencollection;
pub mod postman;
pub mod postman_script;
pub mod usecase;
pub mod wsdl;
pub mod yaml;
pub mod zip_archive;

pub use bruno::{import_bruno_dir, parse_bru_environment, parse_bru_request};
pub use codegen::{generate_code, CodegenTarget};
pub use curl::parse_curl;
pub use html_docs::generate_html_docs;
pub use insomnia::{import_insomnia, import_insomnia_any, import_insomnia_v5};
pub use openapi::{
    export_openapi, import_openapi, mock_from_openapi, spec_endpoints, spec_info,
    sync_collection_from_openapi,
};
pub use opencollection::{export_opencollection, import_opencollection};
pub use postman::{
    export_postman, export_postman_environment, import_postman, import_postman_environment,
};
pub use postman_script::translate_postman_script;
pub use usecase::{ExportCollectionUseCase, ImportCollectionUseCase};
pub use wsdl::import_wsdl;
pub use yaml::{
    collection_from_yaml, collection_to_yaml, environment_from_yaml, environment_to_yaml,
};
pub use zip_archive::{export_collection_zip, import_collection_zip, read_zip, write_zip};

/// Format sumber import yang dikenali auto-detect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportFormat {
    Postman,
    Bruno,
    OpenApi,
    Insomnia,
    Wsdl,
    Yaml,
    Curl,
    OpenCollection,
    Zip,
}

impl ImportFormat {
    pub fn from_label(label: &str) -> Result<Self, String> {
        match label.trim().to_ascii_lowercase().as_str() {
            "postman" => Ok(Self::Postman),
            "bruno" | "bru" => Ok(Self::Bruno),
            "openapi" | "swagger" => Ok(Self::OpenApi),
            "insomnia" => Ok(Self::Insomnia),
            "wsdl" | "soap" => Ok(Self::Wsdl),
            "yaml" | "yml" | "nyawit" => Ok(Self::Yaml),
            "curl" => Ok(Self::Curl),
            "opencollection" | "oc" => Ok(Self::OpenCollection),
            "zip" => Ok(Self::Zip),
            other => Err(format!(
                "format import tidak dikenal: {other} \
                 (postman|bruno|openapi|insomnia|wsdl|yaml|curl|opencollection|zip)"
            )),
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Postman => "Postman",
            Self::Bruno => "Bruno",
            Self::OpenApi => "OpenAPI",
            Self::Insomnia => "Insomnia",
            Self::Wsdl => "WSDL",
            Self::Yaml => "YAML Nyawit",
            Self::Curl => "cURL",
            Self::OpenCollection => "OpenCollection",
            Self::Zip => "ZIP",
        }
    }
}

/// Hasil import: collection + environment yang ikut terbawa
/// (Bruno/Insomnia/Postman-env). Import environment saja
/// menghasilkan collection kosong (tidak disimpan pemanggil).
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedCollection {
    pub collection: Collection,
    pub environments: Vec<Environment>,
    pub format: ImportFormat,
    /// Masalah per-file yang dilewati saat import (mis. satu
    /// file `.bru` rusak di folder Bruno): import tetap jalan,
    /// pemanggil menampilkan daftar ini ke pengguna.
    pub warnings: Vec<String>,
}

/// Format tujuan export collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Postman,
    Yaml,
    OpenApi,
    OpenCollection,
    HtmlDocs,
    Zip,
}

impl ExportFormat {
    pub fn from_label(label: &str) -> Result<Self, String> {
        match label.trim().to_ascii_lowercase().as_str() {
            "postman" => Ok(Self::Postman),
            "yaml" | "yml" | "nyawit" => Ok(Self::Yaml),
            "openapi" | "swagger" => Ok(Self::OpenApi),
            "opencollection" | "oc" => Ok(Self::OpenCollection),
            "html" | "docs" | "html-docs" => Ok(Self::HtmlDocs),
            "zip" => Ok(Self::Zip),
            other => Err(format!(
                "format export tidak dikenal: {other} (postman|yaml|openapi|opencollection|html|zip)"
            )),
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Postman => "Postman",
            Self::Yaml => "YAML Nyawit",
            Self::OpenApi => "OpenAPI",
            Self::OpenCollection => "OpenCollection",
            Self::HtmlDocs => "Dokumentasi HTML",
            Self::Zip => "ZIP",
        }
    }

    /// Ekstensi file keluaran yang disarankan.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Postman => "postman_collection.json",
            Self::Yaml => "nyawit.yaml",
            Self::OpenApi => "openapi.yaml",
            Self::OpenCollection => "opencollection.yaml",
            Self::HtmlDocs => "docs.html",
            Self::Zip => "zip",
        }
    }
}

/// Export collection ke format tujuan.
pub fn export_collection(collection: &Collection, format: ExportFormat) -> Result<String, String> {
    // Passphrase sertifikat collection tidak ikut export.
    let mut redacted;
    let collection = if collection
        .client_certs
        .iter()
        .any(|cert| !cert.passphrase.is_empty())
    {
        redacted = collection.clone();
        for cert in &mut redacted.client_certs {
            cert.passphrase.clear();
        }
        &redacted
    } else {
        collection
    };
    match format {
        ExportFormat::Postman => Ok(export_postman(collection)),
        ExportFormat::Yaml => collection_to_yaml(collection),
        ExportFormat::OpenApi => export_openapi(collection),
        ExportFormat::OpenCollection => export_opencollection(collection),
        ExportFormat::HtmlDocs => Ok(generate_html_docs(collection)),
        ExportFormat::Zip => Err("export ZIP biner: pakai export_collection_zip".to_string()),
    }
}

/// Export environment: YAML kita atau environment Postman.
pub fn export_environment(env: &Environment, format: ExportFormat) -> Result<String, String> {
    match format {
        ExportFormat::Yaml => environment_to_yaml(env),
        ExportFormat::Postman => Ok(export_postman_environment(env)),
        ExportFormat::OpenApi
        | ExportFormat::OpenCollection
        | ExportFormat::HtmlDocs
        | ExportFormat::Zip => Err("environment hanya bisa di-export ke YAML/Postman".to_string()),
    }
}

/// Deteksi format dari isi teks (+ petunjuk nama file bila ada).
#[must_use]
pub fn detect_format(text: &str, filename_hint: Option<&str>) -> Option<ImportFormat> {
    let trimmed = text.trim_start().trim_start_matches('$').trim_start();
    if trimmed.starts_with("curl ") || trimmed.starts_with("curl\t") {
        return Some(ImportFormat::Curl);
    }
    if let Some(hint) = filename_hint {
        let extension = Path::new(hint).extension();
        if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("bru")) {
            return Some(ImportFormat::Bruno);
        }
        if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("wsdl")) {
            return Some(ImportFormat::Wsdl);
        }
    }
    if trimmed.starts_with('<') && text.contains("definitions") {
        return Some(ImportFormat::Wsdl);
    }
    // JSON/YAML terstruktur: putuskan dari kunci khasnya.
    if let Ok(value) = openapi::parse_openapi_document(text) {
        if value.get("openapi").is_some() || value.get("swagger").is_some() {
            return Some(ImportFormat::OpenApi);
        }
        if value
            .get("resources")
            .is_some_and(serde_json::Value::is_array)
        {
            return Some(ImportFormat::Insomnia);
        }
        if value
            .get("type")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|kind| kind.contains("insomnia"))
        {
            return Some(ImportFormat::Insomnia);
        }
        if postman::is_postman_environment(&value) {
            return Some(ImportFormat::Postman);
        }
        if value.get("info").is_some() && value.get("item").is_some() {
            return Some(ImportFormat::Postman);
        }
        if value.get("opencollection").is_some() {
            return Some(ImportFormat::OpenCollection);
        }
        if value.get("requests").is_some() || value.get("variables").is_some() {
            return Some(ImportFormat::Yaml);
        }
    }
    // Teks .bru tanpa nama file: blok meta/method khas Bruno.
    let blocks = bruno::parse_bru_blocks(text);
    if blocks.iter().any(|block| {
        matches!(
            block.name.as_str(),
            "meta" | "get" | "post" | "put" | "patch" | "delete" | "vars"
        )
    }) {
        return Some(ImportFormat::Bruno);
    }
    None
}

/// Import dari teks dengan format eksplisit.
pub fn import_text_as(
    text: &str,
    format: ImportFormat,
    name_hint: &str,
) -> Result<ImportedCollection, String> {
    match format {
        ImportFormat::Postman => {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(text) {
                if postman::is_postman_environment(&value) {
                    let env = import_postman_environment(text)?;
                    return Ok(ImportedCollection {
                        collection: Collection {
                            name: env.name.clone(),
                            ..Collection::default()
                        },
                        environments: vec![env],
                        format,
                        warnings: Vec::new(),
                    });
                }
            }
            Ok(ImportedCollection {
                collection: import_postman(text)?,
                environments: Vec::new(),
                format,
                warnings: Vec::new(),
            })
        }
        ImportFormat::Bruno => {
            if bruno::is_bru_environment(text) {
                let env = parse_bru_environment(text, name_hint);
                return Ok(ImportedCollection {
                    collection: Collection {
                        name: env.name.clone(),
                        ..Collection::default()
                    },
                    environments: vec![env],
                    format,
                    warnings: Vec::new(),
                });
            }
            let request = parse_bru_request(text, name_hint)?;
            Ok(ImportedCollection {
                collection: Collection {
                    name: request.name.clone(),
                    requests: vec![request],
                    ..Collection::default()
                },
                environments: Vec::new(),
                format,
                warnings: Vec::new(),
            })
        }
        ImportFormat::OpenApi => import_openapi(text),
        ImportFormat::Insomnia => import_insomnia_any(text),
        ImportFormat::Wsdl => import_wsdl(text),
        ImportFormat::Yaml => {
            // Collection kita, atau environment kita bila tidak
            // punya requests.
            if let Ok(collection) = collection_from_yaml(text) {
                if !collection.requests.is_empty() {
                    return Ok(ImportedCollection {
                        collection,
                        environments: Vec::new(),
                        format,
                        warnings: Vec::new(),
                    });
                }
            }
            let env = environment_from_yaml(text)?;
            if env.variables.is_empty() {
                return Err(
                    "file YAML bukan collection/environment Nyawit yang dikenal".to_string()
                );
            }
            Ok(ImportedCollection {
                collection: Collection {
                    name: env.name.clone(),
                    ..Collection::default()
                },
                environments: vec![env],
                format,
                warnings: Vec::new(),
            })
        }
        ImportFormat::OpenCollection => import_opencollection(text),
        ImportFormat::Zip => Err("import ZIP lewat import_path (biner)".to_string()),
        ImportFormat::Curl => {
            let request = parse_curl(text)?;
            Ok(ImportedCollection {
                collection: Collection {
                    name: request.name.clone(),
                    requests: vec![request],
                    ..Collection::default()
                },
                environments: Vec::new(),
                format,
                warnings: Vec::new(),
            })
        }
    }
}

/// Import dari teks, format dideteksi otomatis.
pub fn import_text(text: &str, filename_hint: Option<&str>) -> Result<ImportedCollection, String> {
    let format = detect_format(text, filename_hint).ok_or_else(|| {
        "format tidak dikenali (didukung: Postman, Bruno .bru, OpenAPI/Swagger, \
         Insomnia, WSDL, YAML Nyawit, cURL, OpenCollection, ZIP)"
            .to_string()
    })?;
    let name_hint = filename_hint
        .and_then(|hint| Path::new(hint).file_stem())
        .map_or_else(
            || "import".to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
    import_text_as(text, format, &name_hint)
}

/// Import dari path: folder = collection Bruno (atau
/// `OpenCollection` YAML); file `bruno.json` = folder
/// collection-nya; file lain = deteksi otomatis dari isi +
/// nama file.
pub fn import_path(path: &Path) -> Result<ImportedCollection, String> {
    if !path.exists() {
        return Err(format!(
            "path {} tidak ditemukan; periksa lagi folder/file yang dipilih \
             (folder collection Bruno, file bruno.json, atau satu file .bru)",
            path.display()
        ));
    }
    if path.is_dir() {
        // Bruno format baru (OpenCollection): folder berisi
        // opencollection.yml tanpa file .bru sama sekali.
        for candidate in ["opencollection.yml", "opencollection.yaml"] {
            let file = path.join(candidate);
            if file.is_file() && !path.join("bruno.json").is_file() {
                let text = std::fs::read_to_string(&file)
                    .map_err(|e| format!("gagal membaca {}: {e}", file.display()))?;
                return import_opencollection(&text);
            }
        }
        return import_bruno_dir(path);
    }
    if path
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("bruno.json"))
    {
        if let Some(parent) = path.parent() {
            return import_bruno_dir(parent);
        }
    }
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    {
        let bytes =
            std::fs::read(path).map_err(|e| format!("gagal membaca {}: {e}", path.display()))?;
        return import_collection_zip(&bytes);
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("gagal membaca {}: {e}", path.display()))?;
    import_text(&text, path.file_name().and_then(|name| name.to_str()))
}

/// Baca collection format kita (YAML `*.nyawit.yaml` atau JSON
/// lama); bila bukan, coba import format lain (untuk CLI
/// run/export/codegen yang menerima file apa pun yang dikenal).
pub fn load_collection_text(text: &str, filename_hint: Option<&str>) -> Result<Collection, String> {
    if let Ok(collection) = collection_from_yaml(text) {
        if !collection.requests.is_empty() {
            return Ok(collection);
        }
    }
    Ok(import_text(text, filename_hint)?.collection)
}

/// Baca environment format kita (YAML/JSON lama), environment
/// Postman, atau file environment Bruno.
pub fn load_environment_text(
    text: &str,
    filename_hint: Option<&str>,
) -> Result<Environment, String> {
    if let Ok(env) = environment_from_yaml(text) {
        if !env.variables.is_empty() {
            return Ok(env);
        }
    }
    let imported = import_text(text, filename_hint)?;
    imported
        .environments
        .into_iter()
        .next()
        .ok_or_else(|| "file tidak berisi environment".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deteksi_format_otomatis() {
        assert_eq!(
            detect_format("curl https://a.b", None),
            Some(ImportFormat::Curl)
        );
        assert_eq!(
            detect_format(r#"{"info":{"name":"x"},"item":[]}"#, None),
            Some(ImportFormat::Postman)
        );
        assert_eq!(
            detect_format(
                "openapi: 3.0.0\ninfo: {title: x, version: '1'}\npaths: {}",
                None
            ),
            Some(ImportFormat::OpenApi)
        );
        assert_eq!(
            detect_format(r#"{"_type":"export","resources":[]}"#, None),
            Some(ImportFormat::Insomnia)
        );
        assert_eq!(
            detect_format("name: Toko\nrequests: []\n", Some("toko.nyawit.yaml")),
            Some(ImportFormat::Yaml)
        );
        assert_eq!(
            detect_format(
                "meta {\n  name: X\n}\n\nget {\n  url: https://a.b\n}\n",
                None
            ),
            Some(ImportFormat::Bruno)
        );
        assert_eq!(
            detect_format("<wsdl:definitions></wsdl:definitions>", Some("x.wsdl")),
            Some(ImportFormat::Wsdl)
        );
    }

    #[test]
    fn import_yaml_dan_curl_teks() {
        let yaml = "name: Toko\nrequests:\n  - name: Daftar\n    method: GET\n    url: https://a.b/produk\n";
        let imported = import_text(yaml, Some("toko.nyawit.yaml")).expect("yaml");
        assert_eq!(imported.format, ImportFormat::Yaml);
        assert_eq!(imported.collection.requests.len(), 1);

        let imported = import_text("curl https://a.b/produk", None).expect("curl");
        assert_eq!(imported.format, ImportFormat::Curl);
        assert_eq!(imported.collection.requests[0].url, "https://a.b/produk");
    }
}
