//! Export/import collection sebagai ZIP: berisi
//! `opencollection.yaml` + `<slug>.nyawit.yaml` + README
//! singkat. Writer ZIP stored/deflate dan reader
//! stored/deflate ditulis sendiri (flate2 hanya untuk
//! kompres/dekompres DEFLATE) agar tidak menarik crate zip.

use std::io::{Read, Write};

use domain::models::Collection;

use crate::opencollection::{export_opencollection, import_opencollection};
use crate::yaml::{collection_from_yaml, collection_to_yaml};
use crate::ImportedCollection;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn slug(name: &str) -> String {
    let slug: String = name
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        "collection".to_string()
    } else {
        slug
    }
}

/// Tulis arsip ZIP dari pasangan (nama file, isi).
pub fn write_zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in files {
        let crc = crc32(data);
        let offset = out.len() as u32;
        // Kompres deflate bila lebih kecil.
        let mut encoder =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        let compressed = encoder
            .write_all(data)
            .and_then(|()| encoder.finish())
            .unwrap_or_default();
        let (method, payload): (u16, &[u8]) = if compressed.len() < data.len() {
            (8, &compressed)
        } else {
            (0, data)
        };
        // Local file header.
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0x21u16.to_le_bytes()); // date 1980-01-01
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(payload);
        // Central directory entry.
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x21u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes([
        *bytes.get(offset)?,
        *bytes.get(offset + 1)?,
    ]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *bytes.get(offset)?,
        *bytes.get(offset + 1)?,
        *bytes.get(offset + 2)?,
        *bytes.get(offset + 3)?,
    ]))
}

/// Baca arsip ZIP (stored + deflate) menjadi (nama, isi).
/// Nama path traversal (`../`) ditolak.
pub fn read_zip(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    if bytes.len() < 22 || read_u32(bytes, 0) != Some(0x0403_4b50) {
        return Err("bukan file ZIP".to_string());
    }
    // Cari End Of Central Directory dari belakang.
    let mut eocd = None;
    for start in (0..=bytes.len().saturating_sub(22)).rev() {
        if read_u32(bytes, start) == Some(0x0605_4b50) {
            eocd = Some(start);
            break;
        }
    }
    let eocd = eocd.ok_or("ZIP rusak: end of central directory tidak ada")?;
    let count = read_u16(bytes, eocd + 10).unwrap_or(0) as usize;
    let mut offset = read_u32(bytes, eocd + 16).unwrap_or(0) as usize;
    let mut files = Vec::new();
    for _ in 0..count {
        if read_u32(bytes, offset) != Some(0x0201_4b50) {
            return Err("ZIP rusak: central directory tidak valid".to_string());
        }
        let method = read_u16(bytes, offset + 10).unwrap_or(0);
        let compressed_size = read_u32(bytes, offset + 20).unwrap_or(0) as usize;
        let name_len = read_u16(bytes, offset + 28).unwrap_or(0) as usize;
        let extra_len = read_u16(bytes, offset + 30).unwrap_or(0) as usize;
        let comment_len = read_u16(bytes, offset + 32).unwrap_or(0) as usize;
        let local_offset = read_u32(bytes, offset + 42).unwrap_or(0) as usize;
        let name = String::from_utf8_lossy(
            bytes
                .get(offset + 46..offset + 46 + name_len)
                .ok_or("ZIP rusak: nama file terpotong")?,
        )
        .into_owned();
        if name.contains("..") || name.starts_with('/') || name.starts_with('\\') {
            return Err(format!("ZIP ditolak: path tidak aman {name}"));
        }
        // Local header untuk menemukan awal data.
        if read_u32(bytes, local_offset) != Some(0x0403_4b50) {
            return Err("ZIP rusak: local header tidak valid".to_string());
        }
        let local_name_len = read_u16(bytes, local_offset + 26).unwrap_or(0) as usize;
        let local_extra_len = read_u16(bytes, local_offset + 28).unwrap_or(0) as usize;
        let data_start = local_offset + 30 + local_name_len + local_extra_len;
        let payload = bytes
            .get(data_start..data_start + compressed_size)
            .ok_or("ZIP rusak: data terpotong")?;
        let data = match method {
            0 => payload.to_vec(),
            8 => {
                let mut decoder = flate2::read::DeflateDecoder::new(payload);
                let mut data = Vec::new();
                decoder
                    .read_to_end(&mut data)
                    .map_err(|e| format!("ZIP deflate gagal: {e}"))?;
                data
            }
            other => return Err(format!("metode kompresi ZIP {other} tidak didukung")),
        };
        if !name.ends_with('/') {
            files.push((name, data));
        }
        offset += 46 + name_len + extra_len + comment_len;
    }
    Ok(files)
}

/// Export collection sebagai ZIP (`OpenCollection` + YAML kita).
pub fn export_collection_zip(collection: &Collection) -> Result<Vec<u8>, String> {
    let files = vec![
        (
            "opencollection.yaml".to_string(),
            export_opencollection(collection)?.into_bytes(),
        ),
        (
            format!("{}.nyawit.yaml", slug(&collection.name)),
            collection_to_yaml(collection)?.into_bytes(),
        ),
        (
            "README.md".to_string(),
            format!(
                "# {}\n\nExport Nyawit API: `opencollection.yaml` (OpenCollection) \
                 dan `{}.nyawit.yaml` (format Nyawit). Import kembali lewat \
                 GUI/CLI `import <file>.zip`.\n",
                collection.name,
                slug(&collection.name)
            )
            .into_bytes(),
        ),
    ];
    Ok(write_zip(&files))
}

/// Import collection dari ZIP: utamakan YAML kita, lalu
/// `OpenCollection`, lalu file YAML/JSON pertama yang dikenal.
pub fn import_collection_zip(bytes: &[u8]) -> Result<ImportedCollection, String> {
    let files = read_zip(bytes)?;
    let find = |predicate: &dyn Fn(&str) -> bool| {
        files
            .iter()
            .find(|(name, _)| predicate(name))
            .map(|(_, data)| String::from_utf8_lossy(data).into_owned())
    };
    if let Some(text) = find(&|name| name.ends_with(".nyawit.yaml")) {
        if let Ok(collection) = collection_from_yaml(&text) {
            return Ok(ImportedCollection {
                collection,
                environments: Vec::new(),
                format: crate::ImportFormat::Zip,
                warnings: Vec::new(),
            });
        }
    }
    if let Some(text) = find(&|name| name.ends_with("opencollection.yaml")) {
        let mut imported = import_opencollection(&text)?;
        imported.format = crate::ImportFormat::Zip;
        return Ok(imported);
    }
    for (name, data) in &files {
        let extension = std::path::Path::new(name)
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if matches!(extension.as_str(), "yaml" | "yml" | "json") {
            let text = String::from_utf8_lossy(data).into_owned();
            if let Ok(mut imported) = crate::import_text(&text, Some(name)) {
                imported.format = crate::ImportFormat::Zip;
                return Ok(imported);
            }
        }
    }
    Err("ZIP tidak berisi collection yang dikenal".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::models::{ApiRequest, Method};

    #[test]
    fn roundtrip_zip_collection() {
        let collection = Collection {
            name: "Toko Saya".to_string(),
            requests: vec![ApiRequest::new("daftar", Method::Get, "{{baseUrl}}/produk")],
            ..Collection::default()
        };
        let bytes = export_collection_zip(&collection).expect("export zip");
        assert_eq!(&bytes[..2], b"PK");
        let files = read_zip(&bytes).expect("read zip");
        assert_eq!(files.len(), 3);
        let imported = import_collection_zip(&bytes).expect("import zip");
        assert_eq!(imported.collection.name, "Toko Saya");
        assert_eq!(imported.collection.requests.len(), 1);
    }
}
