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

/// Field form tambah cookie yang sedang aktif.
#[derive(Clone, Copy, PartialEq)]
enum AddField {
    Domain,
    Name,
    Value,
    Path,
}

pub struct CookiesView {
    theme: Theme,
    jar: CookieJar,
    add_domain: String,
    add_name: String,
    add_value: String,
    add_path: String,
    add_field: Option<AddField>,
    add_error: Option<String>,
    confirm_clear: bool,
    cursor: TextCursor,
    focus: FocusHandle,
}

impl CookiesView {
    pub fn new(theme: Theme, jar: CookieJar, cx: &mut Context<Self>) -> Self {
        Self {
            theme,
            jar,
            add_domain: String::new(),
            add_name: String::new(),
            add_value: String::new(),
            add_path: "/".to_string(),
            add_field: None,
            add_error: None,
            confirm_clear: false,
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

    fn add_text_mut(&mut self, field: AddField) -> &mut String {
        match field {
            AddField::Domain => &mut self.add_domain,
            AddField::Name => &mut self.add_name,
            AddField::Value => &mut self.add_value,
            AddField::Path => &mut self.add_path,
        }
    }

    fn focus_add_field(&mut self, field: AddField, window: &mut Window, cx: &mut Context<Self>) {
        self.add_field = Some(field);
        let text = self.add_text_mut(field).clone();
        self.cursor = TextCursor::at_end(&text);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Tambah cookie dari field terpisah (domain/nama/nilai/path).
    /// Invalid menampilkan galat, tidak gagal diam-diam; event
    /// `Changed` sama seperti sebelumnya.
    fn submit_add(&mut self, cx: &mut Context<Self>) {
        match build_cookie(
            &self.add_domain,
            &self.add_name,
            &self.add_value,
            &self.add_path,
        ) {
            Ok(cookie) => {
                self.jar.upsert(cookie);
                self.add_name.clear();
                self.add_value.clear();
                self.add_error = None;
                self.emit_changed(cx);
            }
            Err(error) => self.add_error = Some(error),
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.add_field else {
            return;
        };
        let mut cursor = self.cursor;
        let outcome = {
            let target = self.add_text_mut(field);
            apply_text_key(target, &mut cursor, event, false, cx)
        };
        self.cursor = cursor;
        self.add_error = None;
        match outcome {
            TextKeyOutcome::Submit => self.submit_add(cx),
            TextKeyOutcome::Escape => self.add_field = None,
            _ => {}
        }
        cx.notify();
    }
}

/// Validasi murni form tambah cookie (dites langsung).
fn build_cookie(domain: &str, name: &str, value: &str, path: &str) -> Result<Cookie, String> {
    let domain = domain.trim();
    let name = name.trim();
    if domain.is_empty() {
        return Err("Domain cookie wajib diisi, mis. example.com.".to_string());
    }
    if name.is_empty() {
        return Err("Nama cookie wajib diisi.".to_string());
    }
    let path = path.trim();
    let path = if path.is_empty() { "/" } else { path };
    if !path.starts_with('/') {
        return Err("Path cookie harus diawali /, mis. / atau /api.".to_string());
    }
    let mut cookie = Cookie::new(name, value.trim(), domain);
    cookie.path = path.to_string();
    Ok(cookie)
}

impl EventEmitter<CookiesEvent> for CookiesView {}

impl Render for CookiesView {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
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
                    .child(ui::section_title(&theme, "Cookie"))
                    .children((!self.jar.cookies.is_empty()).then(|| {
                        components::button_sized(
                            &theme,
                            "cookies-clear",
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
        if self.confirm_clear && !self.jar.cookies.is_empty() {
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
                                "Hapus semua {} cookie?",
                                self.jar.cookies.len()
                            ))),
                    )
                    .child(
                        components::button_sized(
                            &theme,
                            "cookies-clear-confirm",
                            ButtonVariant::Filled,
                            Some(Icon::Trash),
                            "Hapus semua",
                            ::ui::ControlSize::Sm,
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.confirm_clear = false;
                            this.jar.clear(None);
                            this.emit_changed(cx);
                            cx.notify();
                        })),
                    )
                    .child(
                        components::button_sized(
                            &theme,
                            "cookies-clear-cancel",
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
        if self.jar.cookies.is_empty() {
            column = column.child(components::empty_state_compact(
                &theme,
                Icon::Cookie,
                "Belum ada cookie",
                "Cookie dari response tersimpan otomatis per domain.",
            ));
        }
        let mut list = div().flex().flex_col().gap_0().w_full().min_w_0();
        for (index, cookie) in self.jar.cookies.iter().enumerate() {
            let full = format!(
                "{}{} {}={}{}{}",
                cookie.domain,
                cookie.path,
                cookie.name,
                cookie.value,
                if cookie.secure { " · Secure" } else { "" },
                if cookie.http_only { " · HttpOnly" } else { "" }
            );
            list = list.child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .w_full()
                    .min_w_0()
                    .child(div().flex_1().min_w_0().child(components::with_tooltip(
                        ui::cookie_row(
                            &theme,
                            ("cookie", index),
                            &cookie.domain,
                            &cookie.path,
                            &cookie.name,
                            &cookie.value,
                            cookie.secure,
                            cookie.http_only,
                        ),
                        &theme,
                        full,
                    )))
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            ("cookie-delete", index),
                            Icon::Trash,
                            "Hapus cookie",
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if index < this.jar.cookies.len() {
                                this.jar.cookies.remove(index);
                                this.emit_changed(cx);
                            }
                            cx.notify();
                        })),
                    ),
            );
        }
        // Tanpa scroll bersarang: drawer yang scroll.
        let mut column = column.child(list);
        if let Some(error) = &self.add_error {
            column = column.child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_size(theme.text(::ui::theme::typography::BODY_SMALL))
                    .line_height(theme.line(::ui::theme::typography::BODY_SMALL))
                    .text_color(theme.error)
                    .child(gpui::SharedString::from(error.clone())),
            );
        }
        let fields: [(&str, &str, AddField, &str); 4] = [
            (
                "cookie-add-domain",
                "Domain",
                AddField::Domain,
                &self.add_domain,
            ),
            ("cookie-add-name", "Nama", AddField::Name, &self.add_name),
            (
                "cookie-add-value",
                "Nilai",
                AddField::Value,
                &self.add_value,
            ),
            ("cookie-add-path", "Path", AddField::Path, &self.add_path),
        ];
        let mut form = div().flex().flex_col().gap_1().w_full().min_w_0();
        for (id, label, field, value) in fields {
            let shown = if self.add_field == Some(field) {
                self.cursor.render_marked(value)
            } else {
                value.to_string()
            };
            form = form.child(
                components::outlined_text_field(&theme, id, &{
                    let mut spec = TextField::new(label, &shown, self.add_field == Some(field));
                    spec.compact = true;
                    spec.error = self.add_error.is_some();
                    spec
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.focus_add_field(field, window, cx);
                    }),
                ),
            );
        }
        column.child(
            form.child(
                components::button_sized(
                    &theme,
                    "cookie-add-submit",
                    ButtonVariant::Filled,
                    Some(Icon::Plus),
                    "Tambah cookie",
                    ::ui::ControlSize::Sm,
                    false,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.submit_add(cx);
                    cx.notify();
                })),
            ),
        )
    }
}

impl ::ui::ThemedView for CookiesView {
    fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }
}

#[cfg(test)]
mod tests {
    use super::build_cookie;

    #[test]
    fn field_terpisah_membangun_cookie() {
        let cookie = build_cookie(" example.com ", "sesi", "abc", "/api").expect("valid");
        assert_eq!(cookie.domain, "example.com");
        assert_eq!(cookie.name, "sesi");
        assert_eq!(cookie.value, "abc");
        assert_eq!(cookie.path, "/api");
        assert_eq!(
            build_cookie("example.com", "sesi", "", "")
                .expect("path default")
                .path,
            "/"
        );
    }

    #[test]
    fn field_invalid_menampilkan_galat() {
        assert!(build_cookie("", "sesi", "abc", "/").is_err());
        assert!(build_cookie("example.com", " ", "abc", "/").is_err());
        assert!(build_cookie("example.com", "sesi", "abc", "api").is_err());
    }
}
