//! Evaluator PAC (Proxy Auto-Config) subset dasar (putaran poles A).
//!
//! PAC asli adalah JavaScript `FindProxyForURL(url, host)` yang
//! mengembalikan string seperti `"PROXY proxy:8080; DIRECT"` atau
//! `"SOCKS5 host:1080"`. Di sini kita TIDAK menjalankan JS bebas:
//! parser kecil mengevaluasi pola yang paling umum di PAC korporat:
//!
//! - `return "PROXY h:p; DIRECT";` / `SOCKS`/`SOCKS5`/`HTTPS`/`DIRECT`
//! - `if (cond) return "..."; else if (cond) return "..."; else ...`
//! - kondisi: `shExpMatch(host, "*.internal")`, `dnsDomainIs(host,
//!   ".corp")`, `isPlainHostName(host)`, `host == "x"`, `host != "x"`,
//!   `url.indexOf("...") != -1` / `== -1`, `isInNet(host, "10.0.0.0",
//!   "255.0.0.0")` (hanya bila host literal IP), gabungan `&&`/`||`/`!`
//!   dan tanda kurung.
//!
//! Kondisi yang tidak dikenal dievaluasi `false` (jatuh ke return
//! berikutnya) — perilaku aman: PAC rumit tidak membuat request
//! gagal, paling jauh memilih DIRECT dari fallback-nya sendiri.

/// Satu keputusan proxy hasil evaluasi PAC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyDecision {
    /// Tanpa proxy.
    Direct,
    /// Proxy dengan URL siap pakai (`http://h:p`, `socks5://h:p`,
    /// `https://h:p`).
    Proxy(String),
}

/// Parse string hasil PAC (`"PROXY a:1; SOCKS5 b:2; DIRECT"`)
/// menjadi daftar keputusan berurutan (fallback berurutan).
pub fn parse_pac_result(text: &str) -> Vec<ProxyDecision> {
    let mut out = Vec::new();
    for part in text.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let mut words = part.split_whitespace();
        let Some(kind) = words.next() else { continue };
        let target = words.next().unwrap_or_default();
        match kind.to_ascii_uppercase().as_str() {
            "DIRECT" => out.push(ProxyDecision::Direct),
            "PROXY" | "HTTP" if !target.is_empty() => {
                out.push(ProxyDecision::Proxy(format!("http://{target}")));
            }
            "HTTPS" if !target.is_empty() => {
                out.push(ProxyDecision::Proxy(format!("https://{target}")));
            }
            "SOCKS" | "SOCKS5" if !target.is_empty() => {
                out.push(ProxyDecision::Proxy(format!("socks5://{target}")));
            }
            "SOCKS4" if !target.is_empty() => {
                out.push(ProxyDecision::Proxy(format!("socks4://{target}")));
            }
            _ => {}
        }
    }
    if out.is_empty() {
        out.push(ProxyDecision::Direct);
    }
    out
}

/// Evaluasi isi file PAC untuk satu URL/host; mengembalikan
/// keputusan pertama dari string return yang terpilih.
pub fn evaluate_pac(pac_source: &str, url: &str, host: &str) -> ProxyDecision {
    let cleaned = strip_comments(pac_source);
    let body = function_body(&cleaned).unwrap_or(cleaned.as_str());
    for (condition, result) in return_branches(body) {
        let taken = match &condition {
            None => true,
            Some(cond) => eval_condition(cond, url, host),
        };
        if taken {
            return parse_pac_result(&result)
                .into_iter()
                .next()
                .unwrap_or(ProxyDecision::Direct);
        }
    }
    ProxyDecision::Direct
}

fn strip_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let bytes = source.as_bytes();
    let mut i = 0;
    let mut in_string: Option<u8> = None;
    while i < bytes.len() {
        let byte = bytes[i];
        if let Some(quote) = in_string {
            out.push(byte as char);
            if byte == b'\\' && i + 1 < bytes.len() {
                out.push(bytes[i + 1] as char);
                i += 2;
                continue;
            }
            if byte == quote {
                in_string = None;
            }
            i += 1;
            continue;
        }
        match byte {
            b'"' | b'\'' => {
                in_string = Some(byte);
                out.push(byte as char);
                i += 1;
            }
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
                out.push(' ');
            }
            _ => {
                // Byte non-ASCII diteruskan apa adanya lewat char
                // dari potongan str agar UTF-8 tidak rusak.
                let rest = &source[i..];
                let ch = rest.chars().next().unwrap_or(' ');
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

/// Badan `FindProxyForURL(...) { ... }` (kurung seimbang).
fn function_body(source: &str) -> Option<&str> {
    let start = source.find("FindProxyForURL")?;
    let open = source[start..].find('{')? + start;
    let mut depth = 0usize;
    let mut in_string: Option<char> = None;
    for (offset, ch) in source[open..].char_indices() {
        match in_string {
            Some(quote) => {
                if ch == quote {
                    in_string = None;
                }
            }
            None => match ch {
                '"' | '\'' => in_string = Some(ch),
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(&source[open + 1..open + offset]);
                    }
                }
                _ => {}
            },
        }
    }
    None
}

/// Daftar `(kondisi, string return)` berurutan kemunculan. Kondisi
/// `None` = return tanpa syarat (termasuk cabang `else`).
fn return_branches(body: &str) -> Vec<(Option<String>, String)> {
    let mut branches = Vec::new();
    let mut rest = body;
    while let Some(return_at) = find_keyword(rest, "return") {
        let before = &rest[..return_at];
        let condition = branch_condition(before);
        let after = &rest[return_at + "return".len()..];
        let Some((value, consumed)) = parse_string_literal(after) else {
            break;
        };
        branches.push((condition, value));
        rest = &after[consumed..];
    }
    branches
}

/// Kondisi `if (...)` terakhir sebelum return ini yang belum
/// "ditutup" oleh return sebelumnya; `else` polos = tanpa syarat
/// tambahan (return sebelumnya sudah gagal).
fn branch_condition(before: &str) -> Option<String> {
    // Ambil teks sesudah `;`/`}` terakhir yang menutup pernyataan
    // sebelumnya, lalu cari `if (` di dalamnya.
    let tail_start = before.rfind([';', '}']).map_or(0, |index| index + 1);
    let tail = &before[tail_start..];
    let if_at = find_keyword(tail, "if")?;
    let open = tail[if_at..].find('(')? + if_at;
    let mut depth = 0usize;
    let mut in_string: Option<char> = None;
    for (offset, ch) in tail[open..].char_indices() {
        match in_string {
            Some(quote) => {
                if ch == quote {
                    in_string = None;
                }
            }
            None => match ch {
                '"' | '\'' => in_string = Some(ch),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(tail[open + 1..open + offset].to_string());
                    }
                }
                _ => {}
            },
        }
    }
    None
}

fn find_keyword(text: &str, keyword: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(at) = text[from..].find(keyword) {
        let at = from + at;
        let before_ok = at == 0
            || !text.as_bytes()[at - 1].is_ascii_alphanumeric() && text.as_bytes()[at - 1] != b'_';
        let after = at + keyword.len();
        let after_ok = after >= text.len()
            || !text.as_bytes()[after].is_ascii_alphanumeric() && text.as_bytes()[after] != b'_';
        if before_ok && after_ok {
            return Some(at);
        }
        from = at + keyword.len();
    }
    None
}

/// String literal pertama di awal `text` (boleh didahului spasi dan
/// kurung buka). Mengembalikan isi + byte terpakai s.d. akhir literal.
fn parse_string_literal(text: &str) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'(') {
        i += 1;
    }
    let quote = *bytes.get(i)?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    i += 1;
    let mut value = String::new();
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if i + 1 < bytes.len() => {
                value.push(bytes[i + 1] as char);
                i += 2;
            }
            byte if byte == quote => return Some((value, i + 1)),
            _ => {
                let ch = text[i..].chars().next().unwrap_or(' ');
                value.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    None
}

/// Evaluasi ekspresi kondisi PAC subset (lihat doc modul).
pub fn eval_condition(condition: &str, url: &str, host: &str) -> bool {
    let condition = condition.trim();
    // || tingkat teratas
    if let Some(parts) = split_top_level(condition, "||") {
        return parts.iter().any(|part| eval_condition(part, url, host));
    }
    if let Some(parts) = split_top_level(condition, "&&") {
        return parts.iter().all(|part| eval_condition(part, url, host));
    }
    if let Some(inner) = condition.strip_prefix('!') {
        let inner = inner.trim();
        if !inner.starts_with('=') {
            return !eval_condition(inner, url, host);
        }
    }
    if condition.starts_with('(') && condition.ends_with(')') && balanced_wrap(condition) {
        return eval_condition(&condition[1..condition.len() - 1], url, host);
    }
    eval_atom(condition, url, host)
}

fn balanced_wrap(text: &str) -> bool {
    let mut depth = 0isize;
    let mut in_string: Option<char> = None;
    for (index, ch) in text.char_indices() {
        match in_string {
            Some(quote) => {
                if ch == quote {
                    in_string = None;
                }
            }
            None => match ch {
                '"' | '\'' => in_string = Some(ch),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 && index != text.len() - 1 {
                        return false;
                    }
                }
                _ => {}
            },
        }
    }
    depth == 0
}

fn split_top_level<'a>(text: &'a str, operator: &str) -> Option<Vec<&'a str>> {
    let mut parts = Vec::new();
    let mut depth = 0isize;
    let mut in_string: Option<char> = None;
    let mut start = 0;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < text.len() {
        let ch = text[i..].chars().next().unwrap_or(' ');
        match in_string {
            Some(quote) => {
                if ch == quote {
                    in_string = None;
                }
            }
            None => match ch {
                '"' | '\'' => in_string = Some(ch),
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {
                    if depth == 0 && text[i..].starts_with(operator) {
                        parts.push(&text[start..i]);
                        i += operator.len();
                        start = i;
                        continue;
                    }
                }
            },
        }
        i += ch.len_utf8();
        let _ = bytes;
    }
    if parts.is_empty() {
        None
    } else {
        parts.push(&text[start..]);
        Some(parts)
    }
}

fn string_args(text: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find(['"', '\'']) {
        match parse_string_literal(&rest[open..]) {
            Some((value, consumed)) => {
                args.push(value);
                rest = &rest[open + consumed..];
            }
            None => break,
        }
    }
    args
}

fn eval_atom(atom: &str, url: &str, host: &str) -> bool {
    let atom = atom.trim();
    let host_lc = host.to_ascii_lowercase();
    if let Some(rest) = atom.strip_prefix("shExpMatch") {
        let args = string_args(rest);
        if let Some(pattern) = args.get(1).or_else(|| args.first()) {
            // shExpMatch(host, pat) atau shExpMatch(url, pat)
            let target = if rest.contains("url") && !rest.contains("host") {
                url
            } else {
                host
            };
            return sh_exp_match(&target.to_ascii_lowercase(), &pattern.to_ascii_lowercase());
        }
        return false;
    }
    if atom.starts_with("dnsDomainIs") {
        let args = string_args(atom);
        if let Some(domain) = args.get(1).or_else(|| args.first()) {
            let domain = domain.to_ascii_lowercase();
            return host_lc == domain.trim_start_matches('.')
                || host_lc.ends_with(&format!(".{}", domain.trim_start_matches('.')));
        }
        return false;
    }
    if atom.starts_with("isPlainHostName") {
        return !host.contains('.');
    }
    if atom.starts_with("isInNet") {
        let args = string_args(atom);
        if args.len() >= 3 {
            return is_in_net(host, &args[1], &args[2]);
        }
        if args.len() == 2 {
            return is_in_net(host, &args[0], &args[1]);
        }
        return false;
    }
    if atom.starts_with("localHostOrDomainIs") {
        let args = string_args(atom);
        if let Some(domain) = args.get(1).or_else(|| args.first()) {
            let domain = domain.to_ascii_lowercase();
            return host_lc == domain
                || domain
                    .split('.')
                    .next()
                    .is_some_and(|first| first == host_lc);
        }
        return false;
    }
    // url.indexOf("x") != -1 / == -1 / >= 0 / < 0
    if atom.contains("indexOf") {
        let args = string_args(atom);
        if let Some(needle) = args.first() {
            let target = if atom.starts_with("host") { host } else { url };
            let found = target.contains(needle.as_str());
            if atom.contains("== -1") || atom.contains("=== -1") || atom.contains("< 0") {
                return !found;
            }
            return found;
        }
        return false;
    }
    // host == "x" / host === "x" / host != "x" (juga terbalik)
    for operator in ["===", "!==", "==", "!="] {
        if let Some((left, right)) = atom.split_once(operator) {
            let value_of = |side: &str| -> Option<String> {
                let side = side.trim();
                if side == "host" {
                    Some(host_lc.clone())
                } else if side == "url" {
                    Some(url.to_string())
                } else {
                    parse_string_literal(side).map(|(value, _)| value.to_ascii_lowercase())
                }
            };
            if let (Some(left), Some(right)) = (value_of(left), value_of(right)) {
                let equal = left == right;
                return if operator.starts_with('!') {
                    !equal
                } else {
                    equal
                };
            }
            return false;
        }
    }
    if atom == "true" {
        return true;
    }
    // Kondisi tak dikenal: false (jatuh ke cabang berikutnya).
    false
}

/// Glob shell PAC: `*` = apa saja, `?` = satu karakter.
pub fn sh_exp_match(text: &str, pattern: &str) -> bool {
    let text: Vec<char> = text.chars().collect();
    let pattern: Vec<char> = pattern.chars().collect();
    glob_match(&text, &pattern)
}

fn glob_match(text: &[char], pattern: &[char]) -> bool {
    match pattern.first() {
        None => text.is_empty(),
        Some('*') => (0..=text.len()).any(|skip| glob_match(&text[skip..], &pattern[1..])),
        Some('?') => !text.is_empty() && glob_match(&text[1..], &pattern[1..]),
        Some(ch) => text.first() == Some(ch) && glob_match(&text[1..], &pattern[1..]),
    }
}

fn parse_ipv4(text: &str) -> Option<u32> {
    let mut parts = text.trim().split('.');
    let mut value = 0u32;
    for _ in 0..4 {
        let part: u32 = parts.next()?.parse().ok()?;
        if part > 255 {
            return None;
        }
        value = (value << 8) | part;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(value)
}

fn is_in_net(host: &str, network: &str, mask: &str) -> bool {
    match (parse_ipv4(host), parse_ipv4(network), parse_ipv4(mask)) {
        (Some(host), Some(network), Some(mask)) => host & mask == network & mask,
        _ => false,
    }
}

/// Apakah host cocok daftar bypass proxy (koma; `*.domain`,
/// `domain`, `localhost`, IP persis) — dipakai manual + PAC.
pub fn proxy_bypassed(bypass: &str, host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    bypass.split(',').any(|entry| {
        let entry = entry.trim().to_ascii_lowercase();
        if entry.is_empty() {
            return false;
        }
        if entry == "*" || entry == host {
            return true;
        }
        let suffix = entry.strip_prefix("*.").unwrap_or(&entry);
        host == suffix || host.ends_with(&format!(".{suffix}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAC: &str = r#"
        function FindProxyForURL(url, host) {
            // intranet langsung
            if (shExpMatch(host, "*.internal") || isPlainHostName(host))
                return "DIRECT";
            if (dnsDomainIs(host, ".corp.example"))
                return "PROXY proxy.corp.example:8080; DIRECT";
            if (host == "special.example.com")
                return "SOCKS5 socks.example.com:1080";
            return "PROXY proxy.example.com:3128; DIRECT";
        }
    "#;

    #[test]
    fn pac_cabang_umum() {
        assert_eq!(
            evaluate_pac(PAC, "http://app.internal/", "app.internal"),
            ProxyDecision::Direct
        );
        assert_eq!(
            evaluate_pac(PAC, "http://intranet/", "intranet"),
            ProxyDecision::Direct
        );
        assert_eq!(
            evaluate_pac(PAC, "https://wiki.corp.example/", "wiki.corp.example"),
            ProxyDecision::Proxy("http://proxy.corp.example:8080".to_string())
        );
        assert_eq!(
            evaluate_pac(PAC, "https://special.example.com/", "special.example.com"),
            ProxyDecision::Proxy("socks5://socks.example.com:1080".to_string())
        );
        assert_eq!(
            evaluate_pac(PAC, "https://example.org/", "example.org"),
            ProxyDecision::Proxy("http://proxy.example.com:3128".to_string())
        );
    }

    #[test]
    fn pac_else_dan_kondisi_lain() {
        let pac = r#"function FindProxyForURL(url, host) {
            if (isInNet(host, "10.0.0.0", "255.0.0.0")) { return "DIRECT"; }
            else if (url.indexOf("video") != -1) { return "HTTPS secure-proxy:443"; }
            else { return "DIRECT"; }
        }"#;
        assert_eq!(
            evaluate_pac(pac, "http://10.1.2.3/", "10.1.2.3"),
            ProxyDecision::Direct
        );
        assert_eq!(
            evaluate_pac(pac, "https://x.example/video/1", "x.example"),
            ProxyDecision::Proxy("https://secure-proxy:443".to_string())
        );
        assert_eq!(
            evaluate_pac(pac, "https://x.example/", "x.example"),
            ProxyDecision::Direct
        );
    }

    #[test]
    fn parse_hasil_dan_bypass() {
        assert_eq!(
            parse_pac_result("PROXY a:1; SOCKS b:2; DIRECT"),
            vec![
                ProxyDecision::Proxy("http://a:1".to_string()),
                ProxyDecision::Proxy("socks5://b:2".to_string()),
                ProxyDecision::Direct,
            ]
        );
        assert!(proxy_bypassed("localhost, *.internal", "app.internal"));
        assert!(proxy_bypassed("example.com", "www.example.com"));
        assert!(!proxy_bypassed("example.com", "notexample.com"));
    }
}
