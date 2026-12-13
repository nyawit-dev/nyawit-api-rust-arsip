//! ui: base package desain Nyawit.
//!
//! Berisi token tema (warna, tipografi, spacing, radius) mengikuti
//! DESIGN.md nyawit-api — obsidian + electric cyan — dan komponen
//! GPUI custom (tombol, input, badge method, tab, panel, tree,
//! status bar). Package ini TIDAK bergantung pada domain/core:
//! fitur yang bergantung padanya, bukan sebaliknya.

pub mod components;
pub mod theme;

pub use theme::Theme;
