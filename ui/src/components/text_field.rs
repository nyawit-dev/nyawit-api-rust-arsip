//! Field teks satu baris: tampilan nilai dengan sorotan variabel,
//! caret, dan seleksi dari [`TextFieldModel`].

use std::collections::HashSet;

use gpui::{div, prelude::*, px, AnyElement, SharedString};

use super::base::{base_builder, interactive, Base, Cursor};
use crate::model::{tokenize_with_known, Segment, TextFieldModel};
use crate::theme::Theme;

/// Field teks Voyager-like. Komponen ini menggambar model; host memiliki
/// modelnya, meneruskan ketikan ke [`TextFieldModel`], lalu menggambar
/// ulang. Variabel `{{nama}}` diwarnai amber bila namanya ada di
/// himpunan ter-resolve, merah muda bila tidak.
#[allow(clippy::struct_excessive_bools)]
#[derive(IntoElement)]
pub struct TextField {
    base: Base,
    model: TextFieldModel,
    placeholder: SharedString,
    prefix_glyph: Option<SharedString>,
    suffix_glyph: Option<SharedString>,
    known_variables: HashSet<String>,
    highlight_variables: bool,
    focused: bool,
    invalid: bool,
    mono: bool,
}

impl TextField {
    /// Field baru ber-id `id` menggambar `model`.
    #[must_use]
    pub fn new(id: impl Into<SharedString>, model: TextFieldModel) -> Self {
        Self {
            base: Base::new(id),
            model,
            placeholder: SharedString::default(),
            prefix_glyph: None,
            suffix_glyph: None,
            known_variables: HashSet::new(),
            highlight_variables: true,
            focused: false,
            invalid: false,
            mono: false,
        }
    }

    /// Teks petunjuk saat nilai kosong.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Glyph ikon di kiri teks.
    #[must_use]
    pub fn prefix_glyph(mut self, glyph: impl Into<SharedString>) -> Self {
        self.prefix_glyph = Some(glyph.into());
        self
    }

    /// Glyph ikon di kanan teks.
    #[must_use]
    pub fn suffix_glyph(mut self, glyph: impl Into<SharedString>) -> Self {
        self.suffix_glyph = Some(glyph.into());
        self
    }

    /// Nama variabel yang ter-resolve (diwarnai amber); sisanya merah muda.
    #[must_use]
    pub fn known_variables(mut self, names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.known_variables = names.into_iter().map(Into::into).collect();
        self
    }

    /// Matikan sorotan variabel untuk field teks polos.
    #[must_use]
    pub fn highlight_variables(mut self, highlight: bool) -> Self {
        self.highlight_variables = highlight;
        self
    }

    /// Gambar caret dan cincin fokus aksen; host mengaturnya dari
    /// keadaan fokus jendelanya.
    #[must_use]
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Tandai nilai tidak valid: garis tepi danger.
    #[must_use]
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Gunakan huruf monospace (URL, header, nilai teknis).
    #[must_use]
    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    base_builder!();

    fn text_runs(&self, theme: &Theme) -> Vec<AnyElement> {
        let c = theme.colors;
        if self.model.value().is_empty() {
            return vec![div()
                .text_color(c.text_muted)
                .child(self.placeholder.clone())
                .into_any_element()];
        }
        let selection = self.model.selection();
        let range = selection.range();
        let chars: Vec<char> = self.model.value().chars().collect();
        let mut runs = Vec::new();
        let push_run = |text: &str, selected: bool, runs: &mut Vec<AnyElement>| {
            if text.is_empty() {
                return;
            }
            let segments = if self.highlight_variables {
                tokenize_with_known(text, &self.known_variables)
            } else {
                vec![Segment::Plain(text.to_string())]
            };
            for segment in segments {
                let (fg, bg) = match &segment {
                    Segment::Plain(_) => (c.text, None),
                    Segment::Variable { resolved: true, .. } => (c.variable, Some(c.variable_bg)),
                    Segment::Variable {
                        resolved: false, ..
                    } => (c.variable_unresolved, Some(c.variable_unresolved_bg)),
                };
                let bg = if selected { Some(c.selection_bg) } else { bg };
                runs.push(
                    div()
                        .px(px(theme.spacing.xxs))
                        .rounded(px(theme.radius.sm))
                        .text_color(fg)
                        .when_some(bg, gpui::Styled::bg)
                        .child(SharedString::from(segment.text().to_string()))
                        .into_any_element(),
                );
            }
        };
        if selection.is_empty() {
            let caret = selection.head.min(chars.len());
            let before: String = chars[..caret].iter().collect();
            let after: String = chars[caret..].iter().collect();
            push_run(&before, false, &mut runs);
            if self.focused && !self.base.disabled {
                runs.push(
                    div()
                        .flex_none()
                        .w(px(theme.metrics.indicator_width))
                        .h(px(theme.type_scale.emphasis))
                        .bg(c.caret)
                        .into_any_element(),
                );
            }
            push_run(&after, false, &mut runs);
        } else {
            let before: String = chars[..range.start].iter().collect();
            let inside: String = chars[range.clone()].iter().collect();
            let after: String = chars[range.end..].iter().collect();
            push_run(&before, false, &mut runs);
            push_run(&inside, true, &mut runs);
            push_run(&after, false, &mut runs);
        }
        runs
    }
}

impl RenderOnce for TextField {
    fn render(self, _window: &mut gpui::Window, _cx: &mut gpui::App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let border = if self.invalid {
            c.danger
        } else if self.focused {
            c.accent
        } else if self.base.selected {
            c.border_strong
        } else {
            c.border
        };
        let font = if self.mono {
            theme.mono_font.clone()
        } else {
            theme.ui_font.clone()
        };
        let runs = self.text_runs(&theme);
        let el = div()
            .id(self.base.id.clone())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(theme.spacing.md))
            .h(px(theme.metrics.input_height))
            .px(px(theme.spacing.xl))
            .rounded(px(theme.radius.md))
            .bg(c.app_bg)
            .border_1()
            .border_color(border)
            .text_size(px(theme.type_scale.body))
            .font_family(font)
            .text_color(c.text)
            .overflow_hidden()
            .when_some(self.prefix_glyph.clone(), |el, glyph| {
                el.child(div().flex_none().text_color(c.text_muted).child(glyph))
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_1()
                    .overflow_hidden()
                    .children(runs),
            )
            .when_some(self.suffix_glyph.clone(), |el, glyph| {
                el.child(div().flex_none().text_color(c.text_muted).child(glyph))
            });
        interactive(self.base, el, Cursor::Text, c.app_bg, c.app_bg)
    }
}
