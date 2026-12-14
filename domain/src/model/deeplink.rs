//! Deep link `nyawit://` (docs/UI-MAP.md §11): parsing murni
//! tanpa GPUI agar bisa diuji. Bentuk:
//! - `nyawit://workspace/{ws}/page/{route}`
//! - `nyawit://workspace/{ws}/collection/{c}/request/{r}`
//! - `nyawit://settings/{section}`
//!
//! Segmen di-percent-decode (%20 dsb).

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeepLink {
    Page {
        workspace: String,
        route: String,
    },
    Request {
        workspace: String,
        collection: String,
        request: String,
    },
    Settings {
        section: String,
    },
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = if bytes[index] == b'%' && index + 2 < bytes.len() {
            match (
                char::from(bytes[index + 1]).to_digit(16),
                char::from(bytes[index + 2]).to_digit(16),
            ) {
                (Some(high), Some(low)) => Some((high, low)),
                _ => None,
            }
        } else {
            None
        };
        if let Some((high, low)) = hex {
            #[allow(clippy::cast_possible_truncation)]
            out.push((high * 16 + low) as u8);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Parse deep link; `None` bila bukan skema/bentuk yang dikenal.
#[must_use]
pub fn parse_deep_link(text: &str) -> Option<DeepLink> {
    let rest = text.trim().strip_prefix("nyawit://")?;
    let segments: Vec<String> = rest
        .split('/')
        .filter(|segment| !segment.is_empty())
        .map(percent_decode)
        .collect();
    match segments.as_slice() {
        [settings, section] if settings == "settings" => Some(DeepLink::Settings {
            section: section.clone(),
        }),
        [workspace, ws, page, route] if workspace == "workspace" && page == "page" => {
            Some(DeepLink::Page {
                workspace: ws.clone(),
                route: route.clone(),
            })
        }
        [workspace, ws, collection, name, request, req]
            if workspace == "workspace" && collection == "collection" && request == "request" =>
        {
            Some(DeepLink::Request {
                workspace: ws.clone(),
                collection: name.clone(),
                request: req.clone(),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_tiga_bentuk() {
        assert_eq!(
            parse_deep_link("nyawit://settings/proxy"),
            Some(DeepLink::Settings {
                section: "proxy".to_string()
            })
        );
        assert_eq!(
            parse_deep_link("nyawit://workspace/Utama/page/git"),
            Some(DeepLink::Page {
                workspace: "Utama".to_string(),
                route: "git".to_string()
            })
        );
        assert_eq!(
            parse_deep_link("nyawit://workspace/Utama/collection/API%20Saya/request/Login%20User"),
            Some(DeepLink::Request {
                workspace: "Utama".to_string(),
                collection: "API Saya".to_string(),
                request: "Login User".to_string()
            })
        );
        assert_eq!(parse_deep_link("https://example.com"), None);
        assert_eq!(parse_deep_link("nyawit://acak"), None);
    }
}
