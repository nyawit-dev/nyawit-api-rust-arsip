//! Pembangun client reqwest dari Settings: proxy (off/manual+sistem
//! + bypass), CA kustom, dan sertifikat klien mTLS per host.
//!
//! Identity PEM dibaca langsung; key PEM terenkripsi PKCS#8 dan
//! PKCS#12 modern (PBES2 + PBKDF2 + AES-CBC, default OpenSSL 3)
//! didekripsi di sini dengan parser DER minimal, karena reqwest
//! rustls tidak mendukung PKCS#12. PKCS#12 legacy (PBE SHA1/RC2/3DES)
//! jatuh ke crate `p12`.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use aes::cipher::{block_padding::Pkcs7, BlockModeDecrypt, KeyIvInit};
use domain::auth::{base64_decode, base64_encode, pbkdf2_hmac};
use domain::models::{ProxyMode, Settings};

use crate::engine::EngineError;

/// Client reqwest sesuai settings untuk host tujuan (mTLS per host).
/// Redirect selalu manual di engine (cookie/auth per hop), jadi
/// policy di sini `none`.
pub fn build_client(
    settings: &Settings,
    host: Option<&str>,
) -> Result<reqwest::Client, EngineError> {
    let url = host.map_or_else(String::new, |host| format!("https://{host}/"));
    build_client_for_url(settings, &url)
}

/// Client reqwest untuk URL target tertentu: proxy diresolusi
/// per URL (manual/system/PAC + bypass lewat `crate::net`),
/// CA kustom + mTLS per host dari Settings.
pub fn build_client_for_url(
    settings: &Settings,
    target_url: &str,
) -> Result<reqwest::Client, EngineError> {
    build_client_inner(settings, target_url, true, None)
}

/// Seperti [`build_client_for_url`], tetapi fase DNS dan
/// pembentukan koneksi (TCP+TLS) dicatat ke `recorder` untuk
/// rincian Timeline response. Lihat `crate::transport::timing`.
pub fn build_client_for_url_timed(
    settings: &Settings,
    target_url: &str,
    recorder: Arc<crate::transport::timing::TimingRecorder>,
) -> Result<reqwest::Client, EngineError> {
    build_client_inner(settings, target_url, true, Some(recorder))
}

/// Client untuk stream berumur panjang (SSE): tanpa timeout total
/// (timeout reqwest mencakup pembacaan body, jadi stream akan
/// diputus paksa di `timeout_secs`), hanya timeout koneksi awal
/// sebesar `timeout_secs`. Penghentian lewat flag stop transport.
pub fn build_streaming_client_for_url(
    settings: &Settings,
    target_url: &str,
) -> Result<reqwest::Client, EngineError> {
    build_client_inner(settings, target_url, false, None)
}

fn build_client_inner(
    settings: &Settings,
    target_url: &str,
    total_timeout: bool,
    recorder: Option<Arc<crate::transport::timing::TimingRecorder>>,
) -> Result<reqwest::Client, EngineError> {
    let host = crate::net::target_host_port(target_url).map(|(_, host, _)| host);
    let host = host.as_deref();
    let mut builder = reqwest::Client::builder()
        .user_agent("nyawit-api/0.3")
        .connect_timeout(Duration::from_secs(settings.timeout_secs.max(1)))
        .danger_accept_invalid_certs(!settings.verify_tls)
        .redirect(reqwest::redirect::Policy::none());
    if let Some(recorder) = recorder {
        builder = builder
            .dns_resolver(Arc::new(crate::transport::timing::TimingResolver::new(
                Arc::clone(&recorder),
            )))
            .connector_layer(crate::transport::timing::TimingLayer::new(recorder));
    }
    if total_timeout {
        builder = builder.timeout(Duration::from_secs(settings.timeout_secs.max(1)));
    }

    match settings.proxy_mode {
        ProxyMode::System => {}
        ProxyMode::Off | ProxyMode::Manual | ProxyMode::Pac => {
            builder = builder.no_proxy();
            if let Some(proxy_url) =
                crate::net::resolve_proxy(settings, target_url).map_err(EngineError::Config)?
            {
                let proxy = reqwest::Proxy::all(proxy_url.trim())
                    .map_err(|e| EngineError::Config(format!("proxy tidak valid: {e}")))?;
                builder = builder.proxy(proxy);
            }
        }
    }

    if !settings.custom_ca_path.trim().is_empty() {
        let path = settings.custom_ca_path.trim();
        let pem = std::fs::read(path).map_err(|source| EngineError::ReadFile {
            path: path.to_string(),
            source,
        })?;
        let certs = reqwest::Certificate::from_pem_bundle(&pem)
            .map_err(|e| EngineError::Config(format!("CA kustom {path} tidak valid: {e}")))?;
        for cert in certs {
            builder = builder.add_root_certificate(cert);
        }
    }

    if let Some(host) = host {
        if let Some(client_cert) = settings
            .client_certs
            .iter()
            .find(|entry| entry.matches_host(host) && !entry.cert_path.trim().is_empty())
        {
            let identity = load_identity(&client_cert.cert_path, &client_cert.passphrase)?;
            builder = builder.identity(identity);
        }
    }

    builder
        .build()
        .map_err(|e| EngineError::Config(format!("gagal membangun client HTTP: {e:?}")))
}

/// Muat identity mTLS dari file PEM atau PKCS#12 (`.p12`/`.pfx`).
pub fn load_identity(path: &str, passphrase: &str) -> Result<reqwest::Identity, EngineError> {
    let pem = identity_pem_bytes(path, passphrase)?;
    reqwest::Identity::from_pem(&pem)
        .map_err(|e| EngineError::Config(format!("identity {path} tidak valid: {e}")))
}

/// Byte PEM identity (cert chain + private key tak terenkripsi)
/// dari PEM/P12 — dipakai reqwest maupun rustls WS/gRPC.
pub fn identity_pem_bytes(path: &str, passphrase: &str) -> Result<Vec<u8>, EngineError> {
    let bytes = std::fs::read(path).map_err(|source| EngineError::ReadFile {
        path: path.to_string(),
        source,
    })?;
    let extension = std::path::Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default();
    if extension.eq_ignore_ascii_case("p12") || extension.eq_ignore_ascii_case("pfx") {
        pkcs12_to_pem(&bytes, passphrase)
            .map_err(|message| EngineError::Config(format!("PKCS#12 {path}: {message}")))
    } else {
        pem_identity_bytes(&bytes, passphrase)
            .map_err(|message| EngineError::Config(format!("PEM {path}: {message}")))
    }
}

/// PEM cert+key; bila key terenkripsi PKCS#8, dekripsi dulu.
fn pem_identity_bytes(bytes: &[u8], passphrase: &str) -> Result<Vec<u8>, String> {
    let text = String::from_utf8_lossy(bytes);
    if !text.contains("ENCRYPTED PRIVATE KEY") {
        return Ok(bytes.to_vec());
    }
    let mut out = String::new();
    for (label, der) in pem_blocks(&text) {
        if label == "ENCRYPTED PRIVATE KEY" {
            let key_der = decrypt_encrypted_private_key(&der, passphrase)
                .ok_or("gagal dekripsi private key (passphrase salah?)")?;
            out.push_str(&pem_encode("PRIVATE KEY", &key_der));
        } else {
            out.push_str(&pem_encode(&label, &der));
        }
    }
    Ok(out.into_bytes())
}

fn pem_blocks(text: &str) -> Vec<(String, Vec<u8>)> {
    let mut blocks = Vec::new();
    let mut label: Option<String> = None;
    let mut body = String::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("-----BEGIN ") {
            label = Some(rest.trim_end_matches('-').trim().to_string());
            body.clear();
        } else if line.starts_with("-----END ") {
            if let Some(label) = label.take() {
                if let Some(der) = base64_decode(&body) {
                    blocks.push((label, der));
                }
            }
        } else if label.is_some() && !line.contains(':') {
            body.push_str(line);
        }
    }
    blocks
}

fn pem_encode(label: &str, der: &[u8]) -> String {
    let encoded = base64_encode(der);
    let mut out = format!("-----BEGIN {label}-----\n");
    for chunk in encoded.as_bytes().chunks(64) {
        out.push_str(&String::from_utf8_lossy(chunk));
        out.push('\n');
    }
    let _ = writeln!(out, "-----END {label}-----");
    out
}

/// PKCS#12 -> PEM (cert chain + private key).
fn pkcs12_to_pem(bytes: &[u8], passphrase: &str) -> Result<Vec<u8>, String> {
    match pkcs12_modern(bytes, passphrase) {
        Ok(pem) => Ok(pem),
        Err(modern_error) => {
            // Fallback legacy PBE (RC2/3DES) lewat crate p12.
            let pfx = p12::PFX::parse(bytes)
                .map_err(|_| format!("tidak bisa dibaca ({modern_error})"))?;
            let certs = pfx
                .cert_bags(passphrase)
                .map_err(|_| "gagal membaca cert bag legacy".to_string())?;
            let keys = pfx
                .key_bags(passphrase)
                .map_err(|_| "gagal membaca key bag legacy".to_string())?;
            if certs.is_empty() || keys.is_empty() {
                return Err(format!(
                    "cert/key tidak ditemukan (passphrase salah? {modern_error})"
                ));
            }
            let mut pem = String::new();
            for cert in &certs {
                pem.push_str(&pem_encode("CERTIFICATE", cert));
            }
            pem.push_str(&pem_encode("PRIVATE KEY", &keys[0]));
            Ok(pem.into_bytes())
        }
    }
}

fn pkcs12_modern(bytes: &[u8], passphrase: &str) -> Result<Vec<u8>, String> {
    let pfx = parse_tlv(bytes).ok_or("DER tidak valid")?;
    let pfx_children = children(pfx.content);
    let auth_safe = pfx_children.get(1).ok_or("authSafe hilang")?;
    let auth_safe_children = children(auth_safe.content);
    let content = auth_safe_children.get(1).ok_or("konten authSafe hilang")?;
    let octet = children(content.content)
        .into_iter()
        .next()
        .ok_or("octet string authSafe hilang")?;
    let authenticated_safe = parse_tlv(octet.content).ok_or("AuthenticatedSafe tidak valid")?;

    let mut certs: Vec<Vec<u8>> = Vec::new();
    let mut key: Option<Vec<u8>> = None;
    for content_info in children(authenticated_safe.content) {
        let parts = children(content_info.content);
        let (Some(oid_tlv), Some(explicit)) = (parts.first(), parts.get(1)) else {
            continue;
        };
        let oid = decode_oid(oid_tlv.content);
        let inner = children(explicit.content)
            .into_iter()
            .next()
            .ok_or("konten ContentInfo kosong")?;
        let safe_contents_der: Vec<u8> = match oid.as_str() {
            // data: OCTET STRING berisi SafeContents
            "1.2.840.113549.1.7.1" => inner.content.to_vec(),
            // encryptedData
            "1.2.840.113549.1.7.6" => {
                let encrypted_data = inner;
                let data_parts = children(encrypted_data.content);
                let encrypted_info = data_parts.get(1).ok_or("EncryptedContentInfo hilang")?;
                let info_parts = children(encrypted_info.content);
                let algorithm = info_parts.get(1).ok_or("algoritma enkripsi hilang")?;
                let encrypted = info_parts.get(2).ok_or("konten terenkripsi hilang")?;
                decrypt_pbes2(algorithm, encrypted.content, passphrase)
                    .ok_or("dekripsi PBES2 gagal (passphrase salah?)")?
            }
            _ => continue,
        };
        let safe_contents = parse_tlv(&safe_contents_der).ok_or("SafeContents rusak")?;
        for bag in children(safe_contents.content) {
            collect_bag(&bag, passphrase, &mut certs, &mut key);
        }
    }
    if certs.is_empty() {
        return Err("tidak ada sertifikat di PKCS#12".to_string());
    }
    let key = key.ok_or("tidak ada private key di PKCS#12")?;
    let mut pem = String::new();
    for cert in &certs {
        pem.push_str(&pem_encode("CERTIFICATE", cert));
    }
    pem.push_str(&pem_encode("PRIVATE KEY", &key));
    Ok(pem.into_bytes())
}

fn collect_bag(
    bag: &Tlv<'_>,
    passphrase: &str,
    certs: &mut Vec<Vec<u8>>,
    key: &mut Option<Vec<u8>>,
) {
    let parts = children(bag.content);
    let (Some(oid_tlv), Some(explicit)) = (parts.first(), parts.get(1)) else {
        return;
    };
    let oid = decode_oid(oid_tlv.content);
    let Some(value) = children(explicit.content).into_iter().next() else {
        return;
    };
    match oid.as_str() {
        // keyBag: PrivateKeyInfo apa adanya
        "1.2.840.113549.1.12.10.1.1" => {
            *key = Some(value.full.to_vec());
        }
        // pkcs8ShroudedKeyBag: EncryptedPrivateKeyInfo
        "1.2.840.113549.1.12.10.1.2" => {
            if let Some(decrypted) = decrypt_encrypted_private_key(value.full, passphrase) {
                *key = Some(decrypted);
            }
        }
        // certBag: SEQ { OID x509, [0] { OCTET STRING cert } }
        "1.2.840.113549.1.12.10.1.3" => {
            let cert_parts = children(value.content);
            if let Some(explicit_cert) = cert_parts.get(1) {
                if let Some(octet) = children(explicit_cert.content).into_iter().next() {
                    certs.push(octet.content.to_vec());
                }
            }
        }
        _ => {}
    }
}

/// `EncryptedPrivateKeyInfo` ::= SEQ { algorithm, OCTET STRING data }
fn decrypt_encrypted_private_key(der: &[u8], passphrase: &str) -> Option<Vec<u8>> {
    let sequence = parse_tlv(der)?;
    let parts = children(sequence.content);
    let algorithm = parts.first()?;
    let encrypted = parts.get(1)?;
    decrypt_pbes2(algorithm, encrypted.content, passphrase)
}

/// Dekripsi PBES2 (PBKDF2-HMAC-SHA1/256 + AES-128/192/256-CBC).
fn decrypt_pbes2(algorithm: &Tlv<'_>, ciphertext: &[u8], passphrase: &str) -> Option<Vec<u8>> {
    let parts = children(algorithm.content);
    if decode_oid(parts.first()?.content) != "1.2.840.113549.1.5.13" {
        return None;
    }
    let params = children(parts.get(1)?.content);
    let kdf = children(params.first()?.content);
    if decode_oid(kdf.first()?.content) != "1.2.840.113549.1.5.12" {
        return None;
    }
    let kdf_params = children(kdf.get(1)?.content);
    let salt = kdf_params.first()?.content;
    let iterations = parse_int(kdf_params.get(1)?.content);
    let mut key_len: Option<usize> = None;
    let mut prf_sha256 = false;
    for extra in kdf_params.iter().skip(2) {
        if extra.tag == 0x02 {
            key_len = usize::try_from(parse_int(extra.content)).ok();
        } else if extra.tag == 0x30 {
            let prf = children(extra.content);
            prf_sha256 = decode_oid(prf.first()?.content) == "1.2.840.113549.2.9";
        }
    }
    let scheme = children(params.get(1)?.content);
    let scheme_oid = decode_oid(scheme.first()?.content);
    let iv = scheme.get(1)?.content;
    let aes_key_len = match scheme_oid.as_str() {
        "2.16.840.1.101.3.4.1.2" => 16,
        "2.16.840.1.101.3.4.1.22" => 24,
        "2.16.840.1.101.3.4.1.42" => 32,
        _ => return None,
    };
    let key = pbkdf2_hmac(
        passphrase.as_bytes(),
        salt,
        u32::try_from(iterations).ok()?,
        key_len.unwrap_or(aes_key_len),
        prf_sha256,
    );
    let mut buffer = ciphertext.to_vec();
    let plaintext: &[u8] = match aes_key_len {
        16 => {
            cbc::Decryptor::<aes::Aes128>::new(key.get(..16)?.try_into().ok()?, iv.try_into().ok()?)
                .decrypt_padded::<Pkcs7>(&mut buffer)
                .ok()?
        }
        24 => {
            cbc::Decryptor::<aes::Aes192>::new(key.get(..24)?.try_into().ok()?, iv.try_into().ok()?)
                .decrypt_padded::<Pkcs7>(&mut buffer)
                .ok()?
        }
        _ => {
            cbc::Decryptor::<aes::Aes256>::new(key.get(..32)?.try_into().ok()?, iv.try_into().ok()?)
                .decrypt_padded::<Pkcs7>(&mut buffer)
                .ok()?
        }
    };
    Some(plaintext.to_vec())
}

// ---------------------------------------------------------------------
// Parser DER minimal (TLV)
// ---------------------------------------------------------------------

struct Tlv<'a> {
    tag: u8,
    content: &'a [u8],
    full: &'a [u8],
}

fn parse_tlv(bytes: &[u8]) -> Option<Tlv<'_>> {
    let tag = *bytes.first()?;
    let first_len = *bytes.get(1)?;
    let (len, header_len) = if first_len & 0x80 == 0 {
        (usize::from(first_len), 2)
    } else {
        let count = usize::from(first_len & 0x7f);
        if count == 0 || count > 4 {
            return None;
        }
        let mut len = 0usize;
        for index in 0..count {
            len = (len << 8) | usize::from(*bytes.get(2 + index)?);
        }
        (len, 2 + count)
    };
    let content = bytes.get(header_len..header_len + len)?;
    Some(Tlv {
        tag,
        content,
        full: &bytes[..header_len + len],
    })
}

fn children(content: &[u8]) -> Vec<Tlv<'_>> {
    let mut out = Vec::new();
    let mut rest = content;
    while !rest.is_empty() {
        let Some(tlv) = parse_tlv(rest) else { break };
        let consumed = tlv.full.len();
        out.push(tlv);
        rest = &rest[consumed..];
    }
    out
}

fn decode_oid(content: &[u8]) -> String {
    if content.is_empty() {
        return String::new();
    }
    let mut parts = vec![
        (u32::from(content[0]) / 40).to_string(),
        (u32::from(content[0]) % 40).to_string(),
    ];
    let mut value = 0u32;
    for byte in &content[1..] {
        value = (value << 7) | u32::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            parts.push(value.to_string());
            value = 0;
        }
    }
    parts.join(".")
}

fn parse_int(content: &[u8]) -> i64 {
    let mut value = 0i64;
    for byte in content {
        value = (value << 8) | i64::from(*byte);
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oid_dan_tlv() {
        // OID 1.2.840.113549.1.5.13 (PBES2)
        let der = [
            0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0d,
        ];
        let tlv = parse_tlv(&der).expect("tlv");
        assert_eq!(decode_oid(tlv.content), "1.2.840.113549.1.5.13");
    }

    #[test]
    fn pem_blocks_roundtrip() {
        let pem = pem_encode("CERTIFICATE", &[1, 2, 3, 4, 5]);
        let blocks = pem_blocks(&pem);
        assert_eq!(
            blocks,
            vec![("CERTIFICATE".to_string(), vec![1, 2, 3, 4, 5])]
        );
    }
}
