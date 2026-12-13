//! Server gRPC echo contoh untuk `examples/echo.proto`
//! (unary + server/client/bidi-streaming + reflection), ditulis
//! manual dengan tonic tanpa codegen — pasangan smoke test CLI:
//!
//! ```bash
//! cargo run -p nyawit-core --example grpc_echo_server -- 50051
//! cargo run -p cli -- grpc --proto examples/echo.proto \
//!   --method nyawit.echo.v1.EchoService/Echo \
//!   --data '{"message":"halo","count":1}' http://localhost:50051
//! cargo run -p cli -- grpc --reflection --list http://localhost:50051
//! ```

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_util::TryStreamExt;
use tonic::codec::{Codec, DecodeBuf, Decoder, EncodeBuf, Encoder};
use tonic::codegen::Service;
use tonic::server::NamedService;
use tonic::transport::Server;
use tonic::{Request, Response, Status, Streaming};

#[derive(Clone, PartialEq, prost::Message)]
struct EchoMessage {
    #[prost(string, tag = "1")]
    message: String,
    #[prost(int32, tag = "2")]
    count: i32,
}

#[derive(Clone, PartialEq, prost::Message)]
struct ReflectionRequest {
    #[prost(string, tag = "4")]
    file_containing_symbol: String,
    #[prost(string, tag = "7")]
    list_services: String,
}

#[derive(Clone, PartialEq, prost::Message)]
struct ReflectionResponse {
    #[prost(message, optional, tag = "4")]
    file_descriptor_response: Option<FileDescriptorResponse>,
    #[prost(message, optional, tag = "6")]
    list_services_response: Option<ListServicesResponse>,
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

#[derive(Clone)]
struct ProstCodec<T, U> {
    marker: std::marker::PhantomData<(T, U)>,
}

impl<T, U> ProstCodec<T, U> {
    fn new() -> Self {
        Self {
            marker: std::marker::PhantomData,
        }
    }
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

type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;
type BoxStream<T> = Pin<Box<dyn tokio_stream::Stream<Item = Result<T, Status>> + Send>>;

macro_rules! service_impl {
    ($name:ty, $request:ty, $response:ty, $body:expr) => {
        impl Service<Request<$request>> for $name {
            type Response = Response<$response>;
            type Error = Status;
            type Future = BoxFuture<Result<Self::Response, Self::Error>>;

            fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
                Poll::Ready(Ok(()))
            }

            fn call(&mut self, request: Request<$request>) -> Self::Future {
                let handler: fn(Request<$request>) -> Self::Future = $body;
                handler(request)
            }
        }
    };
}

struct EchoUnary;
service_impl!(EchoUnary, EchoMessage, EchoMessage, |request| {
    Box::pin(async move {
        let input = request.into_inner();
        Ok(Response::new(EchoMessage {
            message: format!("echo: {}", input.message),
            count: input.count + 1,
        }))
    })
});

struct EchoWatch;
service_impl!(EchoWatch, EchoMessage, BoxStream<EchoMessage>, |request| {
    Box::pin(async move {
        let input = request.into_inner();
        let items: Vec<Result<EchoMessage, Status>> = (0..3)
            .map(|index| {
                Ok(EchoMessage {
                    message: format!("{}-{index}", input.message),
                    count: index,
                })
            })
            .collect();
        Ok(Response::new(
            Box::pin(tokio_stream::iter(items)) as BoxStream<EchoMessage>
        ))
    })
});

struct EchoCollect;
service_impl!(
    EchoCollect,
    Streaming<EchoMessage>,
    EchoMessage,
    |request| {
        Box::pin(async move {
            let mut stream = request.into_inner();
            let mut parts = Vec::new();
            let mut total = 0;
            while let Some(item) = stream.try_next().await? {
                parts.push(item.message);
                total += item.count;
            }
            Ok(Response::new(EchoMessage {
                message: parts.join(","),
                count: total,
            }))
        })
    }
);

struct EchoChat;
service_impl!(
    EchoChat,
    Streaming<EchoMessage>,
    BoxStream<EchoMessage>,
    |request| {
        Box::pin(async move {
            let mapped = request.into_inner().map_ok(|item| EchoMessage {
                message: format!("balas: {}", item.message),
                count: item.count,
            });
            Ok(Response::new(Box::pin(mapped) as BoxStream<EchoMessage>))
        })
    }
);

#[derive(Clone)]
struct EchoServer;

impl NamedService for EchoServer {
    const NAME: &'static str = "nyawit.echo.v1.EchoService";
}

impl Service<tonic::codegen::http::Request<tonic::body::Body>> for EchoServer {
    type Response = tonic::codegen::http::Response<tonic::body::Body>;
    type Error = std::convert::Infallible;
    type Future = BoxFuture<Result<Self::Response, Self::Error>>;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: tonic::codegen::http::Request<tonic::body::Body>) -> Self::Future {
        Box::pin(async move {
            let path = request.uri().path().to_string();
            let mut grpc = tonic::server::Grpc::new(ProstCodec::<EchoMessage, EchoMessage>::new());
            let response = match path.as_str() {
                "/nyawit.echo.v1.EchoService/Echo" => grpc.unary(EchoUnary, request).await,
                "/nyawit.echo.v1.EchoService/Watch" => {
                    grpc.server_streaming(EchoWatch, request).await
                }
                "/nyawit.echo.v1.EchoService/Collect" => {
                    grpc.client_streaming(EchoCollect, request).await
                }
                "/nyawit.echo.v1.EchoService/Chat" => grpc.streaming(EchoChat, request).await,
                _ => tonic::codegen::http::Response::builder()
                    .status(404)
                    .body(tonic::body::Body::default())
                    .expect("404"),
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

    fn call(&mut self, request: tonic::codegen::http::Request<tonic::body::Body>) -> Self::Future {
        let descriptor_set = self.descriptor_set.clone();
        Box::pin(async move {
            let mut grpc = tonic::server::Grpc::new(ProstCodec::<
                ReflectionResponse,
                ReflectionRequest,
            >::new());
            let service = ReflectionService { descriptor_set };
            Ok(grpc.streaming(service, request).await)
        })
    }
}

struct ReflectionService {
    descriptor_set: prost_types::FileDescriptorSet,
}

impl Service<Request<Streaming<ReflectionRequest>>> for ReflectionService {
    type Response = Response<BoxStream<ReflectionResponse>>;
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
                        file_descriptor_response: Some(FileDescriptorResponse {
                            file_descriptor_proto: descriptor_set
                                .file
                                .iter()
                                .map(prost::Message::encode_to_vec)
                                .collect(),
                        }),
                        list_services_response: None,
                    }));
                } else {
                    responses.push(Ok(ReflectionResponse {
                        file_descriptor_response: None,
                        list_services_response: Some(ListServicesResponse {
                            service: vec![ServiceResponse {
                                name: "nyawit.echo.v1.EchoService".to_string(),
                            }],
                        }),
                    }));
                }
            }
            Ok(Response::new(
                Box::pin(tokio_stream::iter(responses)) as BoxStream<ReflectionResponse>
            ))
        })
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(50051);
    let proto_path = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "examples/echo.proto".to_string());
    let path = std::path::Path::new(&proto_path);
    let descriptor_set = protox::compile(
        [path
            .file_name()
            .expect("nama file proto")
            .to_string_lossy()
            .into_owned()],
        [path.parent().unwrap_or_else(|| std::path::Path::new("."))],
    )?;
    let addr = format!("127.0.0.1:{port}").parse()?;
    println!("gRPC echo server di http://{addr} (proto {proto_path})");
    Server::builder()
        .add_service(EchoServer)
        .add_service(ReflectionServer { descriptor_set })
        .serve(addr)
        .await?;
    Ok(())
}
