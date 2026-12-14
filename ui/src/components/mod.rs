//! Komponen Voyager-like: setiap komponen adalah struct dengan builder
//! dan implementasi `RenderOnce`, membawa keadaan bersama yang sama
//! (hover, active, focus lewat `tab_index`, disabled, selected, cursor,
//! tooltip) dan membaca token dari [`crate::Theme`].

mod base;
mod button;
mod chip_badge;
mod dialog;
mod menu;
mod misc;
mod tab_tree;
mod text_field;
mod toggle;

pub use base::{
    set_tooltips_suppressed, tooltips_suppressed, transparent, Base, ClickHandler, Cursor,
    FocusRing, Tone,
};
pub use button::{Button, ButtonSize, ButtonVariant, IconButton};
pub use chip_badge::{Badge, Chip};
pub use dialog::Dialog;
pub use menu::{Menu, MenuAnchor, MenuItem};
pub use misc::{Divider, DividerOrientation, EmptyState, KvRow};
pub use tab_tree::{is_chevron_glyph, is_method_glyph, Tab, TreeRow, TREE_ROW_METHOD_WIDTH};
pub use text_field::{SelectionChangeHandler, TextField};
pub use toggle::{Checkbox, Switch};
