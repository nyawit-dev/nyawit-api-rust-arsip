//! GraphQL murni: query introspection standar, parsing skema,
//! pencarian tipe, docs explorer sederhana, dan visual query
//! builder dasar (pilih field root -> query terbentuk).
//!
//! Pengambilan introspection lewat HTTP tinggal di core; domain
//! hanya mengubah JSON respons menjadi model skema yang bisa
//! dites dengan fixture.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Query introspection standar (kedalaman typeRef 7, seperti
/// GraphiQL/Insomnia) untuk docs explorer + builder.
pub const INTROSPECTION_QUERY: &str = r"
query IntrospectionQuery {
  __schema {
    queryType { name }
    mutationType { name }
    subscriptionType { name }
    types {
      ...FullType
    }
  }
}
fragment FullType on __Type {
  kind
  name
  description
  fields(includeDeprecated: true) {
    name
    description
    args { ...InputValue }
    type { ...TypeRef }
    isDeprecated
    deprecationReason
  }
  inputFields { ...InputValue }
  interfaces { ...TypeRef }
  enumValues(includeDeprecated: true) {
    name
    description
    isDeprecated
    deprecationReason
  }
  possibleTypes { ...TypeRef }
}
fragment InputValue on __InputValue {
  name
  description
  type { ...TypeRef }
  defaultValue
}
fragment TypeRef on __Type {
  kind
  name
  ofType {
    kind
    name
    ofType {
      kind
      name
      ofType {
        kind
        name
        ofType {
          kind
          name
          ofType {
            kind
            name
            ofType {
              kind
              name
              ofType {
                kind
                name
              }
            }
          }
        }
      }
    }
  }
}
";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GqlTypeKind {
    Scalar,
    Object,
    Interface,
    Union,
    Enum,
    InputObject,
    List,
    NonNull,
}

impl GqlTypeKind {
    pub fn from_name(name: &str) -> GqlTypeKind {
        match name {
            "OBJECT" => GqlTypeKind::Object,
            "INTERFACE" => GqlTypeKind::Interface,
            "UNION" => GqlTypeKind::Union,
            "ENUM" => GqlTypeKind::Enum,
            "INPUT_OBJECT" => GqlTypeKind::InputObject,
            "LIST" => GqlTypeKind::List,
            "NON_NULL" => GqlTypeKind::NonNull,
            _ => GqlTypeKind::Scalar,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GqlTypeKind::Scalar => "SCALAR",
            GqlTypeKind::Object => "OBJECT",
            GqlTypeKind::Interface => "INTERFACE",
            GqlTypeKind::Union => "UNION",
            GqlTypeKind::Enum => "ENUM",
            GqlTypeKind::InputObject => "INPUT_OBJECT",
            GqlTypeKind::List => "LIST",
            GqlTypeKind::NonNull => "NON_NULL",
        }
    }

    /// Tipe daun: tidak punya subfield untuk builder.
    pub fn is_leaf(self) -> bool {
        matches!(self, GqlTypeKind::Scalar | GqlTypeKind::Enum)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GqlArg {
    pub name: String,
    /// Tampilan tipe, mis. `[ID!]!`.
    pub type_name: String,
    /// Nama tipe bernama paling dalam, mis. `ID`.
    pub named_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl GqlArg {
    /// Wajib diisi: `NON_NULL` tanpa default.
    pub fn is_required(&self) -> bool {
        self.type_name.ends_with('!') && self.default_value.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GqlField {
    pub name: String,
    pub type_name: String,
    pub named_type: String,
    #[serde(default)]
    pub args: Vec<GqlArg>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub deprecated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GqlEnumValue {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub deprecated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GqlType {
    pub name: String,
    pub kind: GqlTypeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub fields: Vec<GqlField>,
    #[serde(default)]
    pub input_fields: Vec<GqlArg>,
    #[serde(default)]
    pub enum_values: Vec<GqlEnumValue>,
    #[serde(default)]
    pub possible_types: Vec<String>,
}

impl GqlType {
    pub fn is_introspection(&self) -> bool {
        self.name.starts_with("__")
    }

    /// Baris docs explorer: `field(arg: Type): ReturnType`.
    pub fn docs_lines(&self) -> Vec<String> {
        let mut lines = vec![format!("{} {}", self.kind.label(), self.name)];
        if let Some(description) = &self.description {
            if !description.trim().is_empty() {
                lines.push(format!("  {description}"));
            }
        }
        for field in &self.fields {
            let args = if field.args.is_empty() {
                String::new()
            } else {
                let inner = field
                    .args
                    .iter()
                    .map(|arg| format!("{}: {}", arg.name, arg.type_name))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("({inner})")
            };
            let deprecated = if field.deprecated {
                " (deprecated)"
            } else {
                ""
            };
            lines.push(format!(
                "  {}{args}: {}{deprecated}",
                field.name, field.type_name
            ));
        }
        for field in &self.input_fields {
            lines.push(format!("  {}: {}", field.name, field.type_name));
        }
        for value in &self.enum_values {
            lines.push(format!("  {}", value.name));
        }
        for possible in &self.possible_types {
            lines.push(format!("  | {possible}"));
        }
        lines
    }
}

/// Operasi root GraphQL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GqlOperation {
    Query,
    Mutation,
    Subscription,
}

impl GqlOperation {
    pub fn label(self) -> &'static str {
        match self {
            GqlOperation::Query => "query",
            GqlOperation::Mutation => "mutation",
            GqlOperation::Subscription => "subscription",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GqlSchema {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mutation_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_type: Option<String>,
    #[serde(default)]
    pub types: Vec<GqlType>,
}

impl GqlSchema {
    pub fn type_by_name(&self, name: &str) -> Option<&GqlType> {
        self.types.iter().find(|t| t.name == name)
    }

    /// Tipe pengguna (tanpa tipe introspection `__*`), terurut nama.
    pub fn user_types(&self) -> Vec<&GqlType> {
        let mut types: Vec<&GqlType> = self
            .types
            .iter()
            .filter(|t| !t.is_introspection())
            .collect();
        types.sort_by(|a, b| a.name.cmp(&b.name));
        types
    }

    /// Cari tipe berdasarkan nama/deskripsi (case-insensitive).
    pub fn search_types(&self, query: &str) -> Vec<&GqlType> {
        let needle = query.trim().to_ascii_lowercase();
        self.user_types()
            .into_iter()
            .filter(|t| {
                needle.is_empty()
                    || t.name.to_ascii_lowercase().contains(&needle)
                    || t.description
                        .as_deref()
                        .unwrap_or_default()
                        .to_ascii_lowercase()
                        .contains(&needle)
                    || t.fields
                        .iter()
                        .any(|f| f.name.to_ascii_lowercase().contains(&needle))
            })
            .collect()
    }

    pub fn root_type(&self, operation: GqlOperation) -> Option<&GqlType> {
        let name = match operation {
            GqlOperation::Query => self.query_type.as_deref(),
            GqlOperation::Mutation => self.mutation_type.as_deref(),
            GqlOperation::Subscription => self.subscription_type.as_deref(),
        }?;
        self.type_by_name(name)
    }

    pub fn root_fields(&self, operation: GqlOperation) -> Vec<&GqlField> {
        self.root_type(operation)
            .map_or_else(Vec::new, |t| t.fields.iter().collect())
    }

    /// Visual builder dasar: field root terpilih menjadi query.
    /// Subfield skalar/enum tipe objek diperluas rekursif sampai
    /// kedalaman 3 dengan penjaga siklus; argumen wajib ditandai
    /// komentar agar pengguna mengisinya.
    pub fn build_query(&self, operation: GqlOperation, selected: &[String]) -> String {
        let root = self.root_type(operation);
        let mut out = String::new();
        let _ = writeln!(out, "{} {{", operation.label());
        for name in selected {
            let Some(field) = root.and_then(|t| t.fields.iter().find(|f| &f.name == name)) else {
                continue;
            };
            let required: Vec<&GqlArg> = field.args.iter().filter(|a| a.is_required()).collect();
            if !required.is_empty() {
                let list = required
                    .iter()
                    .map(|a| format!("{}: {}", a.name, a.type_name))
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = writeln!(out, "  # argumen wajib: {list}");
            }
            let mut visited = BTreeSet::new();
            self.write_field(&mut out, field, 1, 0, &mut visited);
        }
        out.push_str("}\n");
        out
    }

    fn write_field(
        &self,
        out: &mut String,
        field: &GqlField,
        indent: usize,
        depth: usize,
        visited: &mut BTreeSet<String>,
    ) {
        let pad = "  ".repeat(indent);
        let named = self.type_by_name(&field.named_type);
        let expandable = named.is_some_and(|t| {
            matches!(
                t.kind,
                GqlTypeKind::Object | GqlTypeKind::Interface | GqlTypeKind::Union
            ) && !t.fields.is_empty()
        });
        if !expandable || depth >= 3 || !visited.insert(field.named_type.clone()) {
            if expandable && depth < 3 {
                // Siklus tipe: cukup __typename agar query tetap valid.
                let _ = writeln!(out, "{pad}{} {{ __typename }}", field.name);
            } else if expandable {
                let _ = writeln!(out, "{pad}{} {{ __typename }}", field.name);
            } else {
                let _ = writeln!(out, "{pad}{}", field.name);
            }
            return;
        }
        let type_def = named.expect("expandable berarti tipe ada");
        let _ = writeln!(out, "{pad}{} {{", field.name);
        let mut wrote = false;
        for sub in &type_def.fields {
            if sub.name.starts_with("__") {
                continue;
            }
            // Builder dasar hanya mengambil subfield tanpa argumen
            // wajib, supaya query hasil generate langsung valid.
            if sub.args.iter().any(GqlArg::is_required) {
                continue;
            }
            let mut branch = visited.clone();
            self.write_field(out, sub, indent + 1, depth + 1, &mut branch);
            wrote = true;
        }
        if !wrote {
            let _ = writeln!(out, "{}__typename", "  ".repeat(indent + 1));
        }
        let _ = writeln!(out, "{pad}}}");
    }
}

/// Tampilan tipe dari node typeRef introspection: `[User!]!`.
pub fn type_ref_display(node: &Value) -> String {
    match node.get("kind").and_then(Value::as_str) {
        Some("NON_NULL") => format!(
            "{}!",
            node.get("ofType")
                .map_or_else(String::new, type_ref_display)
        ),
        Some("LIST") => format!(
            "[{}]",
            node.get("ofType")
                .map_or_else(String::new, type_ref_display)
        ),
        _ => node
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_string(),
    }
}

/// Nama tipe bernama paling dalam dari node typeRef.
pub fn type_ref_named(node: &Value) -> String {
    if let Some(name) = node.get("name").and_then(Value::as_str) {
        return name.to_string();
    }
    node.get("ofType")
        .map_or_else(|| "?".to_string(), type_ref_named)
}

fn opt_string(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn parse_arg(node: &Value) -> Option<GqlArg> {
    let name = node.get("name").and_then(Value::as_str)?.to_string();
    let type_node = node.get("type").cloned().unwrap_or(Value::Null);
    Some(GqlArg {
        name,
        type_name: type_ref_display(&type_node),
        named_type: type_ref_named(&type_node),
        default_value: opt_string(node.get("defaultValue")),
        description: opt_string(node.get("description")),
    })
}

fn parse_field(node: &Value) -> Option<GqlField> {
    let name = node.get("name").and_then(Value::as_str)?.to_string();
    let type_node = node.get("type").cloned().unwrap_or(Value::Null);
    Some(GqlField {
        name,
        type_name: type_ref_display(&type_node),
        named_type: type_ref_named(&type_node),
        args: node
            .get("args")
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |args| args.iter().filter_map(parse_arg).collect()),
        description: opt_string(node.get("description")),
        deprecated: node
            .get("isDeprecated")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

/// Parse respons introspection: menerima `{data:{__schema}}`,
/// `{__schema}`, atau objek `__schema` langsung. Error GraphQL
/// (`errors`) dilaporkan sebagai Err.
pub fn parse_introspection(value: &Value) -> Result<GqlSchema, String> {
    if let Some(errors) = value.get("errors").and_then(Value::as_array) {
        if !errors.is_empty() {
            let messages = errors
                .iter()
                .filter_map(|e| e.get("message").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("; ");
            return Err(format!("introspection ditolak server: {messages}"));
        }
    }
    let schema = value
        .pointer("/data/__schema")
        .or_else(|| value.get("__schema"))
        .unwrap_or(value);
    let types_node = schema
        .get("types")
        .and_then(Value::as_array)
        .ok_or("respons introspection tanpa __schema.types")?;
    let root_name = |key: &str| {
        schema
            .get(key)
            .and_then(|node| node.get("name"))
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let mut types = Vec::new();
    for node in types_node {
        let Some(name) = node.get("name").and_then(Value::as_str) else {
            continue;
        };
        types.push(GqlType {
            name: name.to_string(),
            kind: GqlTypeKind::from_name(
                node.get("kind").and_then(Value::as_str).unwrap_or("SCALAR"),
            ),
            description: opt_string(node.get("description")),
            fields: node
                .get("fields")
                .and_then(Value::as_array)
                .map_or_else(Vec::new, |fields| {
                    fields.iter().filter_map(parse_field).collect()
                }),
            input_fields: node
                .get("inputFields")
                .and_then(Value::as_array)
                .map_or_else(Vec::new, |fields| {
                    fields.iter().filter_map(parse_arg).collect()
                }),
            enum_values: node
                .get("enumValues")
                .and_then(Value::as_array)
                .map_or_else(Vec::new, |values| {
                    values
                        .iter()
                        .filter_map(|v| {
                            Some(GqlEnumValue {
                                name: v.get("name").and_then(Value::as_str)?.to_string(),
                                description: opt_string(v.get("description")),
                                deprecated: v
                                    .get("isDeprecated")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false),
                            })
                        })
                        .collect()
                }),
            possible_types: node
                .get("possibleTypes")
                .and_then(Value::as_array)
                .map_or_else(Vec::new, |values| {
                    values
                        .iter()
                        .filter_map(|v| v.get("name").and_then(Value::as_str).map(str::to_string))
                        .collect()
                }),
        });
    }
    Ok(GqlSchema {
        query_type: root_name("queryType"),
        mutation_type: root_name("mutationType"),
        subscription_type: root_name("subscriptionType"),
        types,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{
      "data": { "__schema": {
        "queryType": { "name": "Query" },
        "mutationType": { "name": "Mutation" },
        "subscriptionType": null,
        "types": [
          { "kind": "OBJECT", "name": "Query", "description": "Root",
            "fields": [
              { "name": "user", "description": "Satu user",
                "args": [{ "name": "id", "type": { "kind": "NON_NULL", "name": null,
                  "ofType": { "kind": "SCALAR", "name": "ID", "ofType": null } },
                  "defaultValue": null }],
                "type": { "kind": "OBJECT", "name": "User", "ofType": null },
                "isDeprecated": false },
              { "name": "users", "args": [],
                "type": { "kind": "NON_NULL", "name": null, "ofType":
                  { "kind": "LIST", "name": null, "ofType":
                    { "kind": "NON_NULL", "name": null, "ofType":
                      { "kind": "OBJECT", "name": "User", "ofType": null } } } },
                "isDeprecated": false }
            ],
            "inputFields": null, "enumValues": null, "possibleTypes": null },
          { "kind": "OBJECT", "name": "Mutation", "fields": [
              { "name": "renameUser", "args": [
                  { "name": "id", "type": { "kind": "NON_NULL", "name": null,
                    "ofType": { "kind": "SCALAR", "name": "ID", "ofType": null } },
                    "defaultValue": null },
                  { "name": "name", "type": { "kind": "NON_NULL", "name": null,
                    "ofType": { "kind": "SCALAR", "name": "String", "ofType": null } },
                    "defaultValue": null } ],
                "type": { "kind": "OBJECT", "name": "User", "ofType": null },
                "isDeprecated": false } ],
            "inputFields": null, "enumValues": null, "possibleTypes": null },
          { "kind": "OBJECT", "name": "User", "description": "Pengguna",
            "fields": [
              { "name": "id", "args": [], "type": { "kind": "NON_NULL", "name": null,
                "ofType": { "kind": "SCALAR", "name": "ID", "ofType": null } },
                "isDeprecated": false },
              { "name": "name", "args": [], "type": { "kind": "SCALAR", "name": "String", "ofType": null },
                "isDeprecated": false },
              { "name": "role", "args": [], "type": { "kind": "ENUM", "name": "Role", "ofType": null },
                "isDeprecated": false },
              { "name": "friends", "args": [], "type": { "kind": "LIST", "name": null,
                "ofType": { "kind": "OBJECT", "name": "User", "ofType": null } },
                "isDeprecated": false }
            ],
            "inputFields": null, "enumValues": null, "possibleTypes": null },
          { "kind": "ENUM", "name": "Role", "fields": null, "inputFields": null,
            "enumValues": [ { "name": "ADMIN", "isDeprecated": false },
                            { "name": "MEMBER", "isDeprecated": false } ],
            "possibleTypes": null },
          { "kind": "SCALAR", "name": "String", "fields": null, "inputFields": null,
            "enumValues": null, "possibleTypes": null },
          { "kind": "OBJECT", "name": "__Schema", "fields": [],
            "inputFields": null, "enumValues": null, "possibleTypes": null }
        ]
      } }
    }"#;

    fn schema() -> GqlSchema {
        let value: Value = serde_json::from_str(FIXTURE).expect("fixture");
        parse_introspection(&value).expect("parse")
    }

    #[test]
    fn parse_introspection_fixture() {
        let schema = schema();
        assert_eq!(schema.query_type.as_deref(), Some("Query"));
        assert_eq!(schema.mutation_type.as_deref(), Some("Mutation"));
        // Tipe __Schema tersembunyi dari daftar pengguna.
        assert!(schema.user_types().iter().all(|t| !t.is_introspection()));
        let users = &schema.root_fields(GqlOperation::Query)[1];
        assert_eq!(users.type_name, "[User!]!");
        assert_eq!(users.named_type, "User");
        let user = &schema.root_fields(GqlOperation::Query)[0];
        assert!(user.args[0].is_required());
        assert_eq!(user.args[0].type_name, "ID!");
    }

    #[test]
    fn cari_tipe_dan_docs() {
        let schema = schema();
        assert_eq!(schema.search_types("pengguna").len(), 1);
        assert_eq!(schema.search_types("role")[0].name, "Role");
        let docs = schema.type_by_name("Query").expect("query").docs_lines();
        assert!(docs.iter().any(|line| line.contains("user(id: ID!): User")));
        assert!(docs.iter().any(|line| line.contains("users: [User!]!")));
    }

    #[test]
    fn builder_menghasilkan_query_valid_tanpa_siklus() {
        let schema = schema();
        let query = schema.build_query(GqlOperation::Query, &["users".to_string()]);
        assert!(query.starts_with("query {"));
        assert!(query.contains("users {"));
        assert!(query.contains("id"));
        assert!(query.contains("role"));
        // friends: [User] adalah siklus -> __typename, bukan rekursi.
        assert!(query.contains("friends { __typename }"));
        let mutation = schema.build_query(GqlOperation::Mutation, &["renameUser".to_string()]);
        assert!(mutation.starts_with("mutation {"));
        assert!(mutation.contains("# argumen wajib: id: ID!, name: String!"));
    }

    #[test]
    fn error_introspection_dilaporkan() {
        let value = serde_json::json!({ "errors": [{ "message": "introspection dimatikan" }] });
        let err = parse_introspection(&value).expect_err("harus error");
        assert!(err.contains("introspection dimatikan"));
    }
}
