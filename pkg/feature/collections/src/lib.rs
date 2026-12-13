//! feature-collections: sidebar pohon collection -> request.
//!
//! Fitur adalah entity GPUI sendiri; komunikasi ke shell lewat
//! event `CollectionsEvent::Selected`, bukan callback acak.

use ::ui::components;
use ::ui::theme::font;
use ::ui::Theme;
use domain::models::{ApiRequest, Collection};
use gpui::{
    div, prelude::*, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, Window,
};

mod ui;

pub enum CollectionsEvent {
    Selected(Box<ApiRequest>),
    ImportPostman(String),
}

pub struct CollectionsView {
    theme: Theme,
    collections: Vec<Collection>,
    import_path: String,
    import_active: bool,
    focus: FocusHandle,
}

impl CollectionsView {
    pub fn new(theme: Theme, collections: Vec<Collection>, cx: &mut Context<Self>) -> Self {
        Self {
            theme,
            collections,
            import_path: String::new(),
            import_active: false,
            focus: cx.focus_handle(),
        }
    }

    pub fn set_collections(&mut self, collections: Vec<Collection>, cx: &mut Context<Self>) {
        self.collections = collections;
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.import_active {
            return;
        }
        match event.keystroke.key.as_str() {
            "backspace" => {
                self.import_path.pop();
            }
            "enter" => {
                if !self.import_path.trim().is_empty() {
                    cx.emit(CollectionsEvent::ImportPostman(
                        self.import_path.trim().to_string(),
                    ));
                }
            }
            "escape" => self.import_active = false,
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    if !event.keystroke.modifiers.control && !event.keystroke.modifiers.platform {
                        self.import_path.push_str(text);
                    }
                }
            }
        }
        cx.notify();
    }
}

impl EventEmitter<CollectionsEvent> for CollectionsView {}

impl Render for CollectionsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let mut sidebar = div()
            .flex()
            .flex_col()
            .gap_2()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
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
                                cx.emit(CollectionsEvent::Selected(Box::new(req)));
                            }
                            cx.notify();
                        }),
                    ),
                );
            }
        }
        sidebar = sidebar
            .child(components::text_field(
                &theme,
                "import-path",
                "Import Postman: path file .json lalu Enter",
                &self.import_path.clone(),
                self.import_active,
                true,
            ))
            .child(
                components::ghost_button(&theme, "import-button", "Import").on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        if this.import_path.trim().is_empty() {
                            this.import_active = true;
                            window.focus(&this.focus, cx);
                        } else {
                            cx.emit(CollectionsEvent::ImportPostman(
                                this.import_path.trim().to_string(),
                            ));
                        }
                        cx.notify();
                    }),
                ),
            );
        sidebar
    }
}
