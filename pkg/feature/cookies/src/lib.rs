//! feature-cookies: cookie jar per domain — daftar, tambah manual,
//! hapus per cookie, bersihkan semua. Shell yang menyentuh storage
//! lewat event; cookie dari response disimpan core otomatis.

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::{apply_text_key, Icon, TextCursor, TextKeyOutcome, Theme};
use domain::cookies::{Cookie, CookieJar};
use gpui::{
    div, prelude::*, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, Window,
};

mod ui;

pub enum CookiesEvent {
    /// Jar berubah (tambah/hapus/bersihkan); shell menyimpan ke disk.
    Changed(Box<CookieJar>),
}

pub struct CookiesView {
    theme: Theme,
    jar: CookieJar,
    add_text: String,
    add_active: bool,
    cursor: TextCursor,
    focus: FocusHandle,
}

impl CookiesView {
    pub fn new(theme: Theme, jar: CookieJar, cx: &mut Context<Self>) -> Self {
        Self {
            theme,
            jar,
            add_text: String::new(),
            add_active: false,
            cursor: TextCursor::default(),
            focus: cx.focus_handle(),
        }
    }

    pub fn set_jar(&mut self, jar: CookieJar, cx: &mut Context<Self>) {
        self.jar = jar;
        cx.notify();
    }

    fn emit_changed(&self, cx: &mut Context<Self>) {
        cx.emit(CookiesEvent::Changed(Box::new(self.jar.clone())));
    }

    /// Format tambah: `domain nama=nilai` atau `domain nama=nilai /path`.
    fn submit_add(&mut self, cx: &mut Context<Self>) {
        let parts: Vec<&str> = self.add_text.split_whitespace().collect();
        if parts.len() >= 2 {
            if let Some((name, value)) = parts[1].split_once('=') {
                let mut cookie = Cookie::new(name, value, parts[0]);
                if let Some(path) = parts.get(2) {
                    cookie.path = (*path).to_string();
                }
                self.jar.upsert(cookie);
                self.add_text.clear();
                self.emit_changed(cx);
            }
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.add_active {
            return;
        }
        let mut cursor = self.cursor;
        let outcome = apply_text_key(&mut self.add_text, &mut cursor, event, false, cx);
        self.cursor = cursor;
        match outcome {
            TextKeyOutcome::Submit => self.submit_add(cx),
            TextKeyOutcome::Escape => self.add_active = false,
            _ => {}
        }
        cx.notify();
    }
}

impl EventEmitter<CookiesEvent> for CookiesView {}

impl Render for CookiesView {
    #[allow(clippy::too_many_lines)]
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
                    .child(ui::section_title(&theme, "Cookies"))
                    .child(
                        components::button(
                            &theme,
                            "cookies-clear",
                            ButtonVariant::Text,
                            Some(Icon::Trash),
                            "Bersihkan",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.jar.clear(None);
                                this.emit_changed(cx);
                                cx.notify();
                            }),
                        ),
                    ),
            );
        if self.jar.cookies.is_empty() {
            column = column.child(components::empty_state(
                &theme,
                Icon::Cookie,
                "Tidak ada cookie",
                "Cookie dari response tersimpan otomatis per domain.",
            ));
        }
        let mut list = div().flex().flex_col().gap_2().w_full().min_w_0();
        for (index, cookie) in self.jar.cookies.iter().enumerate() {
            let label = format!(
                "{} {} {}={}",
                cookie.domain,
                cookie.path,
                cookie.name,
                cookie.value.chars().take(24).collect::<String>()
            );
            let flags = format!(
                "{}{}",
                if cookie.secure { "Secure " } else { "" },
                if cookie.http_only { "HttpOnly" } else { "" }
            );
            list = list.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .w_full()
                    .min_w_0()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(ui::cookie_row(&theme, label, &flags)),
                    )
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            ("cookie-delete", index),
                            Icon::Trash,
                            "Hapus cookie",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if index < this.jar.cookies.len() {
                                    this.jar.cookies.remove(index);
                                    this.emit_changed(cx);
                                }
                                cx.notify();
                            }),
                        ),
                    ),
            );
        }
        let add_display = if self.add_active {
            self.cursor.render_marked(&self.add_text)
        } else {
            self.add_text.clone()
        };
        column
            .child(components::scroll_area("cookies-scroll", 420., list))
            .child(
                components::outlined_text_field(&theme, "cookie-add", &{
                    let mut spec =
                        TextField::new("Tambah cookie", &add_display, self.add_active);
                    spec.leading = Some(Icon::Cookie);
                    spec.compact = true;
                    spec.supporting = Some("domain nama=nilai [/path] lalu Enter");
                    spec
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.add_active = true;
                        this.cursor = TextCursor::at_end(&this.add_text);
                        window.focus(&this.focus, cx);
                        cx.notify();
                    }),
                ),
            )
    }
}

impl ::ui::ThemedView for CookiesView {
    fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }
}
