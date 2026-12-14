//! Modul: `codec` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

pub(crate) fn presets_to_text(presets: &[RequestPreset]) -> String {
    presets
        .iter()
        .map(|preset| {
            let headers = preset
                .headers
                .iter()
                .map(|header| format!("{}: {}", header.name, header.value))
                .collect::<Vec<_>>()
                .join("; ");
            format!(
                "{} | {} | {} | {}",
                preset.name,
                preset
                    .method
                    .map_or_else(|| "GET".to_string(), |m| m.to_string()),
                preset.url,
                headers
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn presets_from_text(text: &str) -> Vec<RequestPreset> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let mut parts = line.splitn(4, '|');
            let name = parts.next()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            let method = parts
                .next()
                .and_then(|part| part.trim().parse::<Method>().ok());
            let url = parts.next().map_or_default(|part| part.trim().to_string());
            let headers = parts.next().map_or_default(|part| {
                part.split(';')
                    .filter_map(|header| {
                        let (name, value) = header.split_once(':')?;
                        if name.trim().is_empty() {
                            None
                        } else {
                            Some(Header::new(name.trim(), value.trim()))
                        }
                    })
                    .collect()
            });
            Some(RequestPreset {
                name,
                method,
                url,
                headers,
                auth: Auth::Inherit,
                body: domain::models::RequestBody::None,
            })
        })
        .collect()
}

pub(crate) fn advanced_to_text(collection: &Collection) -> String {
    let mut lines = Vec::new();
    for path in &collection.protobuf.proto_paths {
        lines.push(format!("proto={path}"));
    }
    for dir in &collection.protobuf.import_dirs {
        lines.push(format!("proto-import={dir}"));
    }
    if let Some(proxy) = &collection.proxy {
        lines.push(format!("proxy-mode={}", proxy.mode.label()));
        if !proxy.url.is_empty() {
            lines.push(format!("proxy-url={}", proxy.url));
        }
        if !proxy.bypass.is_empty() {
            lines.push(format!("proxy-bypass={}", proxy.bypass));
        }
        if !proxy.pac_url.is_empty() {
            lines.push(format!("proxy-pac={}", proxy.pac_url));
        }
    }
    for cert in &collection.client_certs {
        if cert.passphrase.is_empty() {
            lines.push(format!("cert={}={}", cert.host, cert.cert_path));
        } else {
            lines.push(format!(
                "cert={}={}|{}",
                cert.host, cert.cert_path, cert.passphrase
            ));
        }
    }
    if !collection.custom_ca_path.is_empty() {
        lines.push(format!("ca={}", collection.custom_ca_path));
    }
    if let Some(sync) = &collection.openapi {
        if !sync.source.is_empty() {
            lines.push(format!("openapi={}", sync.source));
        }
    }
    lines.join("\n")
}

pub(crate) fn apply_advanced_text(collection: &mut Collection, text: &str) {
    let mut protobuf = ProtobufSettings::default();
    let mut proxy: Option<CollectionProxy> = None;
    let mut certs = Vec::new();
    let mut ca = String::new();
    let mut openapi_source: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "proto" if !value.is_empty() => protobuf.proto_paths.push(value.to_string()),
            "proto-import" if !value.is_empty() => {
                protobuf.import_dirs.push(value.to_string());
            }
            "proxy-mode" => {
                let mode = match value.to_ascii_lowercase().as_str() {
                    "manual" => ProxyMode::Manual,
                    "system" => ProxyMode::System,
                    "pac" => ProxyMode::Pac,
                    _ => ProxyMode::Off,
                };
                proxy.get_or_insert_with(CollectionProxy::default).mode = mode;
            }
            "proxy-url" => {
                proxy.get_or_insert_with(CollectionProxy::default).url = value.to_string();
            }
            "proxy-bypass" => {
                proxy.get_or_insert_with(CollectionProxy::default).bypass = value.to_string();
            }
            "proxy-pac" => {
                proxy.get_or_insert_with(CollectionProxy::default).pac_url = value.to_string();
            }
            "cert" => {
                if let Some((host, rest)) = value.split_once('=') {
                    let (path, passphrase) = match rest.split_once('|') {
                        Some((path, passphrase)) => (path.trim(), passphrase.trim()),
                        None => (rest.trim(), ""),
                    };
                    if !host.trim().is_empty() && !path.is_empty() {
                        certs.push(ClientCert {
                            host: host.trim().to_string(),
                            cert_path: path.to_string(),
                            passphrase: passphrase.to_string(),
                        });
                    }
                }
            }
            "ca" => ca = value.to_string(),
            "openapi" => openapi_source = Some(value.to_string()),
            _ => {}
        }
    }
    collection.protobuf = protobuf;
    collection.proxy = proxy;
    collection.client_certs = certs;
    collection.custom_ca_path = ca;
    if let Some(source) = openapi_source {
        match &mut collection.openapi {
            Some(sync) => sync.source = source,
            None => {
                collection.openapi = Some(domain::spec::OpenApiSync {
                    source,
                    ..domain::spec::OpenApiSync::default()
                });
            }
        }
    }
}

pub(crate) fn vars_to_text(vars: &[Variable]) -> String {
    vars.iter()
        .map(|var| {
            format!(
                "{}{}={}",
                if var.secret { "!" } else { "" },
                var.name,
                var.value
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn vars_from_text(text: &str) -> Vec<Variable> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (name, value) = line.split_once('=')?;
            let (secret, name) = match name.trim().strip_prefix('!') {
                Some(stripped) => (true, stripped),
                None => (false, name.trim()),
            };
            if name.is_empty() {
                return None;
            }
            Some(Variable {
                name: name.to_string(),
                value: value.trim().to_string(),
                secret,
                enabled: true,
            })
        })
        .collect()
}
