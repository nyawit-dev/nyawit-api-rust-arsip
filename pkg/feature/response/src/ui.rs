//! UI khas fitur response: judul berikon + viewer kartu style aktif.

use ::ui::components::{self, CardVariant};
use ::ui::theme::font;
use ::ui::{Icon, Theme};
use domain::highlight::TokenKind;
use gpui::{div, prelude::*, rgb, SharedString};

pub fn section_title(theme: &Theme, label: &str) -> gpui::Div {
    components::section_title(theme, Icon::Layers, label)
}

/// Viewer response: kartu outlined mono yang mengisi ruang
/// tersisa; isi panjang scroll horizontal+vertikal di dalam
/// kartu (bukan meluber), tinggi dibatasi agar panel lain
/// tetap terlihat di jendela pendek.
pub fn response_viewer(
    theme: &Theme,
    id: &'static str,
    text: SharedString,
    known_vars: &[String],
) -> gpui::Div {
    div().flex_1().min_w_0().w_full().child(
        components::card(theme, CardVariant::Outlined)
            .id(id)
            .w_full()
            .max_h(gpui::px(420.))
            .overflow_scroll()
            .whitespace_nowrap()
            .font_family(font::MONO)
            .text_sm()
            .text_color(theme.on_surface)
            .child(::ui::highlighted_text(theme, text, known_vars)),
    )
}

/// Satu token JSON berwarna sesuai jenisnya; `{{variabel}}`
/// di dalam token menimpa warna token (hijau ter-resolve,
/// merah belum terdefinisi).
pub fn token_span(
    theme: &Theme,
    text: String,
    kind: TokenKind,
    known_vars: &[String],
    selection: Option<std::ops::Range<usize>>,
) -> gpui::Div {
    let color = match kind {
        TokenKind::Key => theme.primary,
        TokenKind::String => theme.success,
        TokenKind::Number => theme.warning,
        TokenKind::Keyword => rgb(0xa8_55_f7),
        TokenKind::Punctuation => theme.on_surface_variant,
        TokenKind::Plain => theme.on_surface,
    };
    div()
        .flex_shrink_0()
        .whitespace_nowrap()
        .font_family(font::MONO)
        .text_size(theme.text(::ui::theme::typography::BODY_MEDIUM))
        .line_height(theme.line(::ui::theme::typography::BODY_MEDIUM))
        .text_color(color)
        .child(::ui::highlighted_text_selected(
            theme,
            text,
            Some(known_vars),
            selection,
        ))
}

/// Tombol ikon ringkas 28px untuk toolbar response satu baris
/// (icon button bersama 40px terlalu lebar/tinggi di sini);
/// radius/hover mengikuti token style aktif, label aksi ada
/// di tooltip.
pub fn toolbar_icon(
    theme: &Theme,
    id: &'static str,
    icon_kind: Icon,
    tooltip: &str,
    selected: bool,
) -> gpui::Stateful<gpui::Div> {
    let tokens = theme.tokens();
    let (bg, fg) = if selected {
        (theme.secondary_container, theme.on_secondary_container)
    } else {
        (theme.surface_container_low, theme.on_surface_variant)
    };
    let hover = ::ui::theme::mix(bg, fg, ::ui::theme::state_layer::HOVER);
    components::with_tooltip(
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .size(gpui::px(28.))
            .rounded(gpui::px(tokens.radius_chip))
            .bg(bg)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(::ui::icons::icon(
                icon_kind,
                ::ui::icons::icon_size::SMALL,
                fg,
            )),
        theme,
        tooltip,
    )
}

/// Pilihan mode body ringkas (Pretty/Raw/...) setinggi toolbar:
/// teks kecil, terpilih berlatar secondary-container.
pub fn mode_tab(
    theme: &Theme,
    id: String,
    label: &str,
    selected: bool,
) -> gpui::Stateful<gpui::Div> {
    let tokens = theme.tokens();
    let (bg, fg) = if selected {
        (theme.secondary_container, theme.on_secondary_container)
    } else {
        (theme.surface_container_low, theme.on_surface_variant)
    };
    let hover = ::ui::theme::mix(bg, fg, ::ui::theme::state_layer::HOVER);
    div()
        .id(id)
        .flex()
        .items_center()
        .flex_none()
        .h(gpui::px(28.))
        .px_2()
        .rounded(gpui::px(tokens.radius_chip))
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(
            div()
                .truncate()
                .font_family(tokens.label_font())
                .text_size(theme.text(::ui::theme::typography::LABEL_MEDIUM))
                .line_height(theme.line(::ui::theme::typography::LABEL_MEDIUM))
                .text_color(fg)
                .child(SharedString::from(tokens.transform_label(label))),
        )
}

/// Pencarian body ringkas di toolbar: lebar menyusut (truncate)
/// di panel sempit alih-alih mendorong aksi ke baris kedua.
pub fn search_input(
    theme: &Theme,
    id: &'static str,
    value: &str,
    active: bool,
    cursor: Option<::ui::TextCursor>,
    text_bounds: &std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
) -> gpui::Stateful<gpui::Div> {
    let tokens = theme.tokens();
    let shown = if value.is_empty() {
        "Cari di body".to_string()
    } else {
        value.to_string()
    };
    let selection = cursor.and_then(|cursor| cursor.selection().map(|(a, b)| a..b));
    let caret_left = cursor.map(|cursor| {
        let pos = cursor.caret.min(value.len());
        let col = value[..pos].chars().count();
        let char_width = ::ui::mono_char_width(
            f32::from(::ui::theme::typography::BODY_SMALL.size) * theme.scale,
        );
        #[allow(clippy::cast_precision_loss)]
        let left = col as f32 * char_width;
        match text_bounds.get() {
            Some(bounds) => left.min((f32::from(bounds.size.width) - 2.).max(0.)),
            None => left,
        }
    });
    let bounds_cell = text_bounds.clone();
    let mut text_div = div()
        .relative()
        .flex_1()
        .min_w_0()
        .truncate()
        .whitespace_nowrap()
        .font_family(font::MONO)
        .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
        .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
        .text_color(if value.is_empty() {
            theme.on_surface_variant
        } else {
            theme.on_surface
        })
        .child(
            gpui::canvas(
                move |bounds, _, _| bounds_cell.set(Some(bounds)),
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .child(::ui::highlighted_text_selected(
            theme, shown, None, selection,
        ));
    if let Some(left) = caret_left {
        text_div = text_div.child(
            div()
                .absolute()
                .left(gpui::px(left))
                .top(gpui::px(0.))
                .w(gpui::px(2.))
                .h(theme.line(::ui::theme::typography::BODY_SMALL))
                .bg(theme.primary),
        );
    }
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_1()
        .flex_shrink(1.)
        .min_w(gpui::px(72.))
        .w(gpui::px(160.))
        .h(gpui::px(28.))
        .px_2()
        .rounded(gpui::px(tokens.radius_field))
        .border_1()
        .border_color(if active {
            theme.primary
        } else {
            theme.outline_variant
        })
        .bg(theme.surface_container_low)
        .cursor_text()
        .child(::ui::icons::icon(
            Icon::Search,
            ::ui::icons::icon_size::SMALL,
            theme.on_surface_variant,
        ))
        .child(text_div)
}
