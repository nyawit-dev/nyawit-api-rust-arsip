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
/// kartu (satu-satunya scroll di region ini, tanpa cap tinggi
/// tetap yang menyisakan ruang mati).
pub fn response_viewer(
    theme: &Theme,
    id: &'static str,
    text: SharedString,
    known_vars: &[String],
) -> gpui::Div {
    div().flex_1().min_h_0().min_w_0().w_full().flex().child(
        components::card(theme, CardVariant::Outlined)
            .id(id)
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_scroll()
            .whitespace_nowrap()
            .font_family(font::MONO)
            .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
            .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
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

/// Tombol ikon toolbar response: icon-button bersama pkg/ui
/// (state hover/active/focus/disabled dari kontrak style);
/// `selected` = varian tonal, `disabled` redup tanpa
/// hover/cursor dan tooltip menjelaskan alasannya.
pub fn toolbar_icon(
    theme: &Theme,
    id: &'static str,
    icon_kind: Icon,
    tooltip: &str,
    selected: bool,
    disabled: bool,
) -> gpui::Stateful<gpui::Div> {
    let tooltip = if disabled {
        format!("{tooltip} (belum ada response)")
    } else {
        tooltip.to_string()
    };
    components::with_tooltip(
        components::icon_button_sized(
            theme,
            id,
            icon_kind,
            if selected {
                components::IconButtonVariant::Tonal
            } else {
                components::IconButtonVariant::Standard
            },
            selected,
            ::ui::ControlSize::Md,
            disabled,
        ),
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
    disabled: bool,
) -> gpui::Stateful<gpui::Div> {
    let tokens = theme.tokens();
    let (bg, fg) = if selected {
        (theme.secondary_container, theme.on_secondary_container)
    } else {
        (theme.surface_container_low, theme.on_surface_variant)
    };
    let hover = ::ui::theme::mix(bg, fg, ::ui::theme::state_layer::HOVER);
    let pressed = ::ui::theme::mix(bg, fg, ::ui::theme::state_layer::PRESSED);
    let mut tab = div()
        .id(id)
        .flex()
        .items_center()
        .flex_none()
        .h(gpui::px(tokens.density.chip_h))
        .px_2()
        .rounded(gpui::px(tokens.radius_chip))
        .border_1()
        .border_color(gpui::Rgba {
            r: 0.,
            g: 0.,
            b: 0.,
            a: 0.,
        })
        .bg(bg);
    if !disabled {
        tab = tab
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed));
    }
    let tab = ::ui::focusable(tab, theme, bg, fg, disabled);
    tab.child(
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
    disabled: bool,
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
    let mut input = div()
        .id(id)
        .flex()
        .items_center()
        .gap_1()
        .flex_shrink(1.)
        .min_w(gpui::px(72.))
        .w(gpui::px(160.))
        .h(gpui::px(24.))
        .px_2()
        .rounded(gpui::px(tokens.radius_field))
        .border_1()
        .border_color(if active {
            theme.primary
        } else {
            theme.outline_variant
        })
        .bg(theme.surface_container_low);
    if disabled {
        input = input.opacity(0.45);
    } else {
        input = input.cursor_text();
    }
    input
        .child(::ui::icons::icon(
            Icon::Search,
            ::ui::icons::icon_size::SMALL,
            theme.on_surface_variant,
        ))
        .child(text_div)
}
