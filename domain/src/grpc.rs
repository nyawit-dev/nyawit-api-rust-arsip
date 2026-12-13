//! Model gRPC + parser .proto sederhana (murni, tanpa protoc).
//!
//! Parser ini cukup untuk mendaftar package, message + field,
//! enum, service + method (termasuk streaming) untuk GUI/CLI dan
//! contoh JSON. Kompilasi descriptor sungguhan untuk panggilan
//! dinamis dilakukan core dengan protox + prost-reflect, jadi
//! parser ini tidak perlu memahami semua opsi proto.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtoLabel {
    Singular,
    Optional,
    Repeated,
    Required,
    Map,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtoField {
    pub name: String,
    /// Tipe tertulis, mis. `string`, `pkg.User`, `map<string, int32>`.
    pub type_name: String,
    pub number: u32,
    pub label: ProtoLabel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oneof: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtoMessage {
    pub name: String,
    pub full_name: String,
    #[serde(default)]
    pub fields: Vec<ProtoField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtoEnum {
    pub name: String,
    pub full_name: String,
    #[serde(default)]
    pub values: Vec<(String, i64)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtoMethod {
    pub name: String,
    pub input_type: String,
    pub output_type: String,
    #[serde(default)]
    pub client_streaming: bool,
    #[serde(default)]
    pub server_streaming: bool,
}

impl ProtoMethod {
    pub fn streaming_label(&self) -> &'static str {
        match (self.client_streaming, self.server_streaming) {
            (false, false) => "unary",
            (false, true) => "server-streaming",
            (true, false) => "client-streaming",
            (true, true) => "bidi-streaming",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtoService {
    pub name: String,
    pub full_name: String,
    #[serde(default)]
    pub methods: Vec<ProtoMethod>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ProtoFile {
    #[serde(default)]
    pub package: String,
    #[serde(default)]
    pub imports: Vec<String>,
    #[serde(default)]
    pub messages: Vec<ProtoMessage>,
    #[serde(default)]
    pub enums: Vec<ProtoEnum>,
    #[serde(default)]
    pub services: Vec<ProtoService>,
}

impl ProtoFile {
    pub fn message(&self, name: &str) -> Option<&ProtoMessage> {
        let clean = name.trim_start_matches('.');
        self.messages.iter().find(|m| {
            m.full_name == clean
                || m.name == clean
                || (!self.package.is_empty()
                    && m.full_name == format!("{}.{}", self.package, clean))
        })
    }

    pub fn enum_by_name(&self, name: &str) -> Option<&ProtoEnum> {
        let clean = name.trim_start_matches('.');
        self.enums
            .iter()
            .find(|e| e.full_name == clean || e.name == clean)
    }

    /// Cari method dari `pkg.Service/Method`, `pkg.Service.Method`,
    /// atau `Service/Method`. Mengembalikan (service, method).
    pub fn find_method(&self, spec: &str) -> Option<(&ProtoService, &ProtoMethod)> {
        let spec = spec.trim().trim_start_matches('/');
        let (service_part, method_part) = match spec.rsplit_once('/') {
            Some((service, method)) => (service, method),
            None => spec.rsplit_once('.')?,
        };
        for service in &self.services {
            if service.full_name == service_part || service.name == service_part {
                if let Some(method) = service.methods.iter().find(|m| m.name == method_part) {
                    return Some((service, method));
                }
            }
        }
        None
    }

    /// Contoh JSON untuk message input (skeleton untuk editor).
    pub fn example_json(&self, message_name: &str) -> Value {
        match self.message(message_name) {
            Some(message) => self.example_message(message, 0),
            None => json!({}),
        }
    }

    fn example_message(&self, message: &ProtoMessage, depth: usize) -> Value {
        let mut object = Map::new();
        for field in &message.fields {
            let value = self.example_value(field, depth);
            object.insert(field.name.clone(), value);
        }
        Value::Object(object)
    }

    fn example_value(&self, field: &ProtoField, depth: usize) -> Value {
        if field.label == ProtoLabel::Map {
            let key = field.map_key.as_deref().unwrap_or("string");
            let sample_key = if key == "string" { "kunci" } else { "1" };
            let inner = ProtoField {
                name: field.name.clone(),
                type_name: field.map_value.clone().unwrap_or_default(),
                number: field.number,
                label: ProtoLabel::Singular,
                map_key: None,
                map_value: None,
                oneof: None,
            };
            let mut object = Map::new();
            object.insert(sample_key.to_string(), self.example_value(&inner, depth));
            return Value::Object(object);
        }
        let single = self.example_single(&field.type_name, depth);
        if field.label == ProtoLabel::Repeated {
            json!([single])
        } else {
            single
        }
    }

    fn example_single(&self, type_name: &str, depth: usize) -> Value {
        match type_name {
            "string" | "bytes" => json!(""),
            "bool" => json!(false),
            "float" | "double" => json!(0.0),
            "int32" | "int64" | "uint32" | "uint64" | "sint32" | "sint64" | "fixed32"
            | "fixed64" | "sfixed32" | "sfixed64" => json!(0),
            other => {
                if let Some(enum_def) = self.enum_by_name(other) {
                    return enum_def
                        .values
                        .first()
                        .map_or_else(|| json!(0), |(name, _)| json!(name));
                }
                if depth < 3 {
                    if let Some(message) = self.message(other) {
                        return self.example_message(message, depth + 1);
                    }
                }
                json!({})
            }
        }
    }

    /// Ringkasan teks untuk GUI/CLI: service/method + message.
    pub fn summary_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if !self.package.is_empty() {
            lines.push(format!("package {}", self.package));
        }
        for service in &self.services {
            lines.push(format!("service {}", service.full_name));
            for method in &service.methods {
                lines.push(format!(
                    "  rpc {} ({}) returns ({}) [{}]",
                    method.name,
                    method.input_type,
                    method.output_type,
                    method.streaming_label()
                ));
            }
        }
        for message in &self.messages {
            lines.push(format!("message {}", message.full_name));
            for field in &message.fields {
                lines.push(format!(
                    "  {} {} = {}",
                    field.type_name, field.name, field.number
                ));
            }
        }
        for enum_def in &self.enums {
            let values = enum_def
                .values
                .iter()
                .map(|(name, number)| format!("{name}={number}"))
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(format!("enum {} {{ {values} }}", enum_def.full_name));
        }
        lines
    }
}

/// Path gRPC untuk method: `/pkg.Service/Method`.
pub fn method_path(service_full_name: &str, method_name: &str) -> String {
    format!("/{service_full_name}/{method_name}")
}

// ---------------------------------------------------------------------
// Tokenizer + parser rekursif sederhana
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Ident(String),
    Number(String),
    Str(String),
    Symbol(char),
}

fn tokenize(text: &str) -> Vec<Token> {
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        match byte {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
            }
            b'"' | b'\'' => {
                let quote = byte;
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != quote {
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                tokens.push(Token::Str(
                    String::from_utf8_lossy(&bytes[start..i]).into_owned(),
                ));
                i += 1;
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
                {
                    i += 1;
                }
                // Titik di akhir bukan bagian identifier.
                let mut end = i;
                while end > start && bytes[end - 1] == b'.' {
                    end -= 1;
                }
                tokens.push(Token::Ident(
                    String::from_utf8_lossy(&bytes[start..end]).into_owned(),
                ));
                // Sisa titik menjadi simbol terpisah bila ada.
                for _ in end..i {
                    tokens.push(Token::Symbol('.'));
                }
            }
            b'0'..=b'9' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.') {
                    i += 1;
                }
                tokens.push(Token::Number(
                    String::from_utf8_lossy(&bytes[start..i]).into_owned(),
                ));
            }
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            other => {
                tokens.push(Token::Symbol(other as char));
                i += 1;
            }
        }
    }
    tokens
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    file: ProtoFile,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.pos).cloned();
        if token.is_some() {
            self.pos += 1;
        }
        token
    }

    fn peek_ident(&self) -> Option<&str> {
        match self.peek() {
            Some(Token::Ident(text)) => Some(text),
            _ => None,
        }
    }

    fn eat_symbol(&mut self, symbol: char) -> bool {
        if self.peek() == Some(&Token::Symbol(symbol)) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_symbol(&mut self, symbol: char) -> Result<(), String> {
        if self.eat_symbol(symbol) {
            Ok(())
        } else {
            Err(format!(
                "proto: diharapkan '{symbol}', ditemukan {:?}",
                self.peek()
            ))
        }
    }

    fn ident(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Token::Ident(text)) => Ok(text),
            other => Err(format!("proto: diharapkan identifier, ditemukan {other:?}")),
        }
    }

    /// Nama tipe: identifier bertitik, boleh diawali titik.
    fn type_name(&mut self) -> Result<String, String> {
        let leading_dot = self.eat_symbol('.');
        let name = self.ident()?;
        Ok(if leading_dot {
            format!(".{name}")
        } else {
            name
        })
    }

    fn skip_to_semicolon(&mut self) {
        let mut depth = 0i32;
        while let Some(token) = self.next() {
            match token {
                Token::Symbol('{' | '[' | '(') => depth += 1,
                Token::Symbol('}' | ']' | ')') => {
                    if depth == 0 {
                        self.pos -= 1;
                        return;
                    }
                    depth -= 1;
                }
                Token::Symbol(';') if depth == 0 => return,
                _ => {}
            }
        }
    }

    fn skip_block(&mut self) {
        if !self.eat_symbol('{') {
            self.skip_to_semicolon();
            return;
        }
        let mut depth = 1i32;
        while let Some(token) = self.next() {
            match token {
                Token::Symbol('{') => depth += 1,
                Token::Symbol('}') => {
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    fn qualify(prefix: &str, name: &str) -> String {
        if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}.{name}")
        }
    }

    fn parse_file(&mut self) -> Result<(), String> {
        while self.peek().is_some() {
            match self.peek_ident() {
                Some("syntax" | "edition") => {
                    self.next();
                    self.skip_to_semicolon();
                }
                Some("package") => {
                    self.next();
                    self.file.package = self.ident()?;
                    self.expect_symbol(';')?;
                }
                Some("import") => {
                    self.next();
                    // import public/weak "path";
                    if matches!(self.peek_ident(), Some("public" | "weak")) {
                        self.next();
                    }
                    if let Some(Token::Str(path)) = self.next() {
                        self.file.imports.push(path);
                    }
                    self.skip_to_semicolon();
                }
                Some("message") => self.parse_message("")?,
                Some("enum") => self.parse_enum("")?,
                Some("service") => self.parse_service()?,
                Some(_) => {
                    // option / extend / reserved / dll di level file.
                    self.next();
                    if self.peek() == Some(&Token::Symbol('{')) {
                        self.skip_block();
                    } else {
                        self.skip_to_semicolon();
                    }
                }
                None => {
                    self.next();
                }
            }
        }
        // Nama penuh service dihitung setelah package diketahui
        // (package bisa muncul sesudah definisi secara teori).
        let package = self.file.package.clone();
        for service in &mut self.file.services {
            if !package.is_empty() && !service.full_name.contains('.') {
                service.full_name = format!("{package}.{}", service.name);
            }
        }
        Ok(())
    }

    fn parse_message(&mut self, parent: &str) -> Result<(), String> {
        self.next(); // message
        let name = self.ident()?;
        let prefix = if parent.is_empty() {
            self.file.package.clone()
        } else {
            parent.to_string()
        };
        let full_name = Self::qualify(&prefix, &name);
        self.expect_symbol('{')?;
        let mut message = ProtoMessage {
            name,
            full_name: full_name.clone(),
            fields: Vec::new(),
        };
        loop {
            match self.peek() {
                None => return Err("proto: message tidak ditutup".to_string()),
                Some(Token::Symbol('}')) => {
                    self.next();
                    break;
                }
                Some(Token::Symbol(';')) => {
                    self.next();
                }
                _ => match self.peek_ident() {
                    Some("message") => self.parse_message(&full_name)?,
                    Some("enum") => self.parse_enum(&full_name)?,
                    Some("oneof") => {
                        self.next();
                        let oneof_name = self.ident()?;
                        self.expect_symbol('{')?;
                        loop {
                            match self.peek() {
                                Some(Token::Symbol('}')) => {
                                    self.next();
                                    break;
                                }
                                Some(Token::Symbol(';')) => {
                                    self.next();
                                }
                                Some(_) if self.peek_ident() == Some("option") => {
                                    self.next();
                                    self.skip_to_semicolon();
                                }
                                Some(_) => {
                                    let mut field = self.parse_field()?;
                                    field.oneof = Some(oneof_name.clone());
                                    message.fields.push(field);
                                }
                                None => return Err("proto: oneof tidak ditutup".to_string()),
                            }
                        }
                    }
                    Some("option" | "reserved" | "extensions" | "extend" | "map_entry") => {
                        self.next();
                        if self.peek() == Some(&Token::Symbol('{')) {
                            self.skip_block();
                        } else {
                            self.skip_to_semicolon();
                        }
                    }
                    Some(_) => {
                        message.fields.push(self.parse_field()?);
                    }
                    None => {
                        self.next();
                    }
                },
            }
        }
        self.file.messages.push(message);
        Ok(())
    }

    fn parse_field(&mut self) -> Result<ProtoField, String> {
        let mut label = ProtoLabel::Singular;
        match self.peek_ident() {
            Some("optional") => {
                self.next();
                label = ProtoLabel::Optional;
            }
            Some("repeated") => {
                self.next();
                label = ProtoLabel::Repeated;
            }
            Some("required") => {
                self.next();
                label = ProtoLabel::Required;
            }
            _ => {}
        }
        // map<key, value> name = N;
        if self.peek_ident() == Some("map")
            && self.tokens.get(self.pos + 1) == Some(&Token::Symbol('<'))
        {
            self.next();
            self.expect_symbol('<')?;
            let key = self.type_name()?;
            self.expect_symbol(',')?;
            let value = self.type_name()?;
            self.expect_symbol('>')?;
            let name = self.ident()?;
            self.expect_symbol('=')?;
            let number = self.number()?;
            self.skip_to_semicolon();
            return Ok(ProtoField {
                name,
                type_name: format!("map<{key}, {value}>"),
                number,
                label: ProtoLabel::Map,
                map_key: Some(key),
                map_value: Some(value),
                oneof: None,
            });
        }
        let type_name = self.type_name()?;
        let name = self.ident()?;
        self.expect_symbol('=')?;
        let number = self.number()?;
        self.skip_to_semicolon();
        Ok(ProtoField {
            name,
            type_name,
            number,
            label,
            map_key: None,
            map_value: None,
            oneof: None,
        })
    }

    fn number(&mut self) -> Result<u32, String> {
        let negative = self.eat_symbol('-');
        match self.next() {
            Some(Token::Number(text)) => {
                let value: i64 = if let Some(hex) = text.strip_prefix("0x") {
                    i64::from_str_radix(hex, 16).unwrap_or_default()
                } else {
                    text.parse().unwrap_or_default()
                };
                let value = if negative { -value } else { value };
                u32::try_from(value).map_err(|_| format!("proto: nomor field invalid {value}"))
            }
            other => Err(format!("proto: diharapkan nomor, ditemukan {other:?}")),
        }
    }

    fn parse_enum(&mut self, parent: &str) -> Result<(), String> {
        self.next(); // enum
        let name = self.ident()?;
        let prefix = if parent.is_empty() {
            self.file.package.clone()
        } else {
            parent.to_string()
        };
        let full_name = Self::qualify(&prefix, &name);
        self.expect_symbol('{')?;
        let mut values = Vec::new();
        loop {
            match self.peek() {
                None => return Err("proto: enum tidak ditutup".to_string()),
                Some(Token::Symbol('}')) => {
                    self.next();
                    break;
                }
                Some(Token::Symbol(';')) => {
                    self.next();
                }
                _ => {
                    if self.peek_ident() == Some("option") || self.peek_ident() == Some("reserved")
                    {
                        self.next();
                        self.skip_to_semicolon();
                        continue;
                    }
                    let value_name = self.ident()?;
                    self.expect_symbol('=')?;
                    let negative = self.eat_symbol('-');
                    let number = match self.next() {
                        Some(Token::Number(text)) => {
                            let parsed: i64 = text.parse().unwrap_or_default();
                            if negative {
                                -parsed
                            } else {
                                parsed
                            }
                        }
                        other => {
                            return Err(format!(
                                "proto: nilai enum harus angka, ditemukan {other:?}"
                            ));
                        }
                    };
                    values.push((value_name, number));
                    self.skip_to_semicolon();
                }
            }
        }
        self.file.enums.push(ProtoEnum {
            name,
            full_name,
            values,
        });
        Ok(())
    }

    fn parse_service(&mut self) -> Result<(), String> {
        self.next(); // service
        let name = self.ident()?;
        let full_name = Self::qualify(&self.file.package.clone(), &name);
        self.expect_symbol('{')?;
        let mut service = ProtoService {
            name,
            full_name,
            methods: Vec::new(),
        };
        loop {
            match self.peek() {
                None => return Err("proto: service tidak ditutup".to_string()),
                Some(Token::Symbol('}')) => {
                    self.next();
                    break;
                }
                Some(Token::Symbol(';')) => {
                    self.next();
                }
                _ => {
                    if self.peek_ident() == Some("rpc") {
                        self.next();
                        let method_name = self.ident()?;
                        self.expect_symbol('(')?;
                        let client_streaming = if self.peek_ident() == Some("stream") {
                            self.next();
                            true
                        } else {
                            false
                        };
                        let input_type = self.type_name()?;
                        self.expect_symbol(')')?;
                        if self.peek_ident() == Some("returns") {
                            self.next();
                        } else {
                            return Err("proto: rpc tanpa returns".to_string());
                        }
                        self.expect_symbol('(')?;
                        let server_streaming = if self.peek_ident() == Some("stream") {
                            self.next();
                            true
                        } else {
                            false
                        };
                        let output_type = self.type_name()?;
                        self.expect_symbol(')')?;
                        // ; atau { option ...; }
                        if self.peek() == Some(&Token::Symbol('{')) {
                            self.skip_block();
                        } else {
                            self.expect_symbol(';')?;
                        }
                        service.methods.push(ProtoMethod {
                            name: method_name,
                            input_type,
                            output_type,
                            client_streaming,
                            server_streaming,
                        });
                    } else {
                        self.next();
                        if self.peek() == Some(&Token::Symbol('{')) {
                            self.skip_block();
                        } else {
                            self.skip_to_semicolon();
                        }
                    }
                }
            }
        }
        self.file.services.push(service);
        Ok(())
    }
}

/// Parse teks .proto menjadi model sederhana.
pub fn parse_proto(text: &str) -> Result<ProtoFile, String> {
    let mut parser = Parser {
        tokens: tokenize(text),
        pos: 0,
        file: ProtoFile::default(),
    };
    parser.parse_file()?;
    Ok(parser.file)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROTO: &str = r#"
        syntax = "proto3";
        package nyawit.echo.v1;
        import "google/protobuf/empty.proto";
        option go_package = "example.com/echo";

        // Komentar baris
        message EchoRequest {
          string message = 1;
          int32 count = 2;
          repeated string tags = 3;
          map<string, int32> scores = 4;
          optional User user = 5;
          oneof kind {
            string text = 6;
            int64 number = 7;
          }
          message Inner { bool ok = 1; }
          Inner inner = 8;
          reserved 9, 10;
        }
        message User { string name = 1; Role role = 2; }
        message EchoResponse { string message = 1; }
        enum Role { ROLE_UNSPECIFIED = 0; ADMIN = 1; }

        service EchoService {
          rpc Echo (EchoRequest) returns (EchoResponse);
          rpc Watch (EchoRequest) returns (stream EchoResponse) {
            option (google.api.http) = { post: "/v1/echo" };
          }
          rpc Collect (stream EchoRequest) returns (EchoResponse);
          rpc Chat (stream EchoRequest) returns (stream EchoResponse);
        }
    "#;

    #[test]
    fn parse_proto_lengkap() {
        let file = parse_proto(PROTO).expect("parse");
        assert_eq!(file.package, "nyawit.echo.v1");
        assert_eq!(file.imports, vec!["google/protobuf/empty.proto"]);
        let request = file.message("EchoRequest").expect("message");
        assert_eq!(request.full_name, "nyawit.echo.v1.EchoRequest");
        assert_eq!(request.fields.len(), 8);
        assert_eq!(request.fields[2].label, ProtoLabel::Repeated);
        assert_eq!(request.fields[3].label, ProtoLabel::Map);
        assert_eq!(request.fields[3].map_value.as_deref(), Some("int32"));
        assert_eq!(request.fields[5].oneof.as_deref(), Some("kind"));
        assert!(file.message("nyawit.echo.v1.EchoRequest.Inner").is_some());
        assert_eq!(file.enums[0].values[1], ("ADMIN".to_string(), 1));

        let (service, method) = file
            .find_method("nyawit.echo.v1.EchoService/Watch")
            .expect("method");
        assert_eq!(service.name, "EchoService");
        assert!(method.server_streaming);
        assert_eq!(method.streaming_label(), "server-streaming");
        let (_, chat) = file.find_method("EchoService.Chat").expect("chat");
        assert_eq!(chat.streaming_label(), "bidi-streaming");
        assert_eq!(
            method_path(&service.full_name, "Echo"),
            "/nyawit.echo.v1.EchoService/Echo"
        );
    }

    #[test]
    fn contoh_json_dari_message() {
        let file = parse_proto(PROTO).expect("parse");
        let example = file.example_json("EchoRequest");
        assert_eq!(example["message"], json!(""));
        assert_eq!(example["tags"], json!([""]));
        assert_eq!(example["scores"], json!({ "kunci": 0 }));
        assert_eq!(example["user"]["role"], json!("ROLE_UNSPECIFIED"));
        assert_eq!(example["inner"]["ok"], json!(false));
    }

    #[test]
    fn proto_rusak_error() {
        assert!(parse_proto("message {").is_err());
        assert!(parse_proto("service S { rpc X (A) }").is_err());
    }
}
