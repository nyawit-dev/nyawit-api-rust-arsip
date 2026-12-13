//! Tokenizer JSON untuk syntax highlighting response.
//! Murni: UI memetakan `TokenKind` ke warna tema.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Key,
    String,
    Number,
    Keyword,
    Punctuation,
    Plain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub text: String,
    pub kind: TokenKind,
}

/// Pecah teks JSON menjadi token berwarna. String yang diikuti `:`
/// dianggap key. Teks bukan JSON tetap aman (token Plain).
#[must_use]
pub fn highlight_json(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' {
                    i += 2;
                    continue;
                }
                if chars[i] == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            let raw: String = chars[start..i.min(chars.len())].iter().collect();
            // Key kalau token non-spasi berikutnya adalah ':'.
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let kind = if j < chars.len() && chars[j] == ':' {
                TokenKind::Key
            } else {
                TokenKind::String
            };
            tokens.push(Token { text: raw, kind });
        } else if c.is_ascii_digit()
            || (c == '-' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
        {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit() || matches!(chars[i], '.' | 'e' | 'E' | '+' | '-'))
            {
                i += 1;
            }
            tokens.push(Token {
                text: chars[start..i].iter().collect(),
                kind: TokenKind::Number,
            });
        } else if c.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_alphabetic() {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let kind = if matches!(word.as_str(), "true" | "false" | "null") {
                TokenKind::Keyword
            } else {
                TokenKind::Plain
            };
            tokens.push(Token { text: word, kind });
        } else if matches!(c, '{' | '}' | '[' | ']' | ':' | ',') {
            tokens.push(Token {
                text: c.to_string(),
                kind: TokenKind::Punctuation,
            });
            i += 1;
        } else {
            let start = i;
            while i < chars.len()
                && !matches!(chars[i], '"' | '{' | '}' | '[' | ']' | ':' | ',')
                && !chars[i].is_ascii_alphabetic()
                && !chars[i].is_ascii_digit()
            {
                i += 1;
            }
            if start == i {
                i += 1;
            }
            tokens.push(Token {
                text: chars[start..i].iter().collect(),
                kind: TokenKind::Plain,
            });
        }
    }
    tokens
}

/// Validasi JSON untuk indikator editor: Ok / pesan error singkat.
pub fn validate_json(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Ok(());
    }
    serde_json::from_str::<serde_json::Value>(text)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_json_benar() {
        let tokens = highlight_json("{\"nama\": \"sawit\", \"stok\": 12, \"aktif\": true}");
        let kinds: Vec<TokenKind> = tokens.iter().map(|t| t.kind).collect();
        assert!(kinds.contains(&TokenKind::Key));
        assert!(kinds.contains(&TokenKind::String));
        assert!(kinds.contains(&TokenKind::Number));
        assert!(kinds.contains(&TokenKind::Keyword));
        let gabung: String = tokens.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(
            gabung,
            "{\"nama\": \"sawit\", \"stok\": 12, \"aktif\": true}"
        );
    }

    #[test]
    fn validasi_json() {
        assert!(validate_json("{\"a\":1}").is_ok());
        assert!(validate_json("").is_ok());
        assert!(validate_json("{a}").is_err());
    }
}
