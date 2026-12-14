//! Field teks satu baris dan editor multi-baris: tampilan nilai dengan
//! sorotan variabel per baris, caret, seleksi, klik/drag mouse, dan
//! scroll dari [`TextFieldModel`].

use std::cell::Cell;
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    canvas, div, prelude::*, px, AnyElement, App, Bounds, Div, MouseButton, Pixels, ScrollHandle,
    SharedString, Stateful, Window,
};

use super::base::{base_builder, interactive, Base, Cursor};
use crate::model::{tokenize_with_known, Segment, Selection, TextFieldModel};
use crate::theme::Theme;

/// Penangan perubahan seleksi akibat klik/drag mouse di dalam field.
/// Host menyimpan `Selection` ini ke modelnya
/// (`model.set_selection(selection)`) lalu `cx.notify()`; tanpa
/// penangan ini klik hanya menjalankan `on_click` biasa.
pub type SelectionChangeHandler = Box<dyn Fn(Selection, &mut Window, &mut App) + 'static>;

/// Geometri teks yang dibutuhkan handler klik/drag.
#[derive(Clone, Copy)]
struct MouseGeometry {
    multiline: bool,
    char_width: f32,
    line_height: f32,
    scroll_offset: f32,
    text_pad: f32,
    disabled: bool,
}

/// Lebar karakter bawaan untuk hitung klik bila host tidak mengukur
/// hurufnya sendiri: monospace 0,6em, proporsional kira-kira 0,5em.
fn default_char_width(mono: bool, font_size: f32) -> f32 {
    if mono {
        font_size * 0.6
    } else {
        font_size * 0.5
    }
}

/// Teks tampil untuk satu potongan nilai: spasi menjadi non-breaking
/// space agar indentasi dan spasi di tepi potongan tidak runtuh oleh
/// tata letak teks, tab diperluas selebar `tab_width`, dan newline
/// (pada mode satu baris) menjadi spasi agar tidak merusak baris.
/// Pemetaan ini hanya tampilan; indeks model tidak berubah.
fn display_text(text: &str, tab_width: usize) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            ' ' | '\n' | '\r' => out.push('\u{00a0}'),
            '\t' => out.extend(std::iter::repeat_n('\u{00a0}', tab_width.max(1))),
            _ => out.push(ch),
        }
    }
    out
}

/// Satu nomor baris gutter, aksen pada baris caret.
fn line_number_element(theme: &Theme, line_height: f32, index: usize, active: bool) -> AnyElement {
    let c = theme.colors;
    div()
        .flex_none()
        .h(px(line_height))
        .text_right()
        .text_color(if active { c.accent } else { c.text_disabled })
        .child(SharedString::from((index + 1).to_string()))
        .into_any_element()
}

/// Field teks Voyager-like. Komponen ini menggambar model; host memiliki
/// modelnya, meneruskan ketikan ke [`TextFieldModel`], lalu menggambar
/// ulang. Variabel `{{nama}}` diwarnai amber bila namanya ada di
/// himpunan ter-resolve, merah muda bila tidak, dihitung per baris.
///
/// Mode bawaan satu baris setinggi `input_height`, dengan teks panjang
/// digeser oleh offset scroll horizontal model
/// ([`TextFieldModel::ensure_caret_visible`]) atau builder
/// `.horizontal_scroll_offset(...)`. Builder `.multiline(true)`
/// mengubahnya menjadi editor multi-baris bertinggi fleksibel
/// (`flex_1`, atau `.height(px)` tetap) dengan scroll vertikal bawaan
/// GPUI dan nomor baris opsional lewat `.line_numbers(true)`.
///
/// Klik dan drag mouse dihitung dari posisi klik terhadap bounds area
/// teks dan dilaporkan lewat `.on_selection_change(...)`; klik ganda
/// memilih kata, klik tiga kali memilih baris, Shift+klik memperpanjang
/// seleksi. Lebar karakter untuk hitungan itu bisa diukur host dan
/// dioper lewat `.char_width(px)`.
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
    multiline: bool,
    line_numbers: bool,
    height: Option<f32>,
    min_height: Option<f32>,
    char_width: Option<f32>,
    line_height: Option<f32>,
    tab_width: usize,
    horizontal_scroll_offset: Option<f32>,
    scroll_handle: Option<ScrollHandle>,
    on_selection_change: Option<SelectionChangeHandler>,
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
            multiline: false,
            line_numbers: false,
            height: None,
            min_height: None,
            char_width: None,
            line_height: None,
            tab_width: 4,
            horizontal_scroll_offset: None,
            scroll_handle: None,
            on_selection_change: None,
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

    /// Editor multi-baris: tinggi fleksibel mengikuti induk (atau
    /// `.height(...)`), scroll vertikal, sorotan variabel per baris.
    #[must_use]
    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    /// Tampilkan gutter nomor baris; mengaktifkan mode multi-baris.
    #[must_use]
    pub fn line_numbers(mut self, line_numbers: bool) -> Self {
        self.line_numbers = line_numbers;
        if line_numbers {
            self.multiline = true;
        }
        self
    }

    /// Tinggi tetap dalam px. Pada mode multi-baris tanpa tinggi ini,
    /// field mengisi ruang fleksibel induknya (`flex_1`).
    #[must_use]
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Tinggi minimum dalam px untuk mode multi-baris fleksibel.
    /// Tanpa ini field boleh menyusut mengikuti wadahnya (scroll
    /// internal yang menampung kelebihan baris).
    #[must_use]
    pub fn min_height(mut self, min_height: f32) -> Self {
        self.min_height = Some(min_height);
        self
    }

    /// Lebar satu karakter dalam px untuk hitung klik/drag. Bawaan
    /// ditaksir dari ukuran huruf; oper hasil ukur huruf sungguhan
    /// untuk klik yang persis pada huruf proporsional.
    #[must_use]
    pub fn char_width(mut self, char_width: f32) -> Self {
        self.char_width = Some(char_width);
        self
    }

    /// Tinggi satu baris dalam px pada mode multi-baris
    /// (bawaan 1,5× ukuran huruf badan).
    #[must_use]
    pub fn line_height(mut self, line_height: f32) -> Self {
        self.line_height = Some(line_height);
        self
    }

    /// Jumlah spasi tampilan untuk satu karakter tab (bawaan 4).
    #[must_use]
    pub fn tab_width(mut self, tab_width: usize) -> Self {
        self.tab_width = tab_width.max(1);
        self
    }

    /// Offset scroll horizontal dalam px, menimpa offset model.
    /// Teks digeser sejauh ini ke kiri di dalam kotak field.
    #[must_use]
    pub fn horizontal_scroll_offset(mut self, offset: f32) -> Self {
        self.horizontal_scroll_offset = Some(offset.max(0.0));
        self
    }

    /// Handle scroll vertikal mode multi-baris, agar host bisa membaca
    /// atau mengatur posisi scroll editor.
    #[must_use]
    pub fn scroll_handle(mut self, scroll_handle: ScrollHandle) -> Self {
        self.scroll_handle = Some(scroll_handle);
        self
    }

    /// Terima seleksi baru setiap klik/drag mouse mengubah caret atau
    /// seleksi. Host menyimpannya ke modelnya dan menggambar ulang.
    #[must_use]
    pub fn on_selection_change(
        mut self,
        handler: impl Fn(Selection, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_selection_change = Some(Box::new(handler));
        self
    }

    base_builder!();

    fn resolved_char_width(&self, theme: &Theme) -> f32 {
        self.char_width
            .filter(|width| *width > 0.0)
            .unwrap_or_else(|| default_char_width(self.mono, theme.type_scale.body))
    }

    fn resolved_line_height(&self, theme: &Theme) -> f32 {
        self.line_height
            .filter(|height| *height > 0.0)
            .unwrap_or(theme.type_scale.body * 1.5)
    }

    fn resolved_scroll_offset(&self) -> f32 {
        self.horizontal_scroll_offset
            .unwrap_or_else(|| self.model.horizontal_scroll_offset())
            .max(0.0)
    }

    /// Potongan teks satu baris siap gambar: token variabel baris itu
    /// dipotong di batas seleksi/caret, tanpa padding horizontal antar
    /// potongan sehingga `{{var}}/path` rapat tanpa celah.
    fn line_runs(
        &self,
        theme: &Theme,
        chars: &[char],
        line_range: &Range<usize>,
    ) -> Vec<AnyElement> {
        let c = theme.colors;
        let line_text: String = chars[line_range.clone()].iter().collect();
        let selection = self.model.selection();
        let selected = selection.range();
        let caret = selection.head;
        let show_caret = self.focused && !self.base.disabled && selected.is_empty();
        let segments = if self.highlight_variables {
            tokenize_with_known(&line_text, &self.known_variables)
        } else {
            vec![Segment::Plain(line_text)]
        };
        let mut runs = Vec::new();
        let mut caret_drawn = false;
        let mut push_caret = |runs: &mut Vec<AnyElement>| {
            if show_caret && !caret_drawn {
                caret_drawn = true;
                runs.push(
                    div()
                        .flex_none()
                        // Margin negatif setengah lebar di kedua sisi:
                        // caret tidak menggeser teks sesudahnya.
                        .ml(px(-theme.metrics.indicator_width / 2.0))
                        .mr(px(-theme.metrics.indicator_width / 2.0))
                        .w(px(theme.metrics.indicator_width))
                        .h(px(theme.type_scale.emphasis))
                        .bg(c.caret)
                        .into_any_element(),
                );
            }
        };
        let mut offset = line_range.start;
        for segment in &segments {
            let text = segment.text();
            let seg_len = text.chars().count();
            let seg_range = offset..offset + seg_len;
            let mut cuts: Vec<usize> = vec![seg_range.start, seg_range.end];
            for boundary in [selected.start, selected.end, caret] {
                if boundary > seg_range.start && boundary < seg_range.end {
                    cuts.push(boundary);
                }
            }
            cuts.sort_unstable();
            cuts.dedup();
            let seg_chars: Vec<char> = text.chars().collect();
            for window in cuts.windows(2) {
                let (start, end) = (window[0], window[1]);
                if show_caret && caret == start {
                    push_caret(&mut runs);
                }
                if start == end {
                    continue;
                }
                let piece: String = seg_chars[start - seg_range.start..end - seg_range.start]
                    .iter()
                    .collect();
                let (fg, bg) = match segment {
                    Segment::Plain(_) => (c.text, None),
                    Segment::Variable { resolved: true, .. } => (c.variable, Some(c.variable_bg)),
                    Segment::Variable {
                        resolved: false, ..
                    } => (c.variable_unresolved, Some(c.variable_unresolved_bg)),
                };
                let is_selected = start >= selected.start && end <= selected.end;
                let bg = if is_selected {
                    Some(c.selection_bg)
                } else {
                    bg
                };
                runs.push(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .rounded(px(theme.radius.sm))
                        .text_color(fg)
                        .when_some(bg, gpui::Styled::bg)
                        .child(SharedString::from(display_text(&piece, self.tab_width)))
                        .into_any_element(),
                );
            }
            if show_caret && caret == seg_range.end {
                push_caret(&mut runs);
            }
            offset = seg_range.end;
        }
        if show_caret && caret >= line_range.start && caret <= line_range.end {
            push_caret(&mut runs);
        }
        // Seleksi yang mencakup newline: satu sel seleksi di ujung baris.
        if !selected.is_empty() && selected.start <= line_range.end && selected.end > line_range.end
        {
            runs.push(
                div()
                    .flex_none()
                    .w(px(self.resolved_char_width(theme)))
                    .h(px(theme.type_scale.emphasis))
                    .bg(c.selection_bg)
                    .into_any_element(),
            );
        }
        runs
    }

    fn placeholder_runs(&self, theme: &Theme) -> Vec<AnyElement> {
        let mut runs = Vec::new();
        if self.focused && !self.base.disabled {
            runs.push(
                div()
                    .flex_none()
                    .ml(px(-theme.metrics.indicator_width / 2.0))
                    .mr(px(-theme.metrics.indicator_width / 2.0))
                    .w(px(theme.metrics.indicator_width))
                    .h(px(theme.type_scale.emphasis))
                    .bg(theme.colors.caret)
                    .into_any_element(),
            );
        }
        runs.push(
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_color(theme.colors.text_muted)
                .child(self.placeholder.clone())
                .into_any_element(),
        );
        runs
    }
    /// Area teks multi-baris: gutter nomor baris opsional dan kolom
    /// baris di dalam wadah scroll vertikal.
    fn multiline_area(
        &self,
        theme: &Theme,
        bounds_recorder: impl IntoElement,
        char_width: f32,
        line_height: f32,
        scroll_offset: f32,
    ) -> AnyElement {
        let c = theme.colors;
        let empty = self.model.value().is_empty();
        let lines = self.model.line_ranges();
        let caret_line = self.model.caret_position().line;
        let gutter_width = {
            #[allow(clippy::cast_precision_loss)]
            let digits = lines.len().to_string().len() as f32;
            digits * char_width + theme.spacing.lg * 2.0
        };
        let chars: Vec<char> = self.model.value().chars().collect();
        let mut line_els: Vec<AnyElement> = Vec::new();
        let mut number_els: Vec<AnyElement> = Vec::new();
        if empty {
            let placeholder_lines: Vec<&str> = self.placeholder.lines().collect();
            let count = placeholder_lines.len().max(1);
            for i in 0..count {
                number_els.push(line_number_element(theme, line_height, i, false));
                line_els.push(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .flex_none()
                        .h(px(line_height))
                        .whitespace_nowrap()
                        .text_color(c.text_muted)
                        .child(SharedString::from(display_text(
                            placeholder_lines.get(i).copied().unwrap_or(""),
                            self.tab_width,
                        )))
                        .into_any_element(),
                );
            }
        } else {
            for (i, range) in lines.iter().enumerate() {
                let is_caret_line = self.focused && i == caret_line;
                number_els.push(line_number_element(theme, line_height, i, is_caret_line));
                line_els.push(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .flex_none()
                        .h(px(line_height))
                        .whitespace_nowrap()
                        .when(is_caret_line, |el| el.bg(c.surface))
                        .children(self.line_runs(theme, &chars, range))
                        .into_any_element(),
                );
            }
        }
        let content = div()
            .flex()
            .flex_row()
            .items_start()
            .min_h_full()
            .pt(px(theme.spacing.lg))
            // Padding bawah ekstra di dalam konten scroll: baris
            // terbawah bisa digulir sampai utuh terlihat, tidak
            // menempel/terpotong di tepi bawah field.
            .pb(px(theme.spacing.xxxl))
            .when(self.line_numbers, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .w(px(gutter_width))
                        .pr(px(theme.spacing.lg))
                        .border_r_1()
                        .border_color(c.border_subtle)
                        .font_family(theme.mono_font.clone())
                        .text_size(px(theme.type_scale.micro))
                        .children(number_els),
                )
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .px(px(theme.spacing.lg))
                    .child(bounds_recorder)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .relative()
                            .left(px(-scroll_offset))
                            .children(line_els),
                    ),
            );
        let mut scroll = div()
            .id(SharedString::from(format!("{}-scroll", self.base.id)))
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll();
        if let Some(handle) = &self.scroll_handle {
            scroll = scroll.track_scroll(handle);
        }
        scroll.child(content).into_any_element()
    }

    /// Area teks satu baris: potongan teks digeser offset scroll
    /// horizontal dan dipotong tepi kotak field.
    fn single_line_area(
        &self,
        theme: &Theme,
        bounds_recorder: impl IntoElement,
        scroll_offset: f32,
    ) -> AnyElement {
        let empty = self.model.value().is_empty();
        let runs = if empty {
            self.placeholder_runs(theme)
        } else {
            let chars: Vec<char> = self.model.value().chars().collect();
            let range = 0..chars.len();
            self.line_runs(theme, &chars, &range)
        };
        div()
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .child(bounds_recorder)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_none()
                    .relative()
                    .left(px(-scroll_offset))
                    .whitespace_nowrap()
                    .children(runs),
            )
            .into_any_element()
    }
    /// Canvas tak terlihat yang mencatat bounds area teks tiap frame,
    /// karena event mouse hanya membawa koordinat jendela. Pada mode
    /// multi-baris canvas berada di dalam konten yang di-scroll, jadi
    /// origin-nya sudah memperhitungkan scroll vertikal.
    fn text_bounds_recorder() -> (Rc<Cell<Option<Bounds<Pixels>>>>, impl IntoElement) {
        let text_bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
        let recorder = {
            let text_bounds = Rc::clone(&text_bounds);
            canvas(
                move |bounds, _window, _cx| text_bounds.set(Some(bounds)),
                |_bounds, _state, _window, _cx| {},
            )
            .absolute()
            .inset_0()
        };
        (text_bounds, recorder)
    }

    /// Pasang handler klik (caret/kata/baris) dan drag (perpanjang
    /// seleksi) yang melaporkan seleksi baru ke host.
    fn attach_mouse_handlers(
        mut el: Stateful<Div>,
        handler: SelectionChangeHandler,
        model: &TextFieldModel,
        text_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
        geometry: MouseGeometry,
    ) -> Stateful<Div> {
        let handler = Rc::new(handler);
        let model = model.clone();
        // Klik: tempatkan caret / pilih kata / pilih baris.
        {
            let handler = Rc::clone(&handler);
            let model = model.clone();
            let text_bounds = Rc::clone(&text_bounds);
            el = el.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                if geometry.disabled {
                    return;
                }
                let Some(bounds) = text_bounds.get() else {
                    return;
                };
                let x = (event.position.x - bounds.origin.x).as_f32() - geometry.text_pad;
                let y = (event.position.y - bounds.origin.y).as_f32();
                let mut model = model.clone();
                let selection = if geometry.multiline {
                    let at = model.index_at_point(
                        x,
                        y,
                        geometry.char_width,
                        geometry.line_height,
                        geometry.scroll_offset,
                        0.0,
                    );
                    match event.click_count {
                        2 => {
                            model.select_word_at(at);
                            model.selection()
                        }
                        3.. => {
                            model.select_line_at(at);
                            model.selection()
                        }
                        _ => model.click_at_point(
                            x,
                            y,
                            geometry.char_width,
                            geometry.line_height,
                            geometry.scroll_offset,
                            0.0,
                            event.modifiers.shift,
                        ),
                    }
                } else {
                    let at = model.index_at_x(x, geometry.char_width, geometry.scroll_offset);
                    match event.click_count {
                        2 => {
                            model.select_word_at(at);
                            model.selection()
                        }
                        3.. => {
                            model.select_all();
                            model.selection()
                        }
                        _ => model.click_at_x(
                            x,
                            geometry.char_width,
                            geometry.scroll_offset,
                            event.modifiers.shift,
                        ),
                    }
                };
                handler(selection, window, cx);
            });
        }
        // Drag: tombol kiri masih tertekan saat mouse bergerak di
        // dalam field, seleksi diperpanjang dari jangkar klik awal
        // yang host simpan sesudah klik pertama.
        {
            let model = model.clone();
            el = el.on_mouse_move(move |event, window, cx| {
                if geometry.disabled || event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let Some(bounds) = text_bounds.get() else {
                    return;
                };
                let x = (event.position.x - bounds.origin.x).as_f32() - geometry.text_pad;
                let y = (event.position.y - bounds.origin.y).as_f32();
                let mut model = model.clone();
                let selection = if geometry.multiline {
                    model.drag_to_point(
                        x,
                        y,
                        geometry.char_width,
                        geometry.line_height,
                        geometry.scroll_offset,
                        0.0,
                    )
                } else {
                    model.drag_to_x(x, geometry.char_width, geometry.scroll_offset)
                };
                handler(selection, window, cx);
            });
        }
        el
    }
}

impl RenderOnce for TextField {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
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
        let char_width = self.resolved_char_width(&theme);
        let line_height = self.resolved_line_height(&theme);
        let scroll_offset = self.resolved_scroll_offset();
        let multiline = self.multiline;

        let (text_bounds, bounds_recorder) = Self::text_bounds_recorder();

        let text_area = if multiline {
            self.multiline_area(
                &theme,
                bounds_recorder,
                char_width,
                line_height,
                scroll_offset,
            )
        } else {
            self.single_line_area(&theme, bounds_recorder, scroll_offset)
        };

        let mut el = div()
            .id(self.base.id.clone())
            .flex()
            .flex_row()
            .gap(px(theme.spacing.md))
            .rounded(px(theme.radius.md))
            .bg(c.app_bg)
            .border_1()
            .border_color(border)
            .text_size(px(theme.type_scale.body))
            .font_family(font)
            .text_color(c.text)
            .overflow_hidden();
        el = if multiline {
            let el = el.items_stretch().pl(px(theme.spacing.lg));
            match self.height {
                Some(height) => el.h(px(height)),
                // Tanpa tinggi tetap field mengisi ruang fleksibel
                // induk dan boleh menyusut sampai 0 (min_h_0):
                // lantai minimum implisit membuat field meluber
                // keluar wadah sempit dan baris bawahnya terpotong
                // setengah tanpa bisa digulir. Host yang memang
                // butuh lantai memasangnya eksplisit via
                // `.min_height(...)`.
                None => el
                    .flex_1()
                    .min_h_0()
                    .when_some(self.min_height, |el, min_height| el.min_h(px(min_height))),
            }
        } else {
            el.items_center()
                .h(px(self.height.unwrap_or(theme.metrics.input_height)))
                .px(px(theme.spacing.xl))
        };
        let el = el
            .when_some(self.prefix_glyph.clone(), |el, glyph| {
                el.child(
                    div()
                        .flex_none()
                        .when(multiline, |el| el.pt(px(theme.spacing.lg)))
                        .text_color(c.text_muted)
                        .child(glyph),
                )
            })
            .child(text_area)
            .when_some(self.suffix_glyph.clone(), |el, glyph| {
                el.child(
                    div()
                        .flex_none()
                        .when(multiline, |el| el.pt(px(theme.spacing.lg)))
                        .text_color(c.text_muted)
                        .child(glyph),
                )
            });

        let disabled = self.base.disabled;
        let mut el = interactive(self.base, el, Cursor::Text, c.app_bg, c.app_bg);

        if let Some(handler) = self.on_selection_change {
            el = Self::attach_mouse_handlers(
                el,
                handler,
                &self.model,
                text_bounds,
                MouseGeometry {
                    multiline,
                    char_width,
                    line_height,
                    scroll_offset,
                    text_pad: if multiline { theme.spacing.lg } else { 0.0 },
                    disabled,
                },
            );
        }
        el
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teks_tampil_mempertahankan_indentasi() {
        assert_eq!(
            display_text("  \"a\": 1", 4),
            "\u{00a0}\u{00a0}\"a\":\u{00a0}1"
        );
        assert_eq!(display_text("\tx", 2), "\u{00a0}\u{00a0}x");
        assert_eq!(display_text("a\nb", 4), "a\u{00a0}b");
    }

    #[test]
    fn lebar_karakter_bawaan_mono_dan_proporsional() {
        assert!((default_char_width(true, 13.0) - 7.8).abs() < f32::EPSILON);
        assert!((default_char_width(false, 13.0) - 6.5).abs() < f32::EPSILON);
    }
}
