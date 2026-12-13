//! `NTLMv2` murni (MS-NLMP): pesan Type 1 / Type 3 dan parse Type 2.
//!
//! Core menjalankan handshake-nya di atas HTTP (401 -> Type 1 ->
//! Type 2 challenge -> Type 3) pada koneksi yang sama. Di sini hanya
//! byte-level: MD4 (untuk NT hash, tidak ada crate md4 yang dipakai),
//! HMAC-MD5 untuk NTOWFv2/NTProofStr, dan struktur pesan NTLMSSP.
//! `NTLMv1` (DES) sengaja tidak didukung: server modern menerima v2.

use crate::auth::{base64_decode, base64_encode, hmac_md5};

const SIGNATURE: &[u8; 8] = b"NTLMSSP\0";

// Flag negosiasi yang kita minta: Unicode, request target, NTLM,
// always sign, target info, extended session security, version.
const FLAGS_TYPE1: u32 =
    0x0000_0001 | 0x0000_0004 | 0x0000_0200 | 0x0000_8000 | 0x0080_0000 | 0x0008_0000 | 0x0200_0000;

fn utf16le(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn write_security_buffer(out: &mut Vec<u8>, len: usize, offset: usize) {
    out.extend_from_slice(&u16::try_from(len).unwrap_or(u16::MAX).to_le_bytes());
    out.extend_from_slice(&u16::try_from(len).unwrap_or(u16::MAX).to_le_bytes());
    out.extend_from_slice(&u32::try_from(offset).unwrap_or(u32::MAX).to_le_bytes());
}

/// Pesan NEGOTIATE (Type 1), base64 untuk header `Authorization: NTLM ...`.
#[must_use]
pub fn type1_message(domain: &str) -> String {
    let domain_bytes = utf16le(domain);
    let header_len = 40;
    let mut out = Vec::new();
    out.extend_from_slice(SIGNATURE);
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&FLAGS_TYPE1.to_le_bytes());
    write_security_buffer(&mut out, domain_bytes.len(), header_len);
    write_security_buffer(&mut out, 0, header_len + domain_bytes.len());
    out.extend_from_slice(&[10, 0, 0, 0, 0, 0, 0, 15]); // versi OS 10.0 build 0
    out.extend_from_slice(&domain_bytes);
    base64_encode(&out)
}

/// Challenge dari pesan CHALLENGE (Type 2) server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type2Challenge {
    pub server_challenge: [u8; 8],
    pub target_info: Vec<u8>,
    pub flags: u32,
}

/// Parse nilai base64 sesudah `NTLM ` / `Negotiate ` di
/// `WWW-Authenticate`.
pub fn parse_type2(base64: &str) -> Option<Type2Challenge> {
    let bytes = base64_decode(base64.trim())?;
    if bytes.len() < 48 || &bytes[..8] != SIGNATURE {
        return None;
    }
    if u32::from_le_bytes(bytes[8..12].try_into().ok()?) != 2 {
        return None;
    }
    let flags = u32::from_le_bytes(bytes[20..24].try_into().ok()?);
    let mut server_challenge = [0u8; 8];
    server_challenge.copy_from_slice(&bytes[24..32]);
    let target_info = read_security_buffer(&bytes, 40).unwrap_or_default();
    Some(Type2Challenge {
        server_challenge,
        target_info,
        flags,
    })
}

fn read_security_buffer(bytes: &[u8], at: usize) -> Option<Vec<u8>> {
    let len = usize::from(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let offset = usize::try_from(u32::from_le_bytes(
        bytes.get(at + 4..at + 8)?.try_into().ok()?,
    ))
    .ok()?;
    bytes.get(offset..offset + len).map(<[u8]>::to_vec)
}

/// NT hash: MD4 dari password UTF-16LE.
#[must_use]
pub fn nt_hash(password: &str) -> [u8; 16] {
    md4(&utf16le(password))
}

/// `NTOWFv2`: HMAC-MD5(NT hash, UTF16LE(UPPER(user) + domain)).
#[must_use]
pub fn ntowf_v2(username: &str, password: &str, domain: &str) -> [u8; 16] {
    let identity = format!("{}{}", username.to_uppercase(), domain);
    hmac_md5(&nt_hash(password), &utf16le(&identity))
}

/// Blob `NTLMv2` client challenge (timestamp FILETIME dari pemanggil).
fn client_blob(timestamp_filetime: u64, client_challenge: [u8; 8], target_info: &[u8]) -> Vec<u8> {
    let mut blob = Vec::with_capacity(28 + target_info.len() + 4);
    blob.extend_from_slice(&[1, 1, 0, 0]); // RespType, HiRespType, Reserved1
    blob.extend_from_slice(&[0, 0, 0, 0]); // Reserved2
    blob.extend_from_slice(&timestamp_filetime.to_le_bytes());
    blob.extend_from_slice(&client_challenge);
    blob.extend_from_slice(&[0, 0, 0, 0]); // Reserved3
    blob.extend_from_slice(target_info);
    blob.extend_from_slice(&[0, 0, 0, 0]); // Reserved4
    blob
}

/// `NTProofStr` = HMAC-MD5(NTOWFv2, server challenge || blob).
#[must_use]
pub fn nt_proof(
    username: &str,
    password: &str,
    domain: &str,
    challenge: &Type2Challenge,
    timestamp_filetime: u64,
    client_challenge: [u8; 8],
) -> ([u8; 16], Vec<u8>) {
    let blob = client_blob(timestamp_filetime, client_challenge, &challenge.target_info);
    let mut data = challenge.server_challenge.to_vec();
    data.extend_from_slice(&blob);
    (hmac_md5(&ntowf_v2(username, password, domain), &data), blob)
}

/// Pesan AUTHENTICATE (Type 3) `NTLMv2`, base64. LM response diisi
/// varian v2 (HMAC-MD5 atas server+client challenge) seperti klien
/// Windows modern.
#[must_use]
pub fn type3_message(
    username: &str,
    password: &str,
    domain: &str,
    challenge: &Type2Challenge,
    timestamp_filetime: u64,
    client_challenge: [u8; 8],
) -> String {
    let (proof, blob) = nt_proof(
        username,
        password,
        domain,
        challenge,
        timestamp_filetime,
        client_challenge,
    );
    let mut nt_response = proof.to_vec();
    nt_response.extend_from_slice(&blob);

    let mut lm_data = challenge.server_challenge.to_vec();
    lm_data.extend_from_slice(&client_challenge);
    let mut lm_response = hmac_md5(&ntowf_v2(username, password, domain), &lm_data).to_vec();
    lm_response.extend_from_slice(&client_challenge);

    let domain_bytes = utf16le(domain);
    let user_bytes = utf16le(username);
    let header_len = 88;
    let mut offset = header_len;
    let mut payload = Vec::new();
    let mut buffers = Vec::new();
    for field in [
        &lm_response,
        &nt_response,
        &domain_bytes,
        &user_bytes,
        &Vec::new(), // workstation kosong
        &Vec::new(), // encrypted random session key kosong
    ] {
        buffers.push((field.len(), offset));
        offset += field.len();
        payload.extend_from_slice(field);
    }

    let mut out = Vec::new();
    out.extend_from_slice(SIGNATURE);
    out.extend_from_slice(&3u32.to_le_bytes());
    for (len, field_offset) in buffers {
        write_security_buffer(&mut out, len, field_offset);
    }
    out.extend_from_slice(&FLAGS_TYPE1.to_le_bytes());
    out.extend_from_slice(&[10, 0, 0, 0, 0, 0, 0, 15]);
    out.extend_from_slice(&[0u8; 16]); // MIC kosong (tanpa channel binding)
    out.extend_from_slice(&payload);
    base64_encode(&out)
}

/// MD4 (RFC 1320) murni; hanya untuk NT hash.
#[must_use]
pub fn md4(input: &[u8]) -> [u8; 16] {
    let mut state: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    let mut message = input.to_vec();
    let bit_len = u64::try_from(input.len()).unwrap_or(0) * 8;
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_le_bytes());

    for block in message.as_chunks::<64>().0 {
        let mut words = [0u32; 16];
        for (index, word) in words.iter_mut().enumerate() {
            *word =
                u32::from_le_bytes(block[index * 4..index * 4 + 4].try_into().unwrap_or([0; 4]));
        }
        let [mut reg_a, mut reg_b, mut reg_c, mut reg_d] = state;
        // Ronde 1: F, geser 3/7/11/19.
        for (i, shift) in [3u32, 7, 11, 19].iter().cycle().take(16).enumerate() {
            let func_f = (reg_b & reg_c) | (!reg_b & reg_d);
            reg_a = reg_a
                .wrapping_add(func_f)
                .wrapping_add(words[i])
                .rotate_left(*shift);
            (reg_a, reg_b, reg_c, reg_d) = (reg_d, reg_a, reg_b, reg_c);
        }
        // Ronde 2: G, urutan kata kolom, geser 3/5/9/13, konstanta.
        for (i, shift) in [3u32, 5, 9, 13].iter().cycle().take(16).enumerate() {
            let index = (i % 4) * 4 + i / 4;
            let func_g = (reg_b & reg_c) | (reg_b & reg_d) | (reg_c & reg_d);
            reg_a = reg_a
                .wrapping_add(func_g)
                .wrapping_add(words[index])
                .wrapping_add(0x5a82_7999)
                .rotate_left(*shift);
            (reg_a, reg_b, reg_c, reg_d) = (reg_d, reg_a, reg_b, reg_c);
        }
        // Ronde 3: H, urutan kata khusus, geser 3/9/11/15, konstanta.
        let order = [0usize, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15];
        for (i, shift) in [3u32, 9, 11, 15].iter().cycle().take(16).enumerate() {
            let func_h = reg_b ^ reg_c ^ reg_d;
            reg_a = reg_a
                .wrapping_add(func_h)
                .wrapping_add(words[order[i]])
                .wrapping_add(0x6ed9_eba1)
                .rotate_left(*shift);
            (reg_a, reg_b, reg_c, reg_d) = (reg_d, reg_a, reg_b, reg_c);
        }
        state[0] = state[0].wrapping_add(reg_a);
        state[1] = state[1].wrapping_add(reg_b);
        state[2] = state[2].wrapping_add(reg_c);
        state[3] = state[3].wrapping_add(reg_d);
    }
    let mut out = [0u8; 16];
    for (index, word) in state.iter().enumerate() {
        out[index * 4..index * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::hex_encode;

    #[test]
    fn md4_vektor_rfc1320() {
        assert_eq!(hex_encode(&md4(b"")), "31d6cfe0d16ae931b73c59d7e0c089c0");
        assert_eq!(hex_encode(&md4(b"abc")), "a448017aaf21d8525fc10ae87aa6729d");
        assert_eq!(
            hex_encode(&md4(b"abcdefghijklmnopqrstuvwxyz")),
            "d79e1c308aa5bbcdeea8ed63df412da9"
        );
    }

    #[test]
    fn nt_hash_dan_ntowfv2_vektor_ms_nlmp() {
        // Contoh MS-NLMP: User / Domain / Password.
        assert_eq!(
            hex_encode(&nt_hash("Password")),
            "a4f49c406510bdcab6824ee7c30fd852"
        );
        assert_eq!(
            hex_encode(&ntowf_v2("User", "Password", "Domain")),
            "0c868a403bfd7a93a3001ef22ef02e3f"
        );
    }

    #[test]
    fn nt_proof_vektor_silang() {
        // Server challenge + target info contoh MS-NLMP, timestamp 0,
        // client challenge 0xaa..; nilai NTProofStr diverifikasi silang
        // dengan implementasi HMAC-MD5 Python.
        let target_info = crate::auth::hex_decode(
            "02000c0044006f006d00610069006e0001000c00530065007200760065007200\
             0400140064006f006d00610069006e002e0063006f006d000300220073006500\
             72007600650072002e0064006f006d00610069006e002e0063006f006d00\
             00000000",
        )
        .expect("hex");
        let challenge = Type2Challenge {
            server_challenge: [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef],
            target_info,
            flags: 0,
        };
        let (proof, _blob) = nt_proof("User", "Password", "Domain", &challenge, 0, [0xaa; 8]);
        assert_eq!(hex_encode(&proof), "9f7b422d9b447198df80bd8434fb2af7");
    }

    #[test]
    fn type1_dan_type3_terbentuk_dan_type2_terparse() {
        let type1 = base64_decode(&type1_message("Domain")).expect("b64");
        assert_eq!(&type1[..8], SIGNATURE);
        assert_eq!(u32::from_le_bytes(type1[8..12].try_into().unwrap()), 1);

        // Susun Type 2 sintetis lalu parse kembali.
        let mut type2 = Vec::new();
        type2.extend_from_slice(SIGNATURE);
        type2.extend_from_slice(&2u32.to_le_bytes());
        write_security_buffer(&mut type2, 0, 48);
        type2.extend_from_slice(&FLAGS_TYPE1.to_le_bytes());
        type2.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        type2.extend_from_slice(&[0u8; 8]);
        write_security_buffer(&mut type2, 4, 56);
        type2.extend_from_slice(&[10, 0, 0, 0, 0, 0, 0, 15]);
        type2.extend_from_slice(&[2, 0, 0, 0]);
        let parsed = parse_type2(&base64_encode(&type2)).expect("type2");
        assert_eq!(parsed.server_challenge, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(parsed.target_info, vec![2, 0, 0, 0]);

        let type3 = base64_decode(&type3_message(
            "User", "Password", "Domain", &parsed, 0, [0xaa; 8],
        ))
        .expect("b64");
        assert_eq!(u32::from_le_bytes(type3[8..12].try_into().unwrap()), 3);
        // NT response (buffer kedua) = proof 16 + blob.
        let nt = read_security_buffer(&type3, 20).expect("nt response");
        assert!(nt.len() > 16);
    }
}
