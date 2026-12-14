//! Transport: implementasi contract transport domain.
//! `ReqwestHttpTransport` (HTTP), `TungsteniteWebSocketTransport`
//! (WebSocket), `TonicGrpcTransport` (gRPC), `ReqwestSseTransport`
//! (SSE), plus GraphQL introspection di atas mesin HTTP.

pub mod engine;
pub mod graphql;
pub mod grpc;
pub mod sse;
pub mod timing;
pub mod websocket;

pub use engine::{
    auth_context, send, send_with_settings, EngineError, HttpEngine, ReqwestHttpTransport,
};
pub use graphql::graphql_introspect;
pub use grpc::TonicGrpcTransport;
pub use sse::{collect_sse, sse_request, stream_sse, stream_sse_cancellable, ReqwestSseTransport};
pub use websocket::{
    connect_ws, connect_ws_with_settings, ws_roundtrip, ws_roundtrip_with_settings,
    TungsteniteWebSocketTransport, WsCommand, WsSessionHandle,
};
