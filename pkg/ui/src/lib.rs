//! ui: base package desain Nyawit — sistem style komponen
//! seperti launcher-tv di atas GPUI.
//!
//! Berisi kontrak `ThemeStyle` + registry 6 style (Material3
//! obsidian/cyan, Glass, Brutalist, Soft, Terminal,
//! `MinimalLight`) yang masing-masing punya bahasa komponen
//! sendiri (bentuk/border/shadow/tab/nav/field/backdrop/
//! tipografi, bukan hanya warna), token warna per style, sistem
//! ikon vektor SVG, dan komponen bersama yang men-dispatch ke
//! kontrak style aktif. Package ini TIDAK bergantung pada
//! domain/core: fitur yang bergantung padanya, bukan sebaliknya.
//! Katalog: docs/COMPONENTS.md.

pub mod components;
pub mod icons;
pub mod style;
pub mod textedit;
pub mod theme;

pub use icons::Icon;
pub use style::{all_styles, style_of, NavPlacement, StyleId, StyleTokens, ThemeStyle};
pub use textedit::TextCursor;
pub use theme::Theme;
