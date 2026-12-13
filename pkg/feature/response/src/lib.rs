//! feature-response: panel response dengan syntax highlighting JSON
//! custom dan toggle pretty/raw.

use std::fmt::Write as _;

use ::ui::components;
use ::ui::Theme;
use domain::highlight::{highlight_json, TokenKind};
use domain::models::ApiResponse;
use gpui::{div, prelude::*, Context, MouseButton, SharedString, Window};

mod ui;

pub struct ResponseView {
    theme: Theme,
    response: Option<ApiResponse>,
    pretty: bool,
}

impl ResponseView {
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            response: None,
            pretty: true,
        }
    }

    pub fn set_response(&mut self, response: &ApiResponse, cx: &mut Context<Self>) {
        self.response = Some(response.clone());
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.response = None;
        cx.notify();
    }

    fn body_lines(&self) -> Vec<Vec<(String, TokenKind)>> {
        let Some(response) = &self.response else {
            return Vec::new();
        };
        let text = if self.pretty {
            response.pretty_body()
        } else {
            response.body.clone()
        };
        if response.is_json() {
            highlight_json(&text)
                .into_iter()
                .flat_map(|token| {
                    // Token bisa mengandung newline (spasi antar token):
                    // pecah per baris agar render per baris rapi.
                    let mut parts = Vec::new();
                    let mut first = true;
                    for piece in token.text.split('\n') {
                        if !first {
                            parts.push(("\n".to_string(), TokenKind::Plain));
                        }
                        if !piece.is_empty() {
                            parts.push((piece.to_string(), token.kind));
                        }
                        first = false;
                    }
                    parts
                })
                .fold(vec![Vec::new()], |mut lines, (text, kind)| {
                    if text == "\n" {
                        lines.push(Vec::new());
                    } else {
                        lines.last_mut().expect("baris").push((text, kind));
                    }
                    lines
                })
        } else {
            text.lines()
                .map(|line| vec![(line.to_string(), TokenKind::Plain)])
                .collect()
        }
    }
}

impl Render for ResponseView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let pretty = self.pretty;
        let mut column = div().flex().flex_col().gap_3().flex_1().child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(ui::section_title(&theme, "Response"))
                .child(
                    components::ghost_button(
                        &theme,
                        "pretty-toggle",
                        if pretty { "Pretty" } else { "Raw" },
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.pretty = !this.pretty;
                            cx.notify();
                        }),
                    ),
                ),
        );

        match &self.response {
            None => {
                column = column.child(ui::response_viewer(
                    &theme,
                    SharedString::from("(belum ada response — tekan Kirim)"),
                ));
            }
            Some(response) => {
                let mut headers = String::new();
                for header in &response.headers {
                    let _ = writeln!(headers, "{}: {}", header.name, header.value);
                }
                column = column.child(ui::response_viewer(
                    &theme,
                    SharedString::from(headers.trim_end().to_string()),
                ));
                let mut body = components::panel(&theme).flex_1().flex().flex_col();
                for line in self.body_lines() {
                    let mut row = div().flex().flex_row();
                    if line.is_empty() {
                        row = row.child(SharedString::from(" "));
                    }
                    for (text, kind) in line {
                        row = row.child(ui::token_span(&theme, text, kind));
                    }
                    body = body.child(row);
                }
                column = column.child(body);
            }
        }
        column
    }
}
