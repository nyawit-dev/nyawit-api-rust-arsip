//! feature-history: daftar riwayat request, klik untuk memuat ulang,
//! tombol bersihkan. Shell yang menyentuh storage lewat event.

use ::ui::components::{self, ButtonVariant};
use ::ui::Icon;
use ::ui::Theme;
use domain::models::{ApiRequest, HistoryEntry};
use gpui::{div, prelude::*, Context, EventEmitter, MouseButton, Window};

mod ui;

pub enum HistoryEvent {
    Selected(Box<ApiRequest>),
    Clear,
}

pub struct HistoryView {
    theme: Theme,
    entries: Vec<HistoryEntry>,
}

impl HistoryView {
    /// Ganti style tema live dari shell (Settings): tema baru
    /// membawa palet + kontrak komponen style terpilih.
    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    pub fn new(theme: Theme, entries: Vec<HistoryEntry>) -> Self {
        Self { theme, entries }
    }

    pub fn set_entries(&mut self, entries: Vec<HistoryEntry>, cx: &mut Context<Self>) {
        self.entries = entries;
        cx.notify();
    }
}

impl EventEmitter<HistoryEvent> for HistoryView {}

impl Render for HistoryView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let mut column = div().flex().flex_col().gap_2().child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(ui::section_title(&theme, "History"))
                .child(
                    components::button(
                        &theme,
                        "history-clear",
                        ButtonVariant::Text,
                        Some(Icon::Trash),
                        "Bersihkan",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| cx.emit(HistoryEvent::Clear)),
                    ),
                ),
        );
        if self.entries.is_empty() {
            column = column.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("(riwayat kosong)"),
            );
        }
        for (index, entry) in self.entries.iter().rev().take(15).enumerate() {
            let label = entry
                .request
                .url
                .split("://")
                .nth(1)
                .unwrap_or(&entry.request.url)
                .chars()
                .take(28)
                .collect::<String>();
            let request = entry.request.clone();
            column = column.child(
                ui::history_row(
                    &theme,
                    ("history", index),
                    &entry.request.method.to_string(),
                    label,
                    entry.status,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |_, _, _, cx| {
                        cx.emit(HistoryEvent::Selected(Box::new(request.clone())));
                    }),
                ),
            );
        }
        column
    }
}
