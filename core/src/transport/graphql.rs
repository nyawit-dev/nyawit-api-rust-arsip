//! GraphQL di core: mengambil introspection lewat mesin HTTP
//! (auth/proxy/cookie/CA/mTLS ikut) lalu memparse skemanya di
//! domain untuk docs explorer + visual builder.

use domain::graphql::{parse_introspection, GqlSchema, INTROSPECTION_QUERY};
use domain::models::{ApiRequest, Method, RequestBody, Settings};

use crate::engine::send_with_settings;

/// Ambil skema GraphQL dari endpoint request (POST introspection).
/// Header/auth/environment request dipakai apa adanya.
pub async fn graphql_introspect(
    request: &ApiRequest,
    settings: &Settings,
) -> Result<GqlSchema, String> {
    let mut probe = request.clone();
    probe.method = Method::Post;
    probe.body = RequestBody::GraphQl {
        query: INTROSPECTION_QUERY.to_string(),
        variables: String::new(),
    };
    let response = send_with_settings(&probe, settings)
        .await
        .map_err(|error| error.to_string())?;
    if !(200..300).contains(&response.status) {
        return Err(format!(
            "introspection gagal: HTTP {} {}",
            response.status,
            response.body.chars().take(200).collect::<String>()
        ));
    }
    let value: serde_json::Value = serde_json::from_str(&response.body)
        .map_err(|error| format!("respons introspection bukan JSON: {error}"))?;
    parse_introspection(&value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[tokio::test]
    async fn introspection_dari_server_mock() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        std::thread::spawn(move || {
            if let Ok((mut socket, _)) = listener.accept() {
                let mut buffer = [0u8; 8192];
                let read = socket.read(&mut buffer).unwrap_or_default();
                let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
                assert!(request.contains("IntrospectionQuery"), "{request}");
                let body = r#"{"data":{"__schema":{
                    "queryType":{"name":"Query"},"mutationType":null,
                    "subscriptionType":null,
                    "types":[
                      {"kind":"OBJECT","name":"Query","fields":[
                        {"name":"halo","args":[],
                         "type":{"kind":"SCALAR","name":"String","ofType":null},
                         "isDeprecated":false}],
                       "inputFields":null,"enumValues":null,"possibleTypes":null},
                      {"kind":"SCALAR","name":"String","fields":null,
                       "inputFields":null,"enumValues":null,"possibleTypes":null}
                    ]}}}"#;
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes());
            }
        });
        let request = ApiRequest::new("gql", Method::Post, format!("http://{addr}/graphql"));
        let schema = graphql_introspect(&request, &Settings::default())
            .await
            .expect("introspection");
        assert_eq!(schema.query_type.as_deref(), Some("Query"));
        assert_eq!(
            schema.root_fields(domain::graphql::GqlOperation::Query)[0].name,
            "halo"
        );
    }
}
