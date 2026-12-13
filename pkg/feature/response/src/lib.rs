//! feature-response: panel response (header + body) mono.

use std::fmt::Write as _;

use ::ui::Theme;
use domain::models::ApiResponse;
use gpui::{div, prelude::*, Context, SharedString, Window};

mod ui;

pub struct ResponseView {
    theme: Theme,
    text: SharedString,
}

impl ResponseView {
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            text: String::new().into(),
        }
    }

    pub fn set_response(&mut self, response: &ApiResponse, cx: &mut Context<Self>) {
        let mut text = String::new();
        for header in &response.headers {
            let _ = writeln!(text, "{}: {}", header.name, header.value);
        }
        text.push('\n');
        text.push_str(&response.pretty_body());
        self.text = text.into();
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.text = String::new().into();
        cx.notify();
    }
}

impl Render for ResponseView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .child(ui::section_title(&theme, "Response"))
            .child(ui::response_viewer(&theme, self.text.clone()))
    }
}
