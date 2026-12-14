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
    /// Indeks baris terpilih (dari terbaru); `None` sampai
    /// pengguna benar-benar memilih (tanpa highlight palsu).
    selected: Option<usize>,
    confirm_clear: bool,
    focus: FocusHandle,
}

impl HistoryView {
    pub fn new(theme: Theme, entries: Vec<HistoryEntry>, cx: &mut Context<Self>) -> Self {
        Self {
            theme,
            entries,
            selected: None,
            confirm_clear: false,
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
            "down" if count > 0 => {
                self.selected = Some(match self.selected {
                    Some(index) => (index + 1).min(count - 1),
                    None => 0,
                });
            }
            "up" if count > 0 => {
                self.selected = Some(match self.selected {
                    Some(index) => index.saturating_sub(1),
                    None => 0,
                });
            }
            "enter" => {
                if let Some(entry) = self
                    .selected
                    .and_then(|index| self.entries.iter().rev().nth(index))
                {
                    cx.emit(HistoryEvent::Selected(Box::new(entry.request.clone())));
                }
            }
            "escape" => {
                self.selected = None;
                self.confirm_clear = false;
            }
            _ => return,
        }
        cx.notify();
    }

    pub fn set_entries(&mut self, entries: Vec<HistoryEntry>, cx: &mut Context<Self>) {
        self.entries = entries;
        if self
            .selected
            .is_some_and(|index| index >= self.entries.len().min(15))
        {
            self.selected = None;
        }
        cx.notify();
    }
}

impl EventEmitter<HistoryEvent> for HistoryView {}

impl Render for HistoryView {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        // Tanpa scroll bersarang: drawer yang scroll.
        let mut column = div()
            .flex()
            .flex_col()
            .gap_1()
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
                    .child(ui::section_title(&theme, "Riwayat"))
                    .children((!self.entries.is_empty()).then(|| {
                        components::button_sized(
                            &theme,
                            "history-clear",
                            ButtonVariant::Text,
                            Some(Icon::Trash),
                            "Bersihkan",
                            ::ui::ControlSize::Sm,
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.confirm_clear = true;
                            cx.notify();
                        }))
                    })),
            );
        if self.confirm_clear && !self.entries.is_empty() {
            column = column.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .child(
                        div()
                            .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                            .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                            .text_color(theme.error)
                            .child(gpui::SharedString::from(format!(
                                "Hapus semua {} riwayat?",
                                self.entries.len()
                            ))),
                    )
                    .child(
                        components::button_sized(
                            &theme,
                            "history-clear-confirm",
                            ButtonVariant::Filled,
                            Some(Icon::Trash),
                            "Hapus semua",
                            ::ui::ControlSize::Sm,
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.confirm_clear = false;
                            this.selected = None;
                            cx.emit(HistoryEvent::Clear);
                            cx.notify();
                        })),
                    )
                    .child(
                        components::button_sized(
                            &theme,
                            "history-clear-cancel",
                            ButtonVariant::Text,
                            Some(Icon::Close),
                            "Batal",
                            ::ui::ControlSize::Sm,
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.confirm_clear = false;
                            cx.notify();
                        })),
                    ),
            );
        }
        if self.entries.is_empty() {
            column = column.child(components::empty_state_compact(
                &theme,
                Icon::History,
                "Belum ada riwayat",
                "Request yang dikirim akan muncul di sini.",
            ));
        }
        if self.entries.len() > 15 {
            column = column.child(
                div()
                    .px_2()
                    .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                    .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                    .text_color(theme.text_muted)
                    .child(gpui::SharedString::from(format!(
                        "Menampilkan 15 terakhir dari {} riwayat.",
                        self.entries.len()
                    ))),
            );
        }
        for (index, entry) in self.entries.iter().rev().take(15).enumerate() {
            let url_label = entry
                .request
                .url
                .split("://")
                .nth(1)
                .unwrap_or(&entry.request.url)
                .to_string();
            let name = entry.request.name.trim();
            let label = if name.is_empty() || name == entry.request.url {
                url_label
            } else {
                format!("{name} · {url_label}")
            };
            // `at` berbentuk "YYYY-MM-DD HH:MM:SS": tampilkan jam.
            let time = entry
                .at
                .split_once(' ')
                .map_or(entry.at.as_str(), |(_, rest)| rest)
                .chars()
                .take(5)
                .collect::<String>();
            let meta = format!("{time} · {} ms", entry.duration_ms);
            let tooltip = format!(
                "{} {}\n{} · {} ms · status {}",
                entry.request.method, entry.request.url, entry.at, entry.duration_ms, entry.status
            );
            let request = entry.request.clone();
            column = column.child(
                components::with_tooltip(
                    ui::history_row(
                        &theme,
                        ("history", index),
                        &entry.request.method.to_string(),
                        label,
                        meta,
                        entry.status,
                        self.selected == Some(index),
                    ),
                    &theme,
                    tooltip,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.selected = Some(index);
                        cx.emit(HistoryEvent::Selected(Box::new(request.clone())));
                        cx.notify();
                    }),
                ),
            );
        }
        column
    }
}

impl ::ui::ThemedView for HistoryView {
    fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }
}
