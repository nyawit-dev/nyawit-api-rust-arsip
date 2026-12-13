//! ui: base package desain Nyawit — Material 3 di atas identitas
//! obsidian + electric cyan.
//!
//! Berisi token tema M3 (role warna, tipografi, spacing, radius,
//! state layer), sistem ikon vektor SVG, dan komponen M3 generik
//! (tombol berikon, chip, kartu, text field, tab, switch, checkbox,
//! navigasi rail/drawer, badge, snackbar, dialog). Package ini
//! TIDAK bergantung pada domain/core: fitur yang bergantung
//! padanya, bukan sebaliknya. Katalog: docs/COMPONENTS.md.

pub mod components;
pub mod icons;
pub mod theme;

pub use icons::Icon;
pub use theme::Theme;
