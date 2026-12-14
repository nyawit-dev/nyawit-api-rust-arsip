//! gRPC dinamis: skema dari file .proto (protox, tanpa protoc)
//! atau server reflection, pesan JSON <-> protobuf lewat
//! prost-reflect `DynamicMessage`, transport tonic (HTTP/2,
//! TLS webpki untuk https). Unary, server-streaming,
//! client-streaming, dan bidi-streaming semuanya didukung;
//! metadata + auth subset (Bearer/Basic/API key/OAuth2) ikut.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use domain::auth::apply_auth;
use domain::contract::GrpcTransport;
use domain::models::{ApiRequest, Auth, Header, Method, Settings};
use futures_util::TryStreamExt;
use prost::Message as _;
use prost_reflect::{DescriptorPool, DynamicMessage, MessageDescriptor, MethodDescriptor};
use serde::de::DeserializeSeed as _;
use serde_json::Value;
use tonic::codec::{Codec, DecodeBuf, Decoder, EncodeBuf, Encoder};
use tonic::metadata::{MetadataKey, MetadataValue};
use tonic::transport::{Certificate, Channel, ClientTlsConfig, Endpoint, Identity};
use tonic::{Code, Request, Status, Streaming};

/// Informasi satu method untuk GUI/CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrpcMethodInfo {
    pub service: String,
    pub method: String,
    pub input_type: String,
    pub output_type: String,
    pub client_streaming: bool,
    pub server_streaming: bool,
}

impl GrpcMethodInfo {
    pub fn spec(&self) -> String {
        format!("{}/{}", self.service, self.method)
    }

    pub fn path(&self) -> String {
        format!("/{}/{}", self.service, self.method)
    }

    pub fn streaming_label(&self) -> &'static str {
        match (self.client_streaming, self.server_streaming) {
            (false, false) => "unary",
            (false, true) => "server-streaming",
            (true, false) => "client-streaming",
            (true, true) => "bidi-streaming",
        }
    }
}

/// Skema gRPC hasil kompilasi .proto atau reflection.
#[derive(Clone)]
pub struct GrpcSchema {
    pool: DescriptorPool,
    pub source: String,
}

impl GrpcSchema {
    /// Kompilasi file .proto (import relatif terhadap folder file
    /// file). Well-known types ikut dari protox.
    pub fn from_proto_file(path: &Path) -> Result<Self, String> {
        let file_name = path
            .file_name()
            .ok_or_else(|| format!("path proto tidak valid: {}", path.display()))?
            .to_string_lossy()
            .into_owned();
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let descriptor_set = protox::compile([file_name], [parent])
            .map_err(|error| format!("gagal mengompilasi {}: {error}", path.display()))?;
        Self::from_descriptor_set(descriptor_set, format!("file {}", path.display()))
    }

    pub fn from_descriptor_set(
        descriptor_set: prost_types::FileDescriptorSet,
        source: String,
    ) -> Result<Self, String> {
        let pool = DescriptorPool::from_file_descriptor_set(descriptor_set)
            .map_err(|error| format!("descriptor tidak valid: {error}"))?;
        Ok(Self { pool, source })
    }

    pub fn pool(&self) -> &DescriptorPool {
        &self.pool
    }

    /// Semua method dari semua service (terurut nama service).
    pub fn methods(&self) -> Vec<GrpcMethodInfo> {
        let mut methods = Vec::new();
        for service in self.pool.services() {
            for method in service.methods() {
                methods.push(GrpcMethodInfo {
                    service: service.full_name().to_string(),
                    method: method.name().to_string(),
                    input_type: method.input().full_name().to_string(),
                    output_type: method.output().full_name().to_string(),
                    client_streaming: method.is_client_streaming(),
                    server_streaming: method.is_server_streaming(),
                });
            }
        }
        methods.sort_by_key(GrpcMethodInfo::spec);
        methods
    }

    /// Cari method dari `pkg.Service/Method` / `pkg.Service.Method`
    /// / `Service/Method`.
    pub fn find_method(&self, spec: &str) -> Result<MethodDescriptor, String> {
        let spec = spec.trim().trim_start_matches('/');
        let (service_part, method_part) = match spec.rsplit_once('/') {
            Some(parts) => parts,
            None => spec
                .rsplit_once('.')
                .ok_or_else(|| format!("format method gRPC: pkg.Service/Method, bukan {spec}"))?,
        };
        for service in self.pool.services() {
            if service.full_name() == service_part || service.name() == service_part {
                for method in service.methods() {
                    if method.name() == method_part {
                        return Ok(method);
                    }
                }
            }
        }
        let available = self
            .methods()
            .iter()
            .map(GrpcMethodInfo::spec)
            .collect::<Vec<_>>()
            .join(", ");
        Err(format!(
            "method {spec} tidak ditemukan. Tersedia: {available}"
        ))
    }

    pub fn summary_lines(&self) -> Vec<String> {
        let mut lines = vec![format!("skema dari {}", self.source)];
        for method in self.methods() {
            lines.push(format!(
                "{} ({}) returns ({}) [{}]",
                method.spec(),
                method.input_type,
                method.output_type,
                method.streaming_label()
            ));
        }
        lines
    }

    /// Contoh JSON input untuk method (skeleton editor).
    pub fn example_json(&self, method: &MethodDescriptor) -> Value {
        example_for_message(&method.input(), 0)
    }
}

fn example_for_message(descriptor: &MessageDescriptor, depth: usize) -> Value {
    use prost_reflect::Kind;
    let mut object = serde_json::Map::new();
    for field in descriptor.fields() {
        let single = match field.kind() {
            Kind::Bool => Value::Bool(false),
            Kind::String | Kind::Bytes => Value::String(String::new()),
            Kind::Float | Kind::Double => serde_json::json!(0.0),
            Kind::Enum(enum_descriptor) => enum_descriptor.values().next().map_or_else(
                || serde_json::json!(0),
                |v| Value::String(v.name().to_string()),
            ),
            Kind::Message(message) => {
                if depth < 3 && !message.is_map_entry() {
                    example_for_message(&message, depth + 1)
                } else {
                    serde_json::json!({})
                }
            }
            _ => serde_json::json!(0),
        };
        let value = if field.is_map() {
            let mut map = serde_json::Map::new();
            map.insert("kunci".to_string(), single);
            Value::Object(map)
        } else if field.is_list() {
            Value::Array(vec![single])
        } else {
            single
        };
        object.insert(field.name().to_string(), value);
    }
    Value::Object(object)
}

/// JSON (proto3 JSON mapping) -> pesan dinamis.
pub fn json_to_dynamic(
    descriptor: &MessageDescriptor,
    value: &Value,
) -> Result<DynamicMessage, String> {
    let text = value.to_string();
    let mut deserializer = serde_json::Deserializer::from_str(&text);
    let message = descriptor
        .clone()
        .deserialize(&mut deserializer)
        .map_err(|error| {
            format!(
                "JSON tidak cocok dengan {}: {error}",
                descriptor.full_name()
            )
        })?;
    deserializer
        .end()
        .map_err(|error| format!("JSON sisa tidak valid: {error}"))?;
    Ok(message)
}

/// Pesan dinamis -> JSON (proto3 JSON mapping).
pub fn dynamic_to_json(message: &DynamicMessage) -> Result<Value, String> {
    serde_json::to_value(message).map_err(|error| format!("gagal serialisasi JSON: {error}"))
}

// ---------------------------------------------------------------------
// Codec dinamis untuk tonic
// ---------------------------------------------------------------------

#[derive(Clone)]
struct DynamicCodec {
    output: MessageDescriptor,
}

impl Codec for DynamicCodec {
    type Encode = DynamicMessage;
    type Decode = DynamicMessage;
    type Encoder = DynamicEncoder;
    type Decoder = DynamicDecoder;

    fn encoder(&mut self) -> Self::Encoder {
        DynamicEncoder
    }

    fn decoder(&mut self) -> Self::Decoder {
        DynamicDecoder {
            descriptor: self.output.clone(),
        }
    }
}

struct DynamicEncoder;

impl Encoder for DynamicEncoder {
    type Item = DynamicMessage;
    type Error = Status;

    fn encode(&mut self, item: Self::Item, dst: &mut EncodeBuf<'_>) -> Result<(), Self::Error> {
        item.encode(dst)
            .map_err(|error| Status::internal(format!("encode protobuf gagal: {error}")))
    }
}

struct DynamicDecoder {
    descriptor: MessageDescriptor,
}

impl Decoder for DynamicDecoder {
    type Item = DynamicMessage;
    type Error = Status;

    fn decode(&mut self, src: &mut DecodeBuf<'_>) -> Result<Option<Self::Item>, Self::Error> {
        let message = DynamicMessage::decode(self.descriptor.clone(), src)
            .map_err(|error| Status::internal(format!("decode protobuf gagal: {error}")))?;
        Ok(Some(message))
    }
}

// ---------------------------------------------------------------------
// Panggilan
// ---------------------------------------------------------------------

/// Hasil panggilan gRPC yang sukses.
#[derive(Debug, Clone, PartialEq)]
pub struct GrpcCallResult {
    pub messages: Vec<Value>,
    pub metadata: Vec<Header>,
    pub trailers: Vec<Header>,
}

/// Error panggilan gRPC dengan kode status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrpcError {
    pub code: Code,
    pub message: String,
    pub metadata: Vec<Header>,
}

impl std::fmt::Display for GrpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "gRPC {:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for GrpcError {}

impl From<Status> for GrpcError {
    fn from(status: Status) -> Self {
        Self {
            code: status.code(),
            message: status.message().to_string(),
            metadata: headers_from_metadata(status.metadata()),
        }
    }
}

fn headers_from_metadata(metadata: &tonic::metadata::MetadataMap) -> Vec<Header> {
    metadata
        .iter()
        .map(|entry| match entry {
            tonic::metadata::KeyAndValueRef::Ascii(key, value) => {
                Header::new(key.as_str(), value.to_str().unwrap_or("<biner>"))
            }
            tonic::metadata::KeyAndValueRef::Binary(key, value) => Header::new(
                key.as_str(),
                domain::auth::base64_encode(value.as_encoded_bytes()),
            ),
        })
        .collect()
}

/// URL gRPC: terima `host:port`, `http://host:port`,
/// `https://host:port` (TLS), `grpc://` / `grpcs://`.
pub fn normalize_grpc_url(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches('/');
    if let Some(rest) = trimmed.strip_prefix("grpcs://") {
        format!("https://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("grpc://") {
        format!("http://{rest}")
    } else if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    }
}

/// Connector tonic yang dial TCP lewat proxy Settings
/// (CONNECT/SOCKS via `crate::net`); TLS (bila https) dibungkus
/// tonic di atas stream ini.
#[derive(Clone)]
struct ProxyConnector {
    proxy: Option<String>,
}

impl tower::Service<tonic::transport::Uri> for ProxyConnector {
    type Response = hyper_util::rt::TokioIo<tokio::net::TcpStream>;
    type Error = std::io::Error;
    type Future = std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Self::Response, Self::Error>> + Send>,
    >;

    fn poll_ready(
        &mut self,
        _cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn call(&mut self, uri: tonic::transport::Uri) -> Self::Future {
        let proxy = self.proxy.clone();
        Box::pin(async move {
            let host = uri.host().unwrap_or_default().to_string();
            let port = uri
                .port_u16()
                .unwrap_or(if uri.scheme_str() == Some("https") {
                    443
                } else {
                    80
                });
            let stream = crate::net::dial(proxy.as_deref(), &host, port)
                .await
                .map_err(std::io::Error::other)?;
            Ok(hyper_util::rt::TokioIo::new(stream))
        })
    }
}

/// TLS gRPC dari Settings: webpki roots + CA kustom + mTLS per
/// host. `verify_tls=false` tidak bisa di tonic (tanpa verifier
/// kustom) — dicatat jujur di PARITY; CA kustom adalah jalurnya.
fn grpc_tls_config(settings: &Settings, host: &str) -> Result<ClientTlsConfig, String> {
    let mut tls = ClientTlsConfig::new()
        .with_webpki_roots()
        .domain_name(host.to_string());
    if !settings.custom_ca_path.trim().is_empty() {
        let path = settings.custom_ca_path.trim();
        let pem = std::fs::read(path)
            .map_err(|error| format!("CA kustom {path} tidak terbaca: {error}"))?;
        tls = tls.ca_certificate(Certificate::from_pem(pem));
    }
    if let Some(entry) = settings
        .client_certs
        .iter()
        .find(|entry| entry.matches_host(host) && !entry.cert_path.trim().is_empty())
    {
        let pem = crate::tls::identity_pem_bytes(&entry.cert_path, &entry.passphrase)
            .map_err(|error| error.to_string())?;
        let text = String::from_utf8_lossy(&pem);
        let (cert_pem, key_pem) = split_identity_pem(&text)
            .ok_or_else(|| format!("cert/key mTLS tidak lengkap di {}", entry.cert_path))?;
        tls = tls.identity(Identity::from_pem(cert_pem, key_pem));
    }
    Ok(tls)
}

fn split_identity_pem(pem: &str) -> Option<(String, String)> {
    let mut certs = String::new();
    let mut key = String::new();
    let mut current: Option<&mut String> = None;
    for line in pem.lines() {
        if line.contains("BEGIN CERTIFICATE") {
            current = Some(&mut certs);
        } else if line.contains("PRIVATE KEY") && line.contains("BEGIN") {
            current = Some(&mut key);
        }
        if let Some(target) = current.as_deref_mut() {
            target.push_str(line);
            target.push('\n');
        }
        if line.contains("END ") {
            current = None;
        }
    }
    if certs.is_empty() || key.is_empty() {
        None
    } else {
        Some((certs, key))
    }
}

async fn connect_channel(
    url: &str,
    timeout: Duration,
    settings: &Settings,
) -> Result<Channel, String> {
    let normalized = normalize_grpc_url(url);
    let mut endpoint = Endpoint::from_shared(normalized.clone())
        .map_err(|error| format!("URL gRPC tidak valid {normalized}: {error}"))?
        .connect_timeout(timeout)
        .timeout(timeout);
    let (_, host, _) = crate::net::target_host_port(&normalized)
        .ok_or_else(|| format!("URL gRPC tidak valid {normalized}"))?;
    if normalized.starts_with("https://") {
        endpoint = endpoint
            .tls_config(grpc_tls_config(settings, &host)?)
            .map_err(|error| format!("konfigurasi TLS gRPC gagal: {error}"))?;
    }
    let proxy = crate::net::resolve_proxy(settings, &normalized)?;
    endpoint
        .connect_with_connector(ProxyConnector { proxy })
        .await
        .map_err(|error| format!("gagal terhubung ke {normalized}: {error}"))
}

/// Metadata dari header pengguna + auth subset. Header `-bin`
/// diperlakukan biner (nilai base64).
fn build_metadata(headers: &[Header], auth: &Auth) -> Result<tonic::metadata::MetadataMap, String> {
    match auth {
        Auth::None
        | Auth::Inherit
        | Auth::Bearer { .. }
        | Auth::Basic { .. }
        | Auth::ApiKey { .. }
        | Auth::OAuth2 { .. } => {}
        other => {
            return Err(format!(
                "auth {} tidak didukung untuk gRPC (pakai Bearer/Basic/API key/OAuth2)",
                other.label()
            ));
        }
    }
    let mut probe = ApiRequest::new("grpc", Method::Post, "http://localhost/");
    probe.auth = auth.clone();
    let applied = apply_auth(&probe);
    let mut metadata = tonic::metadata::MetadataMap::new();
    for header in headers.iter().chain(applied.headers.iter()) {
        let name = header.name.trim().to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        if let Some(binary_name) = name.strip_suffix("-bin") {
            let key = MetadataKey::from_bytes(format!("{binary_name}-bin").as_bytes())
                .map_err(|_| format!("nama metadata tidak valid: {}", header.name))?;
            let bytes = domain::auth::base64_decode(header.value.trim())
                .unwrap_or_else(|| header.value.clone().into_bytes());
            metadata.insert_bin(key, MetadataValue::from_bytes(&bytes));
        } else {
            let key = MetadataKey::from_bytes(name.as_bytes())
                .map_err(|_| format!("nama metadata tidak valid: {}", header.name))?;
            let value = MetadataValue::try_from(header.value.trim())
                .map_err(|_| format!("nilai metadata {} tidak valid", header.name))?;
            metadata.insert(key, value);
        }
    }
    Ok(metadata)
}

/// Panggil method gRPC dinamis. `inputs` satu pesan untuk
/// unary/server-streaming, banyak untuk client/bidi-streaming.
/// Semua pesan respons dikumpulkan (maks 1000).
#[allow(clippy::too_many_arguments)] // parameter panggilan dinamis
pub async fn grpc_call(
    url: &str,
    schema: &GrpcSchema,
    method_spec: &str,
    inputs: &[Value],
    metadata_headers: &[Header],
    auth: &Auth,
    timeout: Duration,
    settings: &Settings,
) -> Result<GrpcCallResult, GrpcError> {
    grpc_call_streaming(
        url,
        schema,
        method_spec,
        inputs,
        metadata_headers,
        auth,
        timeout,
        settings,
        |_| {},
    )
    .await
}

/// Seperti [`grpc_call`], tetapi `on_message` dipanggil untuk tiap
/// pesan respons begitu tiba (log streaming GUI tidak menunggu
/// panggilan selesai). Pesan tetap dikumpulkan ke hasil akhir.
#[allow(clippy::too_many_arguments)] // parameter panggilan dinamis
pub async fn grpc_call_streaming<F>(
    url: &str,
    schema: &GrpcSchema,
    method_spec: &str,
    inputs: &[Value],
    metadata_headers: &[Header],
    auth: &Auth,
    timeout: Duration,
    settings: &Settings,
    mut on_message: F,
) -> Result<GrpcCallResult, GrpcError>
where
    F: FnMut(&Value),
{
    let method = schema
        .find_method(method_spec)
        .map_err(|message| GrpcError {
            code: Code::InvalidArgument,
            message,
            metadata: Vec::new(),
        })?;
    let input_descriptor = method.input();
    let mut messages = Vec::new();
    for input in inputs {
        messages.push(
            json_to_dynamic(&input_descriptor, input).map_err(|message| GrpcError {
                code: Code::InvalidArgument,
                message,
                metadata: Vec::new(),
            })?,
        );
    }
    if messages.is_empty() {
        messages.push(DynamicMessage::new(input_descriptor.clone()));
    }
    let metadata = build_metadata(metadata_headers, auth).map_err(|message| GrpcError {
        code: Code::InvalidArgument,
        message,
        metadata: Vec::new(),
    })?;
    let channel = connect_channel(url, timeout, settings)
        .await
        .map_err(|message| GrpcError {
            code: Code::Unavailable,
            message,
            metadata: Vec::new(),
        })?;
    let mut client = tonic::client::Grpc::new(channel)
        .accept_compressed(tonic::codec::CompressionEncoding::Gzip);
    client.ready().await.map_err(|error| GrpcError {
        code: Code::Unavailable,
        message: format!("channel gRPC tidak siap: {error}"),
        metadata: Vec::new(),
    })?;
    let path = format!("/{}/{}", method.parent_service().full_name(), method.name())
        .parse()
        .map_err(|_| GrpcError {
            code: Code::InvalidArgument,
            message: "path method tidak valid".to_string(),
            metadata: Vec::new(),
        })?;
    let codec = DynamicCodec {
        output: method.output(),
    };

    let (response_metadata, mut stream) = if method.is_client_streaming() {
        let mut request = Request::new(tokio_stream::iter(messages));
        *request.metadata_mut() = metadata;
        let response = client.streaming(request, path, codec).await?;
        let (metadata, stream, _) = response.into_parts();
        (metadata, stream)
    } else {
        let mut request = Request::new(messages.into_iter().next().expect("satu pesan"));
        *request.metadata_mut() = metadata;
        let response = client.server_streaming(request, path, codec).await?;
        let (metadata, stream, _) = response.into_parts();
        (metadata, stream)
    };

    let mut outputs = Vec::new();
    while let Some(message) = stream.try_next().await? {
        let value = dynamic_to_json(&message).map_err(|message| GrpcError {
            code: Code::Internal,
            message,
            metadata: Vec::new(),
        })?;
        on_message(&value);
        outputs.push(value);
        if outputs.len() >= 1000 {
            break;
        }
    }
    let trailers = stream
        .trailers()
        .await
        .ok()
        .flatten()
        .map_or_else(Vec::new, |trailers| headers_from_metadata(&trailers));
    Ok(GrpcCallResult {
        messages: outputs,
        metadata: headers_from_metadata(&response_metadata),
        trailers,
    })
}

// ---------------------------------------------------------------------
// Server reflection (grpc.reflection.v1, fallback v1alpha)
// ---------------------------------------------------------------------

#[derive(Clone, PartialEq, prost::Message)]
struct ReflectionRequest {
    #[prost(string, tag = "4")]
    file_containing_symbol: String,
    #[prost(string, tag = "7")]
    list_services: String,
}

#[derive(Clone, PartialEq, prost::Message)]
struct ReflectionResponse {
    #[prost(string, tag = "1")]
    valid_host: String,
    #[prost(message, optional, tag = "4")]
    file_descriptor_response: Option<FileDescriptorResponse>,
    #[prost(message, optional, tag = "6")]
    list_services_response: Option<ListServicesResponse>,
    #[prost(message, optional, tag = "7")]
    error_response: Option<ReflectionError>,
}

#[derive(Clone, PartialEq, prost::Message)]
struct FileDescriptorResponse {
    #[prost(bytes = "vec", repeated, tag = "1")]
    file_descriptor_proto: Vec<Vec<u8>>,
}

#[derive(Clone, PartialEq, prost::Message)]
struct ListServicesResponse {
    #[prost(message, repeated, tag = "1")]
    service: Vec<ServiceResponse>,
}

#[derive(Clone, PartialEq, prost::Message)]
struct ServiceResponse {
    #[prost(string, tag = "1")]
    name: String,
}

#[derive(Clone, PartialEq, prost::Message)]
struct ReflectionError {
    #[prost(int32, tag = "1")]
    error_code: i32,
    #[prost(string, tag = "2")]
    error_message: String,
}

#[derive(Clone)]
struct ProstCodec<T, U> {
    marker: std::marker::PhantomData<(T, U)>,
}

impl<T, U> Codec for ProstCodec<T, U>
where
    T: prost::Message + Send + 'static,
    U: prost::Message + Default + Send + 'static,
{
    type Encode = T;
    type Decode = U;
    type Encoder = ProstEncoder<T>;
    type Decoder = ProstDecoder<U>;

    fn encoder(&mut self) -> Self::Encoder {
        ProstEncoder {
            marker: std::marker::PhantomData,
        }
    }

    fn decoder(&mut self) -> Self::Decoder {
        ProstDecoder {
            marker: std::marker::PhantomData,
        }
    }
}

struct ProstEncoder<T> {
    marker: std::marker::PhantomData<T>,
}

impl<T: prost::Message> Encoder for ProstEncoder<T> {
    type Item = T;
    type Error = Status;

    fn encode(&mut self, item: Self::Item, dst: &mut EncodeBuf<'_>) -> Result<(), Self::Error> {
        item.encode(dst)
            .map_err(|error| Status::internal(format!("encode gagal: {error}")))
    }
}

struct ProstDecoder<U> {
    marker: std::marker::PhantomData<U>,
}

impl<U: prost::Message + Default> Decoder for ProstDecoder<U> {
    type Item = U;
    type Error = Status;

    fn decode(&mut self, src: &mut DecodeBuf<'_>) -> Result<Option<Self::Item>, Self::Error> {
        U::decode(src)
            .map(Some)
            .map_err(|error| Status::internal(format!("decode gagal: {error}")))
    }
}

async fn reflection_request(
    channel: Channel,
    version: &str,
    request: ReflectionRequest,
    metadata: tonic::metadata::MetadataMap,
) -> Result<Vec<ReflectionResponse>, Status> {
    let mut client = tonic::client::Grpc::new(channel);
    client
        .ready()
        .await
        .map_err(|error| Status::unavailable(format!("channel tidak siap: {error}")))?;
    let path = format!("/grpc.reflection.{version}.ServerReflection/ServerReflectionInfo")
        .parse()
        .expect("path reflection");
    let mut tonic_request = Request::new(tokio_stream::once(request));
    *tonic_request.metadata_mut() = metadata;
    let response = client
        .streaming(
            tonic_request,
            path,
            ProstCodec::<ReflectionRequest, ReflectionResponse> {
                marker: std::marker::PhantomData,
            },
        )
        .await?;
    let mut stream: Streaming<ReflectionResponse> = response.into_inner();
    let mut responses = Vec::new();
    while let Some(item) = stream.try_next().await? {
        responses.push(item);
    }
    Ok(responses)
}

/// Ambil skema dari server reflection: daftar service, lalu
/// descriptor file untuk tiap service (atau satu `symbol`).
pub async fn grpc_reflection_schema(
    url: &str,
    symbol: Option<&str>,
    metadata_headers: &[Header],
    auth: &Auth,
    timeout: Duration,
    settings: &Settings,
) -> Result<GrpcSchema, String> {
    let metadata = build_metadata(metadata_headers, auth)?;
    let channel = connect_channel(url, timeout, settings).await?;

    // Coba v1, fallback v1alpha (server lama).
    let mut last_error = String::new();
    for version in ["v1", "v1alpha"] {
        match reflection_schema_version(&channel, version, symbol, &metadata).await {
            Ok(schema) => return Ok(schema),
            Err(error) => last_error = error,
        }
    }
    Err(format!(
        "server reflection gagal di {url} (v1 dan v1alpha): {last_error}"
    ))
}

async fn reflection_schema_version(
    channel: &Channel,
    version: &str,
    symbol: Option<&str>,
    metadata: &tonic::metadata::MetadataMap,
) -> Result<GrpcSchema, String> {
    let symbols: Vec<String> = if let Some(symbol) = symbol {
        vec![symbol.to_string()]
    } else {
        let responses = reflection_request(
            channel.clone(),
            version,
            ReflectionRequest {
                file_containing_symbol: String::new(),
                list_services: "*".to_string(),
            },
            metadata.clone(),
        )
        .await
        .map_err(|status| format!("{version} list_services: {status}"))?;
        let mut names = Vec::new();
        for response in responses {
            if let Some(error) = response.error_response {
                return Err(format!(
                    "{version} reflection error {}: {}",
                    error.error_code, error.error_message
                ));
            }
            if let Some(list) = response.list_services_response {
                names.extend(list.service.into_iter().map(|service| service.name));
            }
        }
        // Service reflection sendiri tidak perlu dideskripsikan.
        names.retain(|name| !name.starts_with("grpc.reflection."));
        if names.is_empty() {
            return Err(format!(
                "{version}: server tidak melaporkan service apa pun"
            ));
        }
        names
    };

    let mut files: BTreeMap<String, prost_types::FileDescriptorProto> = BTreeMap::new();
    for symbol in &symbols {
        let responses = reflection_request(
            channel.clone(),
            version,
            ReflectionRequest {
                file_containing_symbol: symbol.clone(),
                list_services: String::new(),
            },
            metadata.clone(),
        )
        .await
        .map_err(|status| format!("{version} file_containing_symbol {symbol}: {status}"))?;
        for response in responses {
            if let Some(error) = response.error_response {
                return Err(format!(
                    "{version} reflection error {}: {}",
                    error.error_code, error.error_message
                ));
            }
            if let Some(descriptors) = response.file_descriptor_response {
                for bytes in descriptors.file_descriptor_proto {
                    let file = prost_types::FileDescriptorProto::decode(bytes.as_slice())
                        .map_err(|error| format!("descriptor reflection rusak: {error}"))?;
                    let name = file.name.clone().unwrap_or_default();
                    files.entry(name).or_insert(file);
                }
            }
        }
    }
    if files.is_empty() {
        return Err(format!("{version}: tidak ada descriptor diterima"));
    }
    GrpcSchema::from_descriptor_set(
        prost_types::FileDescriptorSet {
            file: files.into_values().collect(),
        },
        format!("reflection {version}"),
    )
}

/// Implementasi contract domain `GrpcTransport` berbasis tonic.
#[derive(Debug, Default, Clone, Copy)]
pub struct TonicGrpcTransport;

impl GrpcTransport for TonicGrpcTransport {
    type Schema = GrpcSchema;
    type CallResult = GrpcCallResult;
    type Error = GrpcError;

    async fn call(
        &self,
        url: &str,
        schema: &Self::Schema,
        method_spec: &str,
        inputs: &[Value],
        metadata_headers: &[Header],
        auth: &Auth,
        timeout: Duration,
        settings: &Settings,
    ) -> Result<Self::CallResult, Self::Error> {
        grpc_call(
            url,
            schema,
            method_spec,
            inputs,
            metadata_headers,
            auth,
            timeout,
            settings,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll};
    use tonic::codegen::Service;
    use tonic::server::NamedService;
    use tonic::transport::Server;

    const PROTO: &str = r#"
        syntax = "proto3";
        package nyawit.echo.v1;
        message EchoRequest { string message = 1; int32 count = 2; }
        message EchoResponse { string message = 1; int32 count = 2; }
        service EchoService {
          rpc Echo (EchoRequest) returns (EchoResponse);
          rpc Watch (EchoRequest) returns (stream EchoResponse);
          rpc Collect (stream EchoRequest) returns (EchoResponse);
          rpc Chat (stream EchoRequest) returns (stream EchoResponse);
        }
    "#;

    #[derive(Clone, PartialEq, prost::Message)]
    struct EchoMessage {
        #[prost(string, tag = "1")]
        message: String,
        #[prost(int32, tag = "2")]
        count: i32,
    }

    fn write_proto() -> (PathBuf, GrpcSchema) {
        let dir = std::env::temp_dir().join(format!("nyawit-grpc-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("echo.proto");
        std::fs::write(&path, PROTO).expect("tulis proto");
        let schema = GrpcSchema::from_proto_file(&path).expect("kompilasi proto");
        (path, schema)
    }

    #[test]
    fn kompilasi_proto_dan_json_dinamis() {
        let (_path, schema) = write_proto();
        assert_eq!(schema.methods().len(), 4);
        let method = schema
            .find_method("nyawit.echo.v1.EchoService/Echo")
            .expect("method");
        let dynamic = json_to_dynamic(
            &method.input(),
            &serde_json::json!({ "message": "halo", "count": 3 }),
        )
        .expect("json ke dynamic");
        let bytes = dynamic.encode_to_vec();
        // Wire format: field 1 len-delim "halo", field 2 varint 3.
        assert_eq!(bytes, vec![0x0a, 4, b'h', b'a', b'l', b'o', 0x10, 3]);
        let back = DynamicMessage::decode(method.output(), bytes.as_slice()).expect("decode");
        assert_eq!(
            dynamic_to_json(&back).expect("json"),
            serde_json::json!({ "message": "halo", "count": 3 })
        );
        assert!(json_to_dynamic(&method.input(), &serde_json::json!({ "count": "x" })).is_err());
        assert_eq!(
            schema.example_json(&method),
            serde_json::json!({ "message": "", "count": 0 })
        );
    }

    // --- Server echo manual (tanpa codegen) untuk tes transport ---

    #[derive(Clone)]
    struct EchoServer {
        descriptor_set: prost_types::FileDescriptorSet,
    }

    impl NamedService for EchoServer {
        const NAME: &'static str = "nyawit.echo.v1.EchoService";
    }

    type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

    impl Service<tonic::codegen::http::Request<tonic::body::Body>> for EchoServer {
        type Response = tonic::codegen::http::Response<tonic::body::Body>;
        type Error = std::convert::Infallible;
        type Future = BoxFuture<Result<Self::Response, Self::Error>>;

        fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }

        fn call(
            &mut self,
            request: tonic::codegen::http::Request<tonic::body::Body>,
        ) -> Self::Future {
            let descriptor_set = self.descriptor_set.clone();
            Box::pin(async move {
                let path = request.uri().path().to_string();
                let mut grpc = tonic::server::Grpc::new(ProstCodec::<EchoMessage, EchoMessage> {
                    marker: std::marker::PhantomData,
                });
                let response = match path.as_str() {
                    "/nyawit.echo.v1.EchoService/Echo" => grpc.unary(EchoUnary, request).await,
                    "/nyawit.echo.v1.EchoService/Watch" => {
                        grpc.server_streaming(EchoWatch, request).await
                    }
                    "/nyawit.echo.v1.EchoService/Collect" => {
                        grpc.client_streaming(EchoCollect, request).await
                    }
                    "/nyawit.echo.v1.EchoService/Chat" => grpc.streaming(EchoChat, request).await,
                    _ => {
                        let _ = descriptor_set;
                        tonic::codegen::http::Response::builder()
                            .status(404)
                            .body(tonic::body::Body::default())
                            .expect("404")
                    }
                };
                Ok(response)
            })
        }
    }

    #[derive(Clone)]
    struct ReflectionServer {
        descriptor_set: prost_types::FileDescriptorSet,
    }

    impl NamedService for ReflectionServer {
        const NAME: &'static str = "grpc.reflection.v1.ServerReflection";
    }

    impl Service<tonic::codegen::http::Request<tonic::body::Body>> for ReflectionServer {
        type Response = tonic::codegen::http::Response<tonic::body::Body>;
        type Error = std::convert::Infallible;
        type Future = BoxFuture<Result<Self::Response, Self::Error>>;

        fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }

        fn call(
            &mut self,
            request: tonic::codegen::http::Request<tonic::body::Body>,
        ) -> Self::Future {
            let descriptor_set = self.descriptor_set.clone();
            Box::pin(async move {
                let mut grpc =
                    tonic::server::Grpc::new(ProstCodec::<ReflectionResponse, ReflectionRequest> {
                        marker: std::marker::PhantomData,
                    });
                let service = ReflectionService { descriptor_set };
                Ok(grpc.streaming(service, request).await)
            })
        }
    }

    struct EchoUnary;
    impl Service<Request<EchoMessage>> for EchoUnary {
        type Response = tonic::Response<EchoMessage>;
        type Error = Status;
        type Future = BoxFuture<Result<Self::Response, Self::Error>>;
        fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }
        fn call(&mut self, request: Request<EchoMessage>) -> Self::Future {
            let authorized = request
                .metadata()
                .get("authorization")
                .is_some_and(|value| value == "Bearer token-uji");
            Box::pin(async move {
                if !authorized {
                    return Err(Status::unauthenticated("metadata authorization wajib"));
                }
                let input = request.into_inner();
                let mut response = tonic::Response::new(EchoMessage {
                    message: format!("echo: {}", input.message),
                    count: input.count + 1,
                });
                response
                    .metadata_mut()
                    .insert("x-server", "nyawit-test".parse().expect("metadata"));
                Ok(response)
            })
        }
    }

    struct EchoWatch;
    impl Service<Request<EchoMessage>> for EchoWatch {
        type Response =
            tonic::Response<tokio_stream::Iter<std::vec::IntoIter<Result<EchoMessage, Status>>>>;
        type Error = Status;
        type Future = BoxFuture<Result<Self::Response, Self::Error>>;
        fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }
        fn call(&mut self, request: Request<EchoMessage>) -> Self::Future {
            let input = request.into_inner();
            let items: Vec<Result<EchoMessage, Status>> = (0..3)
                .map(|index| {
                    Ok(EchoMessage {
                        message: format!("{}-{index}", input.message),
                        count: index,
                    })
                })
                .collect();
            Box::pin(async move { Ok(tonic::Response::new(tokio_stream::iter(items))) })
        }
    }

    struct EchoCollect;
    impl Service<Request<Streaming<EchoMessage>>> for EchoCollect {
        type Response = tonic::Response<EchoMessage>;
        type Error = Status;
        type Future = BoxFuture<Result<Self::Response, Self::Error>>;
        fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }
        fn call(&mut self, request: Request<Streaming<EchoMessage>>) -> Self::Future {
            Box::pin(async move {
                let mut stream = request.into_inner();
                let mut parts = Vec::new();
                let mut total = 0;
                while let Some(item) = stream.try_next().await? {
                    parts.push(item.message);
                    total += item.count;
                }
                Ok(tonic::Response::new(EchoMessage {
                    message: parts.join(","),
                    count: total,
                }))
            })
        }
    }

    struct EchoChat;
    impl Service<Request<Streaming<EchoMessage>>> for EchoChat {
        type Response = tonic::Response<
            Pin<Box<dyn tokio_stream::Stream<Item = Result<EchoMessage, Status>> + Send>>,
        >;
        type Error = Status;
        type Future = BoxFuture<Result<Self::Response, Self::Error>>;
        fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }
        fn call(&mut self, request: Request<Streaming<EchoMessage>>) -> Self::Future {
            Box::pin(async move {
                let stream = request.into_inner();
                let mapped = stream.map_ok(|item| EchoMessage {
                    message: format!("balas: {}", item.message),
                    count: item.count,
                });
                Ok(tonic::Response::new(Box::pin(mapped)
                    as Pin<
                        Box<dyn tokio_stream::Stream<Item = Result<EchoMessage, Status>> + Send>,
                    >))
            })
        }
    }

    struct ReflectionService {
        descriptor_set: prost_types::FileDescriptorSet,
    }

    impl Service<Request<Streaming<ReflectionRequest>>> for ReflectionService {
        type Response = tonic::Response<
            Pin<Box<dyn tokio_stream::Stream<Item = Result<ReflectionResponse, Status>> + Send>>,
        >;
        type Error = Status;
        type Future = BoxFuture<Result<Self::Response, Self::Error>>;
        fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }
        fn call(&mut self, request: Request<Streaming<ReflectionRequest>>) -> Self::Future {
            let descriptor_set = self.descriptor_set.clone();
            Box::pin(async move {
                let mut stream = request.into_inner();
                let mut responses = Vec::new();
                while let Some(item) = stream.try_next().await? {
                    if item.list_services.is_empty() {
                        responses.push(Ok(ReflectionResponse {
                            valid_host: String::new(),
                            file_descriptor_response: Some(FileDescriptorResponse {
                                file_descriptor_proto: descriptor_set
                                    .file
                                    .iter()
                                    .map(prost::Message::encode_to_vec)
                                    .collect(),
                            }),
                            list_services_response: None,
                            error_response: None,
                        }));
                    } else {
                        responses.push(Ok(ReflectionResponse {
                            valid_host: String::new(),
                            file_descriptor_response: None,
                            list_services_response: Some(ListServicesResponse {
                                service: vec![ServiceResponse {
                                    name: "nyawit.echo.v1.EchoService".to_string(),
                                }],
                            }),
                            error_response: None,
                        }));
                    }
                }
                Ok(tonic::Response::new(
                    Box::pin(tokio_stream::iter(responses))
                        as Pin<
                            Box<
                                dyn tokio_stream::Stream<Item = Result<ReflectionResponse, Status>>
                                    + Send,
                            >,
                        >,
                ))
            })
        }
    }

    async fn start_server() -> (String, GrpcSchema) {
        let (path, schema) = write_proto();
        let descriptor_set = protox::compile(
            [path
                .file_name()
                .expect("nama")
                .to_string_lossy()
                .into_owned()],
            [path.parent().expect("parent").to_path_buf()],
        )
        .expect("descriptor set");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("addr");
        tokio::spawn(async move {
            let incoming = tokio_stream::wrappers::TcpListenerStream::new(listener);
            Server::builder()
                .add_service(EchoServer {
                    descriptor_set: descriptor_set.clone(),
                })
                .add_service(ReflectionServer { descriptor_set })
                .serve_with_incoming(incoming)
                .await
                .expect("server");
        });
        (format!("http://{addr}"), schema)
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn panggilan_unary_streaming_dan_reflection() {
        let (url, schema) = start_server().await;
        let auth = Auth::Bearer {
            token: "token-uji".to_string(),
        };
        let timeout = Duration::from_secs(5);

        // Tanpa auth: server menolak Unauthenticated.
        let denied = grpc_call(
            &url,
            &schema,
            "nyawit.echo.v1.EchoService/Echo",
            &[serde_json::json!({ "message": "halo", "count": 1 })],
            &[],
            &Auth::None,
            timeout,
            &Settings::default(),
        )
        .await
        .expect_err("harus ditolak");
        assert_eq!(denied.code, Code::Unauthenticated);

        let unary = grpc_call(
            &url,
            &schema,
            "nyawit.echo.v1.EchoService/Echo",
            &[serde_json::json!({ "message": "halo", "count": 1 })],
            &[Header::new("x-client", "nyawit")],
            &auth,
            timeout,
            &Settings::default(),
        )
        .await
        .expect("unary");
        assert_eq!(
            unary.messages,
            vec![serde_json::json!({ "message": "echo: halo", "count": 2 })]
        );
        assert!(unary
            .metadata
            .iter()
            .any(|h| h.name == "x-server" && h.value == "nyawit-test"));

        let watch = grpc_call(
            &url,
            &schema,
            "EchoService/Watch",
            &[serde_json::json!({ "message": "detak", "count": 0 })],
            &[],
            &Auth::None,
            timeout,
            &Settings::default(),
        )
        .await
        .expect("server streaming");
        assert_eq!(watch.messages.len(), 3);
        assert_eq!(watch.messages[2]["message"], "detak-2");

        let collect = grpc_call(
            &url,
            &schema,
            "EchoService/Collect",
            &[
                serde_json::json!({ "message": "a", "count": 1 }),
                serde_json::json!({ "message": "b", "count": 2 }),
            ],
            &[],
            &Auth::None,
            timeout,
            &Settings::default(),
        )
        .await
        .expect("client streaming");
        assert_eq!(
            collect.messages,
            vec![serde_json::json!({ "message": "a,b", "count": 3 })]
        );

        let chat = grpc_call(
            &url,
            &schema,
            "EchoService/Chat",
            &[
                serde_json::json!({ "message": "satu", "count": 1 }),
                serde_json::json!({ "message": "dua", "count": 2 }),
            ],
            &[],
            &Auth::None,
            timeout,
            &Settings::default(),
        )
        .await
        .expect("bidi streaming");
        assert_eq!(chat.messages.len(), 2);
        assert_eq!(chat.messages[0]["message"], "balas: satu");

        // Reflection: skema diambil dari server, lalu dipakai call.
        let reflected =
            grpc_reflection_schema(&url, None, &[], &Auth::None, timeout, &Settings::default())
                .await
                .expect("reflection");
        assert_eq!(reflected.methods().len(), 4);
        let via_reflection = grpc_call(
            &url,
            &reflected,
            "nyawit.echo.v1.EchoService/Echo",
            &[serde_json::json!({ "message": "refleksi", "count": 4 })],
            &[],
            &auth,
            timeout,
            &Settings::default(),
        )
        .await
        .expect("call via reflection");
        assert_eq!(via_reflection.messages[0]["message"], "echo: refleksi");
    }

    #[tokio::test]
    async fn callback_streaming_per_pesan() {
        let (url, schema) = start_server().await;
        let mut seen: Vec<Value> = Vec::new();
        let result = grpc_call_streaming(
            &url,
            &schema,
            "EchoService/Watch",
            &[serde_json::json!({ "message": "detak", "count": 0 })],
            &[],
            &Auth::None,
            Duration::from_secs(5),
            &Settings::default(),
            |value| seen.push(value.clone()),
        )
        .await
        .expect("watch streaming");
        assert_eq!(seen.len(), 3);
        assert_eq!(seen, result.messages);
        assert_eq!(seen[2]["message"], "detak-2");
    }
}
