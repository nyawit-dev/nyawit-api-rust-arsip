//! feature-collections: sidebar pohon collection -> request.
//!
//! Fitur adalah entity GPUI sendiri; komunikasi ke shell lewat
//! event `CollectionsEvent::Selected`, bukan callback acak.

use ::ui::theme::font;
use ::ui::Theme;
use domain::models::{ApiRequest, Collection};
use gpui::{div, prelude::*, px, Context, EventEmitter, MouseButton, Window};

mod ui;

pub enum CollectionsEvent {
    Selected(ApiRequest),
}

pub struct CollectionsView {
    theme: Theme,
    collections: Vec<Collection>,
}

impl CollectionsView {
    pub fn new(theme: Theme, collections: Vec<Collection>) -> Self {
        Self { theme, collections }
    }
}

impl EventEmitter<CollectionsEvent> for CollectionsView {}

impl Render for CollectionsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let mut sidebar = div()
            .w(px(260.))
            .h_full()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .bg(theme.mantle)
            .border_r_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_lg()
                    .text_color(theme.accent)
                    .font_family(font::SANS)
                    .child("Nyawit API"),
            )
            .child(ui::section_title(&theme, "Collections"));
        if self.collections.is_empty() {
            sidebar = sidebar.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("(belum ada collection tersimpan)"),
            );
        }
        for (ci, collection) in self.collections.iter().enumerate() {
            sidebar = sidebar.child(ui::tree_item(
                &theme,
                ("collection", ci),
                None,
                collection.name.clone(),
                false,
            ));
            for (ri, request) in collection.requests.iter().enumerate() {
                let label = request.name.clone();
                let method_label = request.method.to_string();
                sidebar = sidebar.child(
                    ui::tree_item(
                        &theme,
                        ("request", ci * 1000 + ri),
                        Some(&method_label),
                        label,
                        false,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(req) = this
                                .collections
                                .get(ci)
                                .and_then(|c| c.requests.get(ri))
                                .cloned()
                            {
                                cx.emit(CollectionsEvent::Selected(req));
                            }
                            cx.notify();
                        }),
                    ),
                );
            }
        }
        sidebar
    }
}
