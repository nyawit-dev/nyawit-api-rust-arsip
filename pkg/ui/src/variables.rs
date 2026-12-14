//! Highlight `{{variabel}}` ala Bruno di semua permukaan teks:
//! variabel ter-resolve (dikenal dari tab Vars/env/global,
//! dynamic `$randomUUID` dst, atau prompt `{{?nama}}`) berwarna
//! hijau, yang belum terdefinisi berwarna merah, keduanya di
//! atas latar lembut agar terlihat di URL, body, maupun
//! response. Tokenizer murni + pembangun `StyledText` GPUI
//! (runs berwarna mewarisi gaya teks induk).

use std::ops::Range;

use gpui::{FontWeight, HighlightStyle, Rgba, SharedString, StyledText};

use crate::theme::{mix, Theme};

/// Dynamic variable yang selalu ter-resolve saat Kirim
/// (selaras `domain::dynamic_variable`).
pub const DYNAMIC_VARS: [&str; 7] = [
    "$randomUUID",
    "$guid",
    "$randomInt",
    "$randomIP",
    "$isoTimestamp",
    "$timestamp",
    "$randomString",
];

/// Satu kemunculan `{{nama}}` dalam teks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableSpan {
    /// Rentang byte termasuk kurung `{{`/`}}`.
    pub range: Range<usize>,
    /// Nama variabel (sudah di-trim).
    pub name: String,
    /// Ter-resolve: dikenal, dynamic, atau prompt.
    pub resolved: bool,
}

fn is_resolved(name: &str, known: &[String]) -> bool {
    known.iter().any(|candidate| candidate == name)
        || DYNAMIC_VARS.contains(&name)
        || name
            .strip_prefix('?')
            .is_some_and(|prompt| !prompt.trim().is_empty())
}

/// Semua span `{{variabel}}` dalam `text`. Kurung tak tertutup,
/// nama kosong, dan `{{` bersarang di dalam nama bukan variabel
/// (dilewati, teks tampil apa adanya).
#[must_use]
pub fn variable_spans(text: &str, known: &[String]) -> Vec<VariableSpan> {
    let mut spans = Vec::new();
    let mut search_from = 0;
    while let Some(open_offset) = text[search_from..].find("{{") {
        let open = search_from + open_offset;
        let name_start = open + 2;
        let Some(close_offset) = text[name_start..].find("}}") else {
            break;
        };
        let close = name_start + close_offset;
        let raw_name = &text[name_start..close];
        if raw_name.contains("{{") || raw_name.contains('\n') {
            search_from = name_start;
            continue;
        }
        let name = raw_name.trim();
        if name.is_empty() {
            search_from = close + 2;
            continue;
        }
        spans.push(VariableSpan {
            range: open..close + 2,
            name: name.to_string(),
            resolved: is_resolved(name, known),
        });
        search_from = close + 2;
    }
    spans
}

/// Latar seleksi teks: aksen primary translusen, digambar di
/// atas latar variabel agar blok seleksi selalu terlihat.
#[must_use]
pub fn selection_background(theme: &Theme) -> Rgba {
    theme.primary.opacity(0.38)
}

/// Satu segmen highlight hasil komposisi variabel + seleksi.
/// `variable`: `Some(true)` ter-resolve, `Some(false)` belum
/// terdefinisi, `None` bukan variabel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightSegment {
    pub range: Range<usize>,
    pub variable: Option<bool>,
    pub selected: bool,
}

/// Komposisi highlight `{{variabel}}` dengan rentang seleksi
/// menjadi segmen tak tumpang tindih terurut (syarat runs
/// `StyledText` GPUI). Segmen polos tak terseleksi dilewati.
/// `known: None` = variabel tidak di-highlight (hanya seleksi).
#[must_use]
pub fn highlight_segments(
    text: &str,
    known: Option<&[String]>,
    selection: Option<Range<usize>>,
) -> Vec<HighlightSegment> {
    let spans = known.map_or_else(Vec::new, |known| variable_spans(text, known));
    let selection = selection.and_then(|range| {
        let start = clamp_boundary(text, range.start.min(range.end));
        let end = clamp_boundary(text, range.end.max(range.start));
        (start < end).then_some(start..end)
    });
    if spans.is_empty() && selection.is_none() {
        return Vec::new();
    }
    let mut points: Vec<usize> = vec![0, text.len()];
    for span in &spans {
        points.push(span.range.start);
        points.push(span.range.end);
    }
    if let Some(range) = &selection {
        points.push(range.start);
        points.push(range.end);
    }
    points.sort_unstable();
    points.dedup();
    let mut segments: Vec<HighlightSegment> = Vec::new();
    for pair in points.windows(2) {
        let range = pair[0]..pair[1];
        if range.is_empty() {
            continue;
        }
        let variable = spans
            .iter()
            .find(|span| span.range.start <= range.start && range.end <= span.range.end)
            .map(|span| span.resolved);
        let selected = selection
            .as_ref()
            .is_some_and(|sel| sel.start <= range.start && range.end <= sel.end);
        if variable.is_none() && !selected {
            continue;
        }
        match segments.last_mut() {
            Some(last)
                if last.variable == variable
                    && last.selected == selected
                    && last.range.end == range.start =>
            {
                last.range.end = range.end;
            }
            _ => segments.push(HighlightSegment {
                range,
                variable,
                selected,
            }),
        }
    }
    segments
}

fn clamp_boundary(text: &str, pos: usize) -> usize {
    let mut pos = pos.min(text.len());
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

/// Teks dengan `{{variabel}}` ter-highlight: hijau
/// (`theme.success`) bila ter-resolve, merah (`theme.error`)
/// bila belum terdefinisi, latar campuran lembut + medium.
/// Tanpa variabel, teks polos biasa.
#[must_use]
pub fn highlighted_text(
    theme: &Theme,
    text: impl Into<SharedString>,
    known: &[String],
) -> StyledText {
    highlighted_text_selected(theme, text, Some(known), None)
}

/// Seperti [`highlighted_text`] ditambah highlight seleksi:
/// latar aksen translusen menimpa latar variabel, warna teks
/// variabel dipertahankan di dalam blok seleksi.
#[must_use]
pub fn highlighted_text_selected(
    theme: &Theme,
    text: impl Into<SharedString>,
    known: Option<&[String]>,
    selection: Option<Range<usize>>,
) -> StyledText {
    let text: SharedString = text.into();
    let segments = highlight_segments(&text, known, selection);
    if segments.is_empty() {
        return StyledText::new(text);
    }
    let highlights = segments.into_iter().map(|segment| {
        let variable_color =
            segment.variable.map(
                |resolved| {
                    if resolved {
                        theme.success
                    } else {
                        theme.error
                    }
                },
            );
        let background = if segment.selected {
            selection_background(theme)
        } else {
            mix(
                theme.surface_container_low,
                variable_color.expect("segmen tanpa seleksi pasti variabel"),
                0.22,
            )
        };
        (
            segment.range,
            HighlightStyle {
                color: variable_color.map(Into::into),
                background_color: Some(background.into()),
                font_weight: segment.variable.map(|_| FontWeight::MEDIUM),
                ..HighlightStyle::default()
            },
        )
    });
    StyledText::new(text).with_highlights(highlights)
}

#[cfg(test)]
mod tests {
    use super::{highlight_segments, variable_spans, HighlightSegment, VariableSpan};

    fn known() -> Vec<String> {
        vec!["baseUrl".to_string(), "token".to_string()]
    }

    #[test]
    fn resolved_dan_unresolved() {
        let spans = variable_spans("{{baseUrl}}/x/{{hilang}}?t={{ token }}", &known());
        assert_eq!(
            spans,
            vec![
                VariableSpan {
                    range: 0..11,
                    name: "baseUrl".to_string(),
                    resolved: true,
                },
                VariableSpan {
                    range: 14..24,
                    name: "hilang".to_string(),
                    resolved: false,
                },
                VariableSpan {
                    range: 27..38,
                    name: "token".to_string(),
                    resolved: true,
                },
            ]
        );
    }

    #[test]
    fn dynamic_dan_prompt_selalu_resolved() {
        let spans = variable_spans("{{$randomUUID}} {{?nama}} {{$ngawur}}", &[]);
        assert_eq!(spans.len(), 3);
        assert!(spans[0].resolved);
        assert!(spans[1].resolved);
        assert!(!spans[2].resolved);
    }

    #[test]
    fn bukan_variabel_dilewati() {
        assert_eq!(variable_spans("tanpa variabel", &known()), []);
        assert_eq!(variable_spans("{{tak tertutup", &known()), []);
        assert_eq!(variable_spans("{{}} {{ }}", &known()), []);
        assert_eq!(variable_spans("{{\nbaseUrl}}", &known()), []);
        let nested = variable_spans("{{luar {{baseUrl}}}}", &known());
        assert_eq!(nested.len(), 1);
        assert_eq!(nested[0].name, "baseUrl");
        assert!(nested[0].resolved);
    }

    #[test]
    fn komposisi_seleksi_dan_variabel() {
        let text = "x{{baseUrl}}y{{hilang}}z";
        // Seleksi 2..14 memotong variabel pertama dan teks polos.
        assert_eq!(
            highlight_segments(text, Some(&known()), Some(2..14)),
            vec![
                HighlightSegment {
                    range: 1..2,
                    variable: Some(true),
                    selected: false,
                },
                HighlightSegment {
                    range: 2..12,
                    variable: Some(true),
                    selected: true,
                },
                HighlightSegment {
                    range: 12..13,
                    variable: None,
                    selected: true,
                },
                HighlightSegment {
                    range: 13..14,
                    variable: Some(false),
                    selected: true,
                },
                HighlightSegment {
                    range: 14..23,
                    variable: Some(false),
                    selected: false,
                },
            ]
        );
        // Tanpa known: hanya seleksi. Tanpa seleksi: hanya variabel.
        assert_eq!(
            highlight_segments(text, None, Some(0..3)),
            vec![HighlightSegment {
                range: 0..3,
                variable: None,
                selected: true,
            }]
        );
        assert_eq!(highlight_segments(text, Some(&known()), None).len(), 2);
        assert_eq!(highlight_segments("polos", None, None), Vec::new());
        assert_eq!(highlight_segments("polos", None, Some(2..2)), Vec::new());
        // Seleksi melewati akhir teks dijepit.
        assert_eq!(highlight_segments("abc", None, Some(1..99))[0].range, 1..3);
    }

    #[test]
    fn offset_unicode_benar() {
        let text = "héllo {{baseUrl}} ✓";
        let spans = variable_spans(text, &known());
        assert_eq!(spans.len(), 1);
        assert_eq!(&text[spans[0].range.clone()], "{{baseUrl}}");
    }
}
