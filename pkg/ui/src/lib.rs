//! ui: base package desain Nyawit — sistem style komponen
//! seperti launcher-tv di atas GPUI.
//!
//! Berisi kontrak `ThemeStyle` + registry 6 style (Material3
//! obsidian/cyan, Glass, Brutalist, Soft, Terminal,
//! `MinimalLight`) yang masing-masing punya bahasa komponen
//! sendiri (bentuk/border/shadow/tab/nav/field/backdrop/
//! tipografi, bukan hanya warna), token warna per style, sistem
//! ikon vektor SVG khas pelepah sawit, primitif overlay
//! dropdown/popover (`overlay_menu`, tidak menggeser layout),
//! breakpoint responsif, dan komponen bersama yang men-dispatch ke
//! kontrak style aktif. Package ini TIDAK bergantung pada
//! domain/core: fitur yang bergantung padanya, bukan sebaliknya.
//! Katalog: docs/COMPONENTS.md.

pub mod component;
pub mod components;
pub mod icons;
pub mod style;
pub mod textedit;
pub mod theme;

pub use components::{
    ellipsis, fade_slide_in, menu_item, menu_item_danger, menu_panel, menu_separator,
    overlay_in_place, overlay_menu, overlay_menu_at, overlay_menu_with_offset, select_trigger,
    truncated_label, Breakpoint, OverlayPlacement,
};
pub use icons::Icon;
pub use style::{all_styles, style_of, NavPlacement, StyleId, StyleTokens, ThemeStyle};
pub use textedit::{apply_text_key, TextCursor, TextKeyOutcome};
pub use theme::{resolve_accent, AccentPreset, Theme, ACCENT_PRESETS};

pub use component::{
    Button, Chip, Component, EmptyState, Field, NavRailItem, SectionTitle, ThemedView,
};
