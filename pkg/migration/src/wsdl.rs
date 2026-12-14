//! Import WSDL (SOAP): tiap operasi binding menjadi request POST
//! dengan body `RequestBody::Soap` (envelope + `SOAPAction`), URL
//! dari `soap:address`, dan skeleton body dari element schema
//! pesan input. Parser XML kecil sendiri (pohon elemen + atribut)
//! cukup untuk WSDL dan menghindari dependensi XML baru.

use std::collections::BTreeMap;

use domain::models::{soap_envelope, ApiRequest, Collection, Header, Method, RequestBody};

use crate::ImportedCollection;

#[derive(Debug, Default)]
struct Element {
    name: String,
    attributes: BTreeMap<String, String>,
    children: Vec<Element>,
}

impl Element {
    fn attr(&self, name: &str) -> &str {
        self.attributes.get(name).map_or("", String::as_str)
    }

    fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.children.iter().filter(move |child| child.name == name)
    }

    fn find_all<'a>(&'a self, name: &'a str, out: &mut Vec<&'a Element>) {
        for child in &self.children {
            if child.name == name {
                out.push(child);
            }
            child.find_all(name, out);
        }
    }
}

fn local_name(raw: &str) -> &str {
    raw.rsplit(':').next().unwrap_or(raw)
}

fn parse_attributes(text: &str, attributes: &mut BTreeMap<String, String>) {
    let bytes: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_whitespace() {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_whitespace() && bytes[i] != '=' {
            i += 1;
        }
        if start == i {
            break;
        }
        let name: String = bytes[start..i].iter().collect();
        while i < bytes.len() && bytes[i].is_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < bytes.len() && bytes[i] == '=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == '"' || bytes[i] == '\'') {
                let quote = bytes[i];
                i += 1;
                let value_start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                value = bytes[value_start..i].iter().collect();
                i += 1;
            }
        }
        attributes.insert(local_name(&name).to_string(), value);
    }
}

/// Pohon XML sederhana: abaikan teks, komentar, PI, doctype.
fn parse_xml(text: &str) -> Element {
    let mut stack: Vec<Element> = vec![Element {
        name: "#root".to_string(),
        ..Element::default()
    }];
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        if let Some(stripped) = rest.strip_prefix("<!--") {
            match stripped.find("-->") {
                Some(end) => rest = &stripped[end + 3..],
                None => break,
            }
            continue;
        }
        if rest.starts_with("<?") || rest.starts_with("<!") {
            match rest.find('>') {
                Some(end) => rest = &rest[end + 1..],
                None => break,
            }
            continue;
        }
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            let name = local_name(name.trim()).to_string();
            if stack.len() > 1 {
                let element = stack.pop().unwrap_or_default();
                if element.name == name {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(element);
                    }
                } else {
                    // Tag tidak seimbang: pasang apa adanya.
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(element);
                    }
                }
            }
            continue;
        }
        let self_closing = tag.trim_end().ends_with('/');
        let tag = tag.trim_end().trim_end_matches('/');
        let mut parts = tag.splitn(2, char::is_whitespace);
        let raw_name = parts.next().unwrap_or_default();
        let mut element = Element {
            name: local_name(raw_name).to_string(),
            ..Element::default()
        };
        if let Some(attrs) = parts.next() {
            parse_attributes(attrs, &mut element.attributes);
        }
        if self_closing {
            if let Some(parent) = stack.last_mut() {
                parent.children.push(element);
            }
        } else {
            stack.push(element);
        }
    }
    while stack.len() > 1 {
        let element = stack.pop().unwrap_or_default();
        if let Some(parent) = stack.last_mut() {
            parent.children.push(element);
        }
    }
    stack.pop().unwrap_or_default()
}

/// Skeleton XML untuk element schema: anak-anak sequence menjadi
/// elemen kosong berisi nilai contoh tipe sederhana.
fn element_skeleton(
    name: &str,
    namespace: &str,
    elements: &BTreeMap<String, Vec<(String, String)>>,
    depth: usize,
) -> String {
    let prefix = if namespace.is_empty() {
        String::new()
    } else {
        format!(" xmlns=\"{namespace}\"")
    };
    let children = elements.get(name).cloned().unwrap_or_default();
    if children.is_empty() || depth > 4 {
        return format!("<{name}{prefix}/>");
    }
    let indent = "  ".repeat(depth + 2);
    let inner: Vec<String> = children
        .iter()
        .map(|(child, kind)| {
            if elements.get(child).is_some_and(|nested| !nested.is_empty()) && depth < 4 {
                format!(
                    "{indent}{}",
                    element_skeleton(child, "", elements, depth + 1)
                )
            } else {
                let value = if kind.contains("int") || kind.contains("decimal") {
                    "0"
                } else if kind.contains("boolean") {
                    "true"
                } else {
                    "string"
                };
                format!("{indent}<{child}>{value}</{child}>")
            }
        })
        .collect();
    format!(
        "<{name}{prefix}>\n{}\n{}</{name}>",
        inner.join("\n"),
        "  ".repeat(depth + 1)
    )
}

/// Import dokumen WSDL 1.1 menjadi collection request SOAP.
#[allow(clippy::too_many_lines)]
pub fn import_wsdl(text_input: &str) -> Result<ImportedCollection, String> {
    let root = parse_xml(text_input);
    let definitions = root
        .children_named("definitions")
        .next()
        .ok_or("bukan dokumen WSDL (definitions tidak ada)")?;
    let namespace = definitions.attr("targetNamespace").to_string();

    // Element schema: nama -> anak (nama, tipe).
    let mut schema_elements: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut all_elements = Vec::new();
    definitions.find_all("element", &mut all_elements);
    for element in &all_elements {
        let name = element.attr("name").to_string();
        if name.is_empty() {
            continue;
        }
        let mut children = Vec::new();
        let mut nested = Vec::new();
        element.find_all("element", &mut nested);
        for child in nested {
            let child_name = child.attr("name");
            if !child_name.is_empty() && child_name != name {
                children.push((
                    child_name.to_string(),
                    local_name(child.attr("type")).to_string(),
                ));
            }
        }
        schema_elements.entry(name).or_insert(children);
    }

    // Pesan input per operasi portType: operasi -> element pesan.
    let mut message_elements: BTreeMap<String, String> = BTreeMap::new();
    for message in definitions.children_named("message") {
        if let Some(part) = message.children_named("part").next() {
            let element = local_name(part.attr("element")).to_string();
            if !element.is_empty() {
                message_elements.insert(message.attr("name").to_string(), element);
            }
        }
    }
    let mut operation_elements: BTreeMap<String, String> = BTreeMap::new();
    for port_type in definitions.children_named("portType") {
        for operation in port_type.children_named("operation") {
            if let Some(input) = operation.children_named("input").next() {
                let message = local_name(input.attr("message")).to_string();
                if let Some(element) = message_elements.get(&message) {
                    operation_elements.insert(operation.attr("name").to_string(), element.clone());
                }
            }
        }
    }

    // Alamat layanan + nama service.
    let mut address = String::new();
    let mut service_name = String::new();
    for service in definitions.children_named("service") {
        service_name = service.attr("name").to_string();
        let mut addresses = Vec::new();
        service.find_all("address", &mut addresses);
        if let Some(first) = addresses.first() {
            address = first.attr("location").to_string();
        }
    }
    if address.is_empty() {
        address = "{{baseUrl}}/soap".to_string();
    }

    // Operasi binding + soapAction.
    let mut requests = Vec::new();
    for binding in definitions.children_named("binding") {
        for operation in binding.children_named("operation") {
            let name = operation.attr("name").to_string();
            if name.is_empty() {
                continue;
            }
            let action = operation
                .children_named("operation")
                .next()
                .map_or_default(|soap_operation| soap_operation.attr("soapAction").to_string());
            let element_name = operation_elements
                .get(&name)
                .cloned()
                .unwrap_or_else(|| name.clone());
            let inner = element_skeleton(&element_name, &namespace, &schema_elements, 0);
            let mut request = ApiRequest::new(name, Method::Post, address.clone());
            request
                .headers
                .push(Header::new("Content-Type", "text/xml"));
            request.body = RequestBody::Soap {
                action,
                envelope: soap_envelope(&format!("    {inner}")),
            };
            requests.push(request);
        }
    }
    if requests.is_empty() {
        return Err("tidak ada operasi SOAP di WSDL ini".to_string());
    }
    let collection_name = if service_name.is_empty() {
        let name = definitions.attr("name");
        if name.is_empty() {
            "Import WSDL".to_string()
        } else {
            name.to_string()
        }
    } else {
        service_name
    };
    Ok(ImportedCollection {
        collection: Collection {
            name: collection_name,
            requests,
            ..Collection::default()
        },
        environments: Vec::new(),
        format: crate::ImportFormat::Wsdl,
        warnings: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WSDL: &str = r#"<?xml version="1.0"?>
<wsdl:definitions name="Kalkulator" targetNamespace="urn:kalkulator"
    xmlns:wsdl="http://schemas.xmlsoap.org/wsdl/"
    xmlns:soap="http://schemas.xmlsoap.org/wsdl/soap/"
    xmlns:tns="urn:kalkulator"
    xmlns:xsd="http://www.w3.org/2001/XMLSchema">
  <wsdl:types>
    <xsd:schema targetNamespace="urn:kalkulator">
      <xsd:element name="Tambah">
        <xsd:complexType><xsd:sequence>
          <xsd:element name="a" type="xsd:int"/>
          <xsd:element name="b" type="xsd:int"/>
        </xsd:sequence></xsd:complexType>
      </xsd:element>
    </xsd:schema>
  </wsdl:types>
  <wsdl:message name="TambahInput">
    <wsdl:part name="parameters" element="tns:Tambah"/>
  </wsdl:message>
  <wsdl:portType name="KalkulatorPort">
    <wsdl:operation name="Tambah">
      <wsdl:input message="tns:TambahInput"/>
    </wsdl:operation>
  </wsdl:portType>
  <wsdl:binding name="KalkulatorBinding" type="tns:KalkulatorPort">
    <soap:binding style="document" transport="http://schemas.xmlsoap.org/soap/http"/>
    <wsdl:operation name="Tambah">
      <soap:operation soapAction="urn:kalkulator/Tambah"/>
    </wsdl:operation>
  </wsdl:binding>
  <wsdl:service name="KalkulatorService">
    <wsdl:port name="KalkulatorPort" binding="tns:KalkulatorBinding">
      <soap:address location="https://contoh.id/kalkulator"/>
    </wsdl:port>
  </wsdl:service>
</wsdl:definitions>"#;

    #[test]
    fn import_wsdl_soap() {
        let imported = import_wsdl(WSDL).expect("import wsdl");
        assert_eq!(imported.collection.name, "KalkulatorService");
        assert_eq!(imported.collection.requests.len(), 1);
        let request = &imported.collection.requests[0];
        assert_eq!(request.name, "Tambah");
        assert_eq!(request.url, "https://contoh.id/kalkulator");
        match &request.body {
            RequestBody::Soap { action, envelope } => {
                assert_eq!(action, "urn:kalkulator/Tambah");
                assert!(
                    envelope.contains("<Tambah xmlns=\"urn:kalkulator\">"),
                    "{envelope}"
                );
                assert!(envelope.contains("<a>0</a>"), "{envelope}");
            }
            other => panic!("body salah: {other:?}"),
        }
    }
}
