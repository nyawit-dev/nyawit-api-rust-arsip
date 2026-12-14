//! feature-history: daftar riwayat request, klik untuk memuat ulang,
//! tombol bersihkan. Shell yang menyentuh storage lewat event.

use ::ui::components::{self, ButtonVariant};
use ::ui::Icon;
use ::ui::Theme;
use domain::models::{ApiRequest, HistoryEntry};
use gpui::{
    div, prelude::*, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, Window,
};

mod ui;

pub enum HistoryEvent {
    Selected(Box<ApiRequest>),
    Clear,
}

pub struct HistoryView {
    theme: Theme,
    entries: Vec<HistoryEntry>,
    selected: usize,
    focus: FocusHandle,
}

impl HistoryView {
    /// Ganti style tema live dari shell (Settings): tema baru
    /// membawa palet + kontrak komponen style terpilih.
    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    pub fn new(theme: Theme, entries: Vec<HistoryEntry>, cx: &mut Context<Self>) -> Self {
        Self {
            theme,
            entries,
            selected: 0,
            focus: cx.focus_handle(),
        }
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// Panah atas/bawah memilih, Enter memuat request riwayat.
    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let count = self.entries.len().min(15);
        match event.keystroke.key.as_str() {
            "down" if count > 0 => self.selected = (self.selected + 1).min(count - 1),
            "up" => self.selected = self.selected.saturating_sub(1),
            "enter" => {
                if let Some(entry) = self.entries.iter().rev().nth(self.selected) {
                    cx.emit(HistoryEvent::Selected(Box::new(entry.request.clone())));
                }
            }
            _ => return,
        }
        cx.notify();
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
        let mut column = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_2()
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
            column = column.child(components::empty_state(
                &theme,
                Icon::History,
                "Riwayat kosong",
                "Request yang dikirim akan muncul di sini.",
            ));
        }
        for (index, entry) in self.entries.iter().rev().take(15).enumerate() {
            // Label penuh; pemotongan visual (truncate) di
            // baris + tooltip URL utuh.
            let label = entry
                .request
                .url
                .split("://")
                .nth(1)
                .unwrap_or(&entry.request.url)
                .to_string();
            let full_url = entry.request.url.clone();
            let request = entry.request.clone();
            column = column.child(
                components::with_tooltip(
                    ui::history_row(
                        &theme,
                        ("history", index),
                        &entry.request.method.to_string(),
                        label,
                        entry.status,
                        index == self.selected,
                    ),
                    &theme,
                    full_url,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |_, _, _, cx| {
                        cx.emit(HistoryEvent::Selected(Box::new(request.clone())));
                    }),
                ),
            );
        }
        components::scroll_area("history-scroll", 520., column)
    }
}
