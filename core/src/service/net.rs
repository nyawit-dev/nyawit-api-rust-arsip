//! Jaringan bersama HTTP/WebSocket/gRPC (putaran poles A):
//! resolusi proxy dari Settings (off/manual/system/PAC + bypass),
//! dial TCP lewat proxy HTTP CONNECT / SOCKS5 / SOCKS4, dan
//! konfigurasi rustls (CA kustom + mTLS per host + verify toggle)
//! untuk transport yang tidak memakai reqwest (WS/gRPC).

use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;

use domain::models::{ProxyMode, Settings};
use domain::pac::{evaluate_pac, proxy_bypassed, ProxyDecision};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Stream TCP/TLS yang bisa dibaca+ditulis (untuk WS di atas
/// proxy/TLS sendiri).
pub trait AsyncReadWrite: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send {}
impl<T> AsyncReadWrite for T where T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send {}

/// Host + port + skema dari URL target (`ws/wss/http/https/grpc(s)`).
pub fn target_host_port(url: &str) -> Option<(String, String, u16)> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit('@').next()?;
    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        let (host, tail) = stripped.split_once(']')?;
        let port = tail
            .strip_prefix(':')
            .and_then(|p| p.parse().ok())
            .unwrap_or_else(|| default_port(scheme));
        (host.to_string(), port)
    } else {
        match authority.rsplit_once(':') {
            Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) && !port.is_empty() => {
                (host.to_string(), port.parse().ok()?)
            }
            _ => (authority.to_string(), default_port(scheme)),
        }
    };
    if host.is_empty() {
        return None;
    }
    Some((scheme.to_ascii_lowercase(), host, port))
}

fn default_port(scheme: &str) -> u16 {
    match scheme {
        "https" | "wss" | "grpcs" => 443,
        _ => 80,
    }
}

/// Proxy efektif untuk satu URL target menurut Settings.
/// `Ok(None)` = langsung (DIRECT). Mode PAC mengevaluasi
/// `FindProxyForURL` subset `domain::pac` dari file lokal / URL http.
pub fn resolve_proxy(settings: &Settings, target_url: &str) -> Result<Option<String>, String> {
    let Some((scheme, host, _)) = target_host_port(target_url) else {
        return Ok(None);
    };
    match settings.proxy_mode {
        ProxyMode::Off => Ok(None),
        ProxyMode::Manual => {
            let proxy = settings.proxy_url.trim();
            if proxy.is_empty() || proxy_bypassed(&settings.proxy_bypass, &host) {
                Ok(None)
            } else {
                Ok(Some(proxy.to_string()))
            }
        }
        ProxyMode::System => {
            let bypass = std::env::var("NO_PROXY")
                .or_else(|_| std::env::var("no_proxy"))
                .unwrap_or_default();
            if proxy_bypassed(&bypass, &host) {
                return Ok(None);
            }
            let keys: &[&str] = match scheme.as_str() {
                "https" | "wss" | "grpcs" => {
                    &["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"]
                }
                _ => &["HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"],
            };
            Ok(keys
                .iter()
                .find_map(|key| std::env::var(key).ok())
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty()))
        }
        ProxyMode::Pac => {
            if proxy_bypassed(&settings.proxy_bypass, &host) {
                return Ok(None);
            }
            let source = load_pac_source(settings.proxy_pac_url.trim())?;
            match evaluate_pac(&source, target_url, &host) {
                ProxyDecision::Direct => Ok(None),
                ProxyDecision::Proxy(proxy) => Ok(Some(proxy)),
            }
        }
    }
}

/// Muat isi PAC: path file lokal, atau URL `http://` (GET polos).
/// URL `https://` PAC ditolak jelas (fetch sinkron tanpa TLS di
/// jalur ini; unduh dulu ke file lokal).
pub fn load_pac_source(source: &str) -> Result<String, String> {
    if source.is_empty() {
        return Err("mode proxy PAC aktif tetapi sumber PAC kosong (isi path file .pac / URL http di Preferences > Proxy)".to_string());
    }
    if let Some(rest) = source.strip_prefix("http://") {
        return fetch_http_text(rest);
    }
    if source.starts_with("https://") {
        return Err(format!(
            "sumber PAC https belum didukung ({source}); unduh file .pac lalu pakai path lokal"
        ));
    }
    let path = source.strip_prefix("file://").unwrap_or(source);
    std::fs::read_to_string(path).map_err(|error| format!("gagal membaca file PAC {path}: {error}"))
}

fn fetch_http_text(rest: &str) -> Result<String, String> {
    let (authority, path) = match rest.split_once('/') {
        Some((authority, path)) => (authority, format!("/{path}")),
        None => (rest, "/".to_string()),
    };
    let mut stream = std::net::TcpStream::connect(authority)
        .map_err(|error| format!("gagal mengambil PAC dari http://{authority}: {error}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| error.to_string())?;
    let host = authority.split(':').next().unwrap_or(authority);
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
    )
    .map_err(|error| format!("gagal meminta PAC: {error}"))?;
    let mut raw = String::new();
    stream
        .read_to_string(&mut raw)
        .map_err(|error| format!("gagal membaca PAC: {error}"))?;
    let (head, body) = raw
        .split_once("\r\n\r\n")
        .ok_or("respons PAC tidak valid (tanpa header)")?;
    if !head.lines().next().unwrap_or_default().contains(" 200") {
        return Err(format!(
            "mengambil PAC gagal: {}",
            head.lines().next().unwrap_or("status tidak dikenal")
        ));
    }
    Ok(body.to_string())
}

/// Dial TCP ke target, langsung atau lewat proxy
/// (`http://` CONNECT, `https://` CONNECT dianggap http polos ke
/// proxy — proxy TLS tidak didukung, `socks5://`, `socks4://`).
pub async fn dial(
    proxy_url: Option<&str>,
    target_host: &str,
    target_port: u16,
) -> Result<TcpStream, String> {
    let Some(proxy_url) = proxy_url else {
        return TcpStream::connect((target_host, target_port))
            .await
            .map_err(|error| format!("gagal terhubung ke {target_host}:{target_port}: {error}"));
    };
    let (scheme, host, port) =
        target_host_port(proxy_url).ok_or_else(|| format!("URL proxy tidak valid: {proxy_url}"))?;
    let mut stream = TcpStream::connect((host.as_str(), port))
        .await
        .map_err(|error| format!("gagal terhubung ke proxy {host}:{port}: {error}"))?;
    match scheme.as_str() {
        "http" | "https" => {
            let authority = format!("{target_host}:{target_port}");
            let mut request = format!(
                "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\nProxy-Connection: keep-alive\r\n"
            );
            if let Some(auth) = proxy_basic_auth(proxy_url) {
                request.push_str("Proxy-Authorization: Basic ");
                request.push_str(&auth);
                request.push_str("\r\n");
            }
            request.push_str("\r\n");
            stream
                .write_all(request.as_bytes())
                .await
                .map_err(|error| format!("CONNECT proxy gagal dikirim: {error}"))?;
            let head = read_http_head(&mut stream).await?;
            let status = head.lines().next().unwrap_or_default();
            if !status.contains(" 200") {
                return Err(format!("proxy menolak CONNECT {authority}: {status}"));
            }
            Ok(stream)
        }
        "socks5" | "socks5h" => {
            socks5_handshake(&mut stream, proxy_url, target_host, target_port).await?;
            Ok(stream)
        }
        "socks4" | "socks4a" => {
            socks4_handshake(&mut stream, target_host, target_port).await?;
            Ok(stream)
        }
        other => Err(format!("skema proxy {other} tidak didukung untuk WS/gRPC")),
    }
}

fn proxy_userinfo(proxy_url: &str) -> Option<(String, String)> {
    let rest = proxy_url.split_once("://")?.1;
    let authority = rest.split('/').next()?;
    let (userinfo, _) = authority.rsplit_once('@')?;
    let (user, password) = userinfo.split_once(':').unwrap_or((userinfo, ""));
    Some((percent_decode(user), percent_decode(password)))
}

fn proxy_basic_auth(proxy_url: &str) -> Option<String> {
    let (user, password) = proxy_userinfo(proxy_url)?;
    Some(domain::auth::base64_encode(
        format!("{user}:{password}").as_bytes(),
    ))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(value) = u8::from_str_radix(&text[i + 1..i + 3], 16) {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

async fn read_http_head(stream: &mut TcpStream) -> Result<String, String> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        let read = stream
            .read(&mut chunk)
            .await
            .map_err(|error| format!("membaca respons proxy gagal: {error}"))?;
        if read == 0 {
            return Err("proxy menutup koneksi saat CONNECT".to_string());
        }
        buffer.extend_from_slice(&chunk[..read]);
        if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
        if buffer.len() > 16 * 1024 {
            return Err("respons CONNECT proxy terlalu besar".to_string());
        }
    }
    Ok(String::from_utf8_lossy(&buffer).into_owned())
}

async fn socks5_handshake(
    stream: &mut TcpStream,
    proxy_url: &str,
    target_host: &str,
    target_port: u16,
) -> Result<(), String> {
    let userinfo = proxy_userinfo(proxy_url);
    let methods: &[u8] = if userinfo.is_some() {
        &[0x00, 0x02]
    } else {
        &[0x00]
    };
    let mut greeting = vec![0x05, u8::try_from(methods.len()).unwrap_or(1)];
    greeting.extend_from_slice(methods);
    stream
        .write_all(&greeting)
        .await
        .map_err(|error| format!("SOCKS5 greeting gagal: {error}"))?;
    let mut reply = [0u8; 2];
    stream
        .read_exact(&mut reply)
        .await
        .map_err(|error| format!("SOCKS5 greeting gagal dibaca: {error}"))?;
    if reply[0] != 0x05 {
        return Err("proxy bukan SOCKS5".to_string());
    }
    match reply[1] {
        0x00 => {}
        0x02 => {
            let (user, password) = userinfo.unwrap_or_default();
            let mut auth = vec![0x01, u8::try_from(user.len()).unwrap_or(0)];
            auth.extend_from_slice(user.as_bytes());
            auth.push(u8::try_from(password.len()).unwrap_or(0));
            auth.extend_from_slice(password.as_bytes());
            stream
                .write_all(&auth)
                .await
                .map_err(|error| format!("SOCKS5 auth gagal: {error}"))?;
            let mut auth_reply = [0u8; 2];
            stream
                .read_exact(&mut auth_reply)
                .await
                .map_err(|error| format!("SOCKS5 auth gagal dibaca: {error}"))?;
            if auth_reply[1] != 0x00 {
                return Err("SOCKS5 auth ditolak proxy".to_string());
            }
        }
        _ => return Err("SOCKS5: metode auth tidak diterima proxy".to_string()),
    }
    // CONNECT dengan nama domain (proxy yang resolve).
    let host_bytes = target_host.as_bytes();
    let mut request = vec![
        0x05,
        0x01,
        0x00,
        0x03,
        u8::try_from(host_bytes.len()).unwrap_or(0),
    ];
    request.extend_from_slice(host_bytes);
    request.extend_from_slice(&target_port.to_be_bytes());
    stream
        .write_all(&request)
        .await
        .map_err(|error| format!("SOCKS5 CONNECT gagal: {error}"))?;
    let mut head = [0u8; 4];
    stream
        .read_exact(&mut head)
        .await
        .map_err(|error| format!("SOCKS5 CONNECT gagal dibaca: {error}"))?;
    if head[1] != 0x00 {
        return Err(format!("SOCKS5 CONNECT ditolak (kode {})", head[1]));
    }
    let skip = match head[3] {
        0x01 => 4,
        0x04 => 16,
        0x03 => {
            let mut len = [0u8; 1];
            stream
                .read_exact(&mut len)
                .await
                .map_err(|error| error.to_string())?;
            usize::from(len[0])
        }
        _ => return Err("SOCKS5: tipe alamat balasan tidak dikenal".to_string()),
    };
    let mut rest = vec![0u8; skip + 2];
    stream
        .read_exact(&mut rest)
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}

async fn socks4_handshake(
    stream: &mut TcpStream,
    target_host: &str,
    target_port: u16,
) -> Result<(), String> {
    // SOCKS4a: IP 0.0.0.1 + hostname sesudah userid kosong.
    let mut request = vec![0x04, 0x01];
    request.extend_from_slice(&target_port.to_be_bytes());
    request.extend_from_slice(&[0, 0, 0, 1, 0]);
    request.extend_from_slice(target_host.as_bytes());
    request.push(0);
    stream
        .write_all(&request)
        .await
        .map_err(|error| format!("SOCKS4 CONNECT gagal: {error}"))?;
    let mut reply = [0u8; 8];
    stream
        .read_exact(&mut reply)
        .await
        .map_err(|error| format!("SOCKS4 CONNECT gagal dibaca: {error}"))?;
    if reply[1] != 0x5a {
        return Err(format!("SOCKS4 CONNECT ditolak (kode {})", reply[1]));
    }
    Ok(())
}

/// Konfigurasi rustls dari Settings untuk host tujuan: roots
/// webpki + CA kustom (bundle PEM), mTLS per host (PEM/P12 lewat
/// `tls::identity_pem_bytes`), `verify_tls=false` = terima semua.
pub fn rustls_client_config(
    settings: &Settings,
    host: &str,
) -> Result<Arc<rustls::ClientConfig>, String> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    if !settings.custom_ca_path.trim().is_empty() {
        let path = settings.custom_ca_path.trim();
        let pem = std::fs::read_to_string(path)
            .map_err(|error| format!("CA kustom {path} tidak terbaca: {error}"))?;
        let certs = pem_certificates(&pem);
        if certs.is_empty() {
            return Err(format!("CA kustom {path} tidak berisi sertifikat PEM"));
        }
        for cert in certs {
            roots
                .add(cert)
                .map_err(|error| format!("CA kustom {path} tidak valid: {error}"))?;
        }
    }
    #[allow(deprecated)] // provider ring eksplisit, tanpa PQ
    let provider = rustls::crypto::ring::default_provider();
    let builder = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|error| format!("konfigurasi TLS tidak valid: {error}"))?;
    let config = if settings.verify_tls {
        let builder = builder.with_root_certificates(roots);
        match client_identity(settings, host)? {
            Some((certs, key)) => builder
                .with_client_auth_cert(certs, key)
                .map_err(|error| format!("mTLS untuk {host} tidak valid: {error}"))?,
            None => builder.with_no_client_auth(),
        }
    } else {
        let builder = builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AcceptAllVerifier));
        match client_identity(settings, host)? {
            Some((certs, key)) => builder
                .with_client_auth_cert(certs, key)
                .map_err(|error| format!("mTLS untuk {host} tidak valid: {error}"))?,
            None => builder.with_no_client_auth(),
        }
    };
    Ok(Arc::new(config))
}

fn client_identity(
    settings: &Settings,
    host: &str,
) -> Result<
    Option<(
        Vec<rustls::pki_types::CertificateDer<'static>>,
        rustls::pki_types::PrivateKeyDer<'static>,
    )>,
    String,
> {
    let Some(entry) = settings
        .client_certs
        .iter()
        .find(|entry| entry.matches_host(host) && !entry.cert_path.trim().is_empty())
    else {
        return Ok(None);
    };
    let pem = crate::tls::identity_pem_bytes(&entry.cert_path, &entry.passphrase)
        .map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&pem);
    let certs = pem_certificates(&text);
    let key = pem_private_key(&text)
        .ok_or_else(|| format!("private key tidak ditemukan di {}", entry.cert_path))?;
    if certs.is_empty() {
        return Err(format!(
            "sertifikat klien tidak ditemukan di {}",
            entry.cert_path
        ));
    }
    Ok(Some((certs, key)))
}

/// Semua blok `CERTIFICATE` PEM sebagai DER.
pub fn pem_certificates(pem: &str) -> Vec<rustls::pki_types::CertificateDer<'static>> {
    pem_blocks(pem, "CERTIFICATE")
        .into_iter()
        .map(rustls::pki_types::CertificateDer::from)
        .collect()
}

/// Private key PEM pertama (PKCS#8 / EC / RSA) sebagai DER bertipe.
pub fn pem_private_key(pem: &str) -> Option<rustls::pki_types::PrivateKeyDer<'static>> {
    use rustls::pki_types::{
        PrivateKeyDer, PrivatePkcs1KeyDer, PrivatePkcs8KeyDer, PrivateSec1KeyDer,
    };
    if let Some(der) = pem_blocks(pem, "PRIVATE KEY").into_iter().next() {
        return Some(PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(der)));
    }
    if let Some(der) = pem_blocks(pem, "EC PRIVATE KEY").into_iter().next() {
        return Some(PrivateKeyDer::Sec1(PrivateSec1KeyDer::from(der)));
    }
    if let Some(der) = pem_blocks(pem, "RSA PRIVATE KEY").into_iter().next() {
        return Some(PrivateKeyDer::Pkcs1(PrivatePkcs1KeyDer::from(der)));
    }
    None
}

fn pem_blocks(pem: &str, label: &str) -> Vec<Vec<u8>> {
    let begin = format!("-----BEGIN {label}-----");
    let end = format!("-----END {label}-----");
    let mut out = Vec::new();
    let mut rest = pem;
    while let Some(start) = rest.find(&begin) {
        let after = &rest[start + begin.len()..];
        let Some(stop) = after.find(&end) else { break };
        let body: String = after[..stop]
            .lines()
            .filter(|line| !line.contains(':'))
            .collect::<Vec<_>>()
            .join("");
        if let Some(der) = domain::auth::base64_decode(body.trim()) {
            out.push(der);
        }
        rest = &after[stop + end.len()..];
    }
    out
}

#[derive(Debug)]
struct AcceptAllVerifier;

impl rustls::client::danger::ServerCertVerifier for AcceptAllVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &rustls::pki_types::CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &rustls::pki_types::CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    #[allow(deprecated)] // provider ring eksplisit, tanpa PQ
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        rustls::crypto::ring::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::models::ProxyMode;

    #[test]
    fn host_port_dan_resolusi_proxy() {
        assert_eq!(
            target_host_port("wss://example.com/socket"),
            Some(("wss".to_string(), "example.com".to_string(), 443))
        );
        assert_eq!(
            target_host_port("http://localhost:3000/x"),
            Some(("http".to_string(), "localhost".to_string(), 3000))
        );
        let mut settings = Settings {
            proxy_mode: ProxyMode::Manual,
            proxy_url: "http://proxy:8080".to_string(),
            proxy_bypass: "*.internal".to_string(),
            ..Settings::default()
        };
        assert_eq!(
            resolve_proxy(&settings, "https://example.com/").expect("proxy"),
            Some("http://proxy:8080".to_string())
        );
        assert_eq!(
            resolve_proxy(&settings, "https://app.internal/").expect("bypass"),
            None
        );
        // PAC dari file lokal.
        let dir = std::env::temp_dir().join(format!("nyawit-pac-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let pac = dir.join("proxy.pac");
        std::fs::write(
            &pac,
            "function FindProxyForURL(url, host) { if (shExpMatch(host, \"*.internal\")) return \"DIRECT\"; return \"PROXY pac-proxy:3128\"; }",
        )
        .expect("tulis pac");
        settings.proxy_mode = ProxyMode::Pac;
        settings.proxy_bypass = String::new();
        settings.proxy_pac_url = pac.display().to_string();
        assert_eq!(
            resolve_proxy(&settings, "https://example.com/").expect("pac"),
            Some("http://pac-proxy:3128".to_string())
        );
        assert_eq!(
            resolve_proxy(&settings, "https://app.internal/").expect("pac direct"),
            None
        );
    }

    #[tokio::test]
    async fn dial_lewat_connect_proxy_lokal() {
        // Proxy CONNECT mini + server echo tujuan.
        let target = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("target");
        let target_addr = target.local_addr().expect("addr");
        tokio::spawn(async move {
            let (mut socket, _) = target.accept().await.expect("accept");
            let mut buf = [0u8; 4];
            socket.read_exact(&mut buf).await.expect("baca");
            socket.write_all(&buf).await.expect("tulis");
        });
        let proxy = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("proxy");
        let proxy_addr = proxy.local_addr().expect("addr");
        tokio::spawn(async move {
            let (mut client, _) = proxy.accept().await.expect("accept proxy");
            let head = read_http_head(&mut client).await.expect("head");
            assert!(head.starts_with("CONNECT 127.0.0.1:"));
            let mut upstream = TcpStream::connect(target_addr).await.expect("upstream");
            client
                .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                .await
                .expect("200");
            let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
        });
        let mut stream = dial(
            Some(&format!("http://{proxy_addr}")),
            "127.0.0.1",
            target_addr.port(),
        )
        .await
        .expect("dial proxy");
        stream.write_all(b"ping").await.expect("kirim");
        let mut buf = [0u8; 4];
        stream.read_exact(&mut buf).await.expect("terima");
        assert_eq!(&buf, b"ping");
    }
}
