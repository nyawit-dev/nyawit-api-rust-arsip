//! Crate UI Nyawit API, dibangun dari nol di atas GPUI 0.3.
//!
//! Tiga lapisan:
//! - [`theme`]: token Option A "Hutan Malam" (hijau-obsidian berlapis,
//!   aksen cyan-green, variabel amber) dalam struct [`Theme`] yang bisa
//!   ditukar; komponen tidak pernah menyebut warna mentah.
//! - [`model`]: model murni tanpa GPUI (seleksi/caret teks, tokenizer
//!   variabel `{{var}}` ter-resolve/tidak) yang bisa diuji tanpa jendela.
//! - [`components`]: primitif Voyager-like berbentuk struct + builder
//!   dengan keadaan lengkap: hover, active, focus lewat `tab_index`,
//!   disabled, selected, cursor, dan tooltip.
//!
//! Densitas desktop terukur hidup di [`Metrics::DESKTOP`]: tombol 28,
//! tombol ikon 24, input 30, baris pohon 27, tab 34, item menu 28,
//! title bar 36, status bar 28; huruf 11/12/13/14/16/18, spasi
//! 2/3/4/6/8/10/12/16, radius 4/6/8.

pub mod components;
pub mod model;
pub mod theme;

pub use components::{
    is_chevron_glyph, is_method_glyph, set_tooltips_suppressed, tooltips_suppressed, Badge, Base,
    Button, ButtonSize, ButtonVariant, Checkbox, Chip, ClickHandler, Cursor, Dialog, Divider,
    DividerOrientation, EmptyState, FocusRing, IconButton, KvRow, Menu, MenuAnchor, MenuItem,
    SelectionChangeHandler, Switch, Tab, TextField, Tone, TreeRow, TREE_ROW_METHOD_WIDTH,
};
pub use model::{
    clamp_scroll_offset, scroll_offset_to_reveal, tokenize_variables, tokenize_with_known,
    CaretPosition, Segment, Selection, SelectionSpan, TextFieldModel,
};
pub use theme::{ColorTokens, Metrics, Radius, Spacing, Theme, TypeScale, BASE_FONT_SIZE};
