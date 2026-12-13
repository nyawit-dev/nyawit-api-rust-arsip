//! app: shell desktop GPUI Nyawit API — composition root saja.
//!
//! Merakit fitur (collections, environments, history, editor,
//! response), mengelola tab request, settings, dan menjalankan
//! mesin `nyawit-core`. Layout: Sidebar -> Tabs -> Editor ->
//! Response + status bar.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use ::ui::components;
use ::ui::Theme;
use domain::models::{ApiRequest, Auth, ClientCert, Collection, Environment, Settings};
use domain::ports::HttpTransport;
use domain::usecases;
use feature_collections::{CollectionsEvent, CollectionsView};
use feature_cookies::{CookiesEvent, CookiesView};
use feature_editor::{EditorEvent, EditorView};
use feature_environments::{EnvironmentsEvent, EnvironmentsView};
use feature_history::{HistoryEvent, HistoryView};
use feature_response::ResponseView;
use gpui::{
    div, prelude::*, px, size, App, Bounds, Context, Entity, FocusHandle, KeyDownEvent,
    MouseButton, SharedString, Subscription, Window, WindowBounds, WindowOptions,
};
use nyawit_core::{HttpEngine, Storage};

mod ui;

struct Tab {
    editor: Entity<EditorView>,
    response: Entity<ResponseView>,
    _subscription: Subscription,
}

#[derive(Clone, Copy, PartialEq)]
enum SettingField {
    ProxyUrl,
    ProxyBypass,
    CustomCa,
    ClientCerts,
}

struct Shell {
    theme: Theme,
    storage: Option<Storage>,
    collections: Entity<CollectionsView>,
    environments: Entity<EnvironmentsView>,
    history: Entity<HistoryView>,
    cookies: Entity<CookiesView>,
    collection_auth: Auth,
    proxy_url_text: String,
    proxy_bypass_text: String,
    custom_ca_text: String,
    client_certs_text: String,
    active_setting: Option<SettingField>,
    focus: FocusHandle,
    tabs: Vec<Tab>,
    active_tab: usize,
    settings: Settings,
    settings_open: bool,
    status_left: SharedString,
    status_right: SharedString,
    _subscriptions: Vec<Subscription>,
}

impl Shell {
    #[allow(clippy::too_many_lines)]
    fn new(cx: &mut Context<Self>) -> Self {
        let theme = Theme::obsidian();
        let storage = Storage::open_default().ok();
        let stored_collections = storage
            .as_ref()
            .and_then(|s| s.load_collections().ok())
            .unwrap_or_default();
        let stored_envs = storage
            .as_ref()
            .and_then(|s| s.load_environments().ok())
            .unwrap_or_default();
        let stored_history = storage
            .as_ref()
            .and_then(|s| s.load_history().ok())
            .unwrap_or_default();
        let settings = storage
            .as_ref()
            .and_then(|s| s.load_settings().ok())
            .unwrap_or_default();

        let collections = cx.new(|cx| CollectionsView::new(theme, stored_collections, cx));
        let environments = cx.new(|cx| {
            EnvironmentsView::new(theme, stored_envs, settings.active_environment.clone(), cx)
        });
        let history = cx.new(|_| HistoryView::new(theme, stored_history));
        let stored_cookies = storage
            .as_ref()
            .and_then(|s| s.load_cookies().ok())
            .unwrap_or_default();
        let cookies = cx.new(|cx| CookiesView::new(theme, stored_cookies, cx));

        let sub_collections = cx.subscribe(&collections, |this, _, event, cx| match event {
            CollectionsEvent::Selected(request, collection_auth) => {
                this.collection_auth = (**collection_auth).clone();
                this.load_into_active_tab(request, cx);
            }
            CollectionsEvent::ImportPostman(path) => this.import_postman(path, cx),
            CollectionsEvent::SetAuth(name, auth) => {
                if let Some(storage) = &this.storage {
                    let mut collections = storage.load_collections().unwrap_or_default();
                    if let Some(collection) = collections.iter_mut().find(|c| &c.name == name) {
                        collection.auth = (**auth).clone();
                        let _ = storage.save_collection(collection);
                    }
                }
                this.collection_auth = (**auth).clone();
                this.refresh_collections(cx);
                this.status_left = format!("auth collection {name} tersimpan").into();
                cx.notify();
            }
        });
        let sub_cookies = cx.subscribe(&cookies, |this, _, event, cx| match event {
            CookiesEvent::Changed(jar) => {
                if let Some(storage) = &this.storage {
                    let _ = storage.save_cookies(jar);
                }
                this.status_left = format!("{} cookie tersimpan", jar.cookies.len()).into();
                cx.notify();
            }
        });
        let sub_envs = cx.subscribe(&environments, |this, _, event, cx| match event {
            EnvironmentsEvent::Activate(name) => {
                this.settings.active_environment.clone_from(name);
                this.persist_settings();
                this.status_left = match name {
                    Some(name) => format!("environment aktif: {name}").into(),
                    None => "tanpa environment".into(),
                };
                cx.notify();
            }
            EnvironmentsEvent::Save(env) => {
                if let Some(storage) = &this.storage {
                    let _ = storage.save_environment(env);
                }
                this.refresh_environments(cx);
                this.status_left = format!("environment {} tersimpan", env.name).into();
                cx.notify();
            }
            EnvironmentsEvent::Delete(name) => {
                if let Some(storage) = &this.storage {
                    let _ = storage.delete_environment(name);
                }
                if this.settings.active_environment.as_deref() == Some(name.as_str()) {
                    this.settings.active_environment = None;
                    this.persist_settings();
                }
                this.refresh_environments(cx);
                cx.notify();
            }
        });
        let sub_history = cx.subscribe(&history, |this, _, event, cx| match event {
            HistoryEvent::Selected(request) => {
                this.load_into_active_tab(request, cx);
            }
            HistoryEvent::Clear => {
                if let Some(storage) = &this.storage {
                    let _ = storage.clear_history();
                }
                this.refresh_history(cx);
                this.status_left = "riwayat dibersihkan".into();
                cx.notify();
            }
        });

        let client_certs_text = settings
            .client_certs
            .iter()
            .map(|entry| {
                if entry.passphrase.is_empty() {
                    format!("{}={}", entry.host, entry.cert_path)
                } else {
                    format!("{}={}|{}", entry.host, entry.cert_path, entry.passphrase)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mut shell = Self {
            theme,
            storage,
            collections,
            environments,
            history,
            cookies,
            collection_auth: Auth::None,
            proxy_url_text: settings.proxy_url.clone(),
            proxy_bypass_text: settings.proxy_bypass.clone(),
            custom_ca_text: settings.custom_ca_path.clone(),
            client_certs_text,
            active_setting: None,
            focus: cx.focus_handle(),
            tabs: Vec::new(),
            active_tab: 0,
            settings,
            settings_open: false,
            status_left: "siap".into(),
            status_right: "local-first".into(),
            _subscriptions: vec![sub_collections, sub_envs, sub_history, sub_cookies],
        };
        shell.add_tab(cx);
        shell
    }

    fn add_tab(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme;
        let editor = cx.new(|cx| EditorView::new(theme, cx));
        let response = cx.new(|_| ResponseView::new(theme));
        let subscription = cx.subscribe(&editor, |this, _, event, cx| match event {
            EditorEvent::Send(request) => this.send_request(request, cx),
            EditorEvent::Save(request) => this.save_request(request, cx),
            EditorEvent::NewTab => {
                this.add_tab(cx);
                this.active_tab = this.tabs.len() - 1;
                cx.notify();
            }
            EditorEvent::CloseTab => this.close_tab(this.active_tab, cx),
            EditorEvent::Changed => cx.notify(),
        });
        self.tabs.push(Tab {
            editor,
            response,
            _subscription: subscription,
        });
    }

    fn close_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.tabs.len() <= 1 || index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
        cx.notify();
    }

    fn load_into_active_tab(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get(self.active_tab) {
            let editor = tab.editor.clone();
            editor.update(cx, |editor, cx| editor.load_request(request, cx));
        }
        cx.notify();
    }

    fn active_environment(&self) -> Environment {
        let Some(name) = &self.settings.active_environment else {
            return Environment::new("default");
        };
        self.storage
            .as_ref()
            .and_then(|s| s.load_environments().ok())
            .unwrap_or_default()
            .into_iter()
            .find(|env| &env.name == name)
            .unwrap_or_else(|| Environment::new("default"))
    }

    fn send_request(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        let prepared = usecases::prepare_collection_request(
            request,
            &self.active_environment(),
            Some(&self.collection_auth),
        );
        let settings = self.settings.clone();
        self.status_left = "mengirim...".into();
        cx.notify();

        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let prepared_for_history = prepared.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Runtime::new().expect("runtime tokio");
                    runtime.block_on(HttpEngine.send_with_settings(&prepared, &settings))
                })
                .await;
            let () = entity.update(cx, |this, cx| {
                match result {
                    Ok(response) => {
                        this.status_left = format!("status {}", response.status).into();
                        this.status_right =
                            format!("{} ms · {} byte", response.duration_ms, response.size_bytes)
                                .into();
                        if let Some(storage) = &this.storage {
                            let _ = storage.append_history(usecases::record_history(
                                nyawit_core::now_timestamp(),
                                prepared_for_history,
                                &response,
                            ));
                        }
                        if let Some(tab) = this.tabs.get(this.active_tab) {
                            let view = tab.response.clone();
                            view.update(cx, |view, cx| view.set_response(&response, cx));
                        }
                        this.refresh_history(cx);
                        this.refresh_cookies(cx);
                    }
                    Err(error) => {
                        this.status_left = format!("gagal: {error}").into();
                        if let Some(tab) = this.tabs.get(this.active_tab) {
                            let view = tab.response.clone();
                            view.update(cx, ResponseView::clear);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn save_request(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        let Some(storage) = &self.storage else {
            self.status_left = "storage tidak tersedia".into();
            cx.notify();
            return;
        };
        let mut collections = storage.load_collections().unwrap_or_default();
        let target = collections
            .iter_mut()
            .find(|c| c.name == "Tersimpan")
            .map_or_else(
                || Collection {
                    name: "Tersimpan".to_string(),
                    auth: self.collection_auth.clone(),
                    requests: vec![request.clone()],
                },
                |c| {
                    if let Some(existing) = c
                        .requests
                        .iter_mut()
                        .find(|r| r.name == request.name && r.url == request.url)
                    {
                        *existing = request.clone();
                    } else {
                        c.requests.push(request.clone());
                    }
                    c.clone()
                },
            );
        let _ = storage.save_collection(&target);
        if let Some(tab) = self.tabs.get(self.active_tab) {
            let editor = tab.editor.clone();
            editor.update(cx, feature_editor::EditorView::mark_saved);
        }
        self.refresh_collections(cx);
        self.status_left = "request tersimpan ke collection Tersimpan".into();
        cx.notify();
    }

    fn import_postman(&mut self, path: &str, cx: &mut Context<Self>) {
        let result = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| domain::import_postman(&text));
        match result {
            Ok(collection) => {
                let count = collection.requests.len();
                if let Some(storage) = &self.storage {
                    let _ = storage.save_collection(&collection);
                }
                self.refresh_collections(cx);
                self.status_left = format!("import {}: {count} request", collection.name).into();
            }
            Err(error) => {
                self.status_left = format!("import gagal: {error}").into();
            }
        }
        cx.notify();
    }

    fn refresh_collections(&mut self, cx: &mut Context<Self>) {
        let collections = self
            .storage
            .as_ref()
            .and_then(|s| s.load_collections().ok())
            .unwrap_or_default();
        let view = self.collections.clone();
        view.update(cx, |view, cx| view.set_collections(collections, cx));
    }

    fn refresh_environments(&mut self, cx: &mut Context<Self>) {
        let envs = self
            .storage
            .as_ref()
            .and_then(|s| s.load_environments().ok())
            .unwrap_or_default();
        let active = self.settings.active_environment.clone();
        let view = self.environments.clone();
        view.update(cx, |view, cx| view.set_environments(envs, active, cx));
    }

    fn refresh_history(&mut self, cx: &mut Context<Self>) {
        let entries = self
            .storage
            .as_ref()
            .and_then(|s| s.load_history().ok())
            .unwrap_or_default();
        let view = self.history.clone();
        view.update(cx, |view, cx| view.set_entries(entries, cx));
    }

    fn refresh_cookies(&mut self, cx: &mut Context<Self>) {
        let jar = self
            .storage
            .as_ref()
            .and_then(|s| s.load_cookies().ok())
            .unwrap_or_default();
        let view = self.cookies.clone();
        view.update(cx, |view, cx| view.set_jar(jar, cx));
    }

    fn setting_text_mut(&mut self, field: SettingField) -> &mut String {
        match field {
            SettingField::ProxyUrl => &mut self.proxy_url_text,
            SettingField::ProxyBypass => &mut self.proxy_bypass_text,
            SettingField::CustomCa => &mut self.custom_ca_text,
            SettingField::ClientCerts => &mut self.client_certs_text,
        }
    }

    fn on_settings_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = self.active_setting else {
            return;
        };
        match event.keystroke.key.as_str() {
            "backspace" => {
                self.setting_text_mut(field).pop();
            }
            "enter" => {
                if field == SettingField::ClientCerts {
                    self.setting_text_mut(field).push('\n');
                } else {
                    self.apply_settings_texts();
                }
            }
            "escape" => self.active_setting = None,
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    if !event.keystroke.modifiers.control && !event.keystroke.modifiers.platform {
                        self.setting_text_mut(field).push_str(text);
                    }
                }
            }
        }
        cx.notify();
    }

    /// Terapkan field teks settings (proxy/CA/client cert) + simpan.
    fn apply_settings_texts(&mut self) {
        self.settings.proxy_url = self.proxy_url_text.trim().to_string();
        self.settings.proxy_bypass = self.proxy_bypass_text.trim().to_string();
        self.settings.custom_ca_path = self.custom_ca_text.trim().to_string();
        self.settings.client_certs = self
            .client_certs_text
            .lines()
            .filter_map(|line| {
                let (host, rest) = line.trim().split_once('=')?;
                if host.trim().is_empty() || rest.trim().is_empty() {
                    return None;
                }
                let (path, passphrase) = match rest.split_once('|') {
                    Some((path, passphrase)) => (path.trim(), passphrase.trim()),
                    None => (rest.trim(), ""),
                };
                Some(ClientCert {
                    host: host.trim().to_string(),
                    cert_path: path.to_string(),
                    passphrase: passphrase.to_string(),
                })
            })
            .collect();
        self.persist_settings();
        self.status_left = "settings tersimpan".into();
    }

    fn persist_settings(&self) {
        if let Some(storage) = &self.storage {
            let _ = storage.save_settings(&self.settings);
        }
    }

    fn render_sidebar(&self) -> gpui::Div {
        let theme = self.theme;
        div()
            .w(px(280.))
            .h_full()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .bg(theme.mantle)
            .border_r_1()
            .border_color(theme.border)
            .child(div().text_lg().text_color(theme.accent).child("Nyawit API"))
            .child(self.environments.clone())
            .child(self.collections.clone())
            .child(self.cookies.clone())
            .child(self.history.clone())
    }

    fn render_tab_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut bar = div().flex().gap_2().items_center();
        for (index, tab) in self.tabs.iter().enumerate() {
            let (title, dirty) = {
                let editor = tab.editor.read(cx);
                (editor.title(), editor.is_dirty())
            };
            bar = bar.child(
                ui::request_tab(
                    &theme,
                    ("tab", index),
                    title,
                    index == self.active_tab,
                    dirty,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.active_tab = index;
                        cx.notify();
                    }),
                ),
            );
            bar = bar.child(
                components::ghost_button(&theme, "tab-close", "×").on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| this.close_tab(index, cx)),
                ),
            );
        }
        bar.child(
            components::ghost_button(&theme, "tab-new", "+ Tab").on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.add_tab(cx);
                    this.active_tab = this.tabs.len() - 1;
                    cx.notify();
                }),
            ),
        )
        .child(
            components::ghost_button(&theme, "settings-toggle", "Settings").on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.settings_open = !this.settings_open;
                    cx.notify();
                }),
            ),
        )
    }

    fn setting_field(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: SettingField,
    ) -> gpui::Div {
        let theme = self.theme;
        div().child(
            components::text_field(
                &theme,
                id,
                label,
                value,
                self.active_setting == Some(field),
                true,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.active_setting = Some(field);
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
        )
    }

    #[allow(clippy::too_many_lines)]
    fn render_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        ui::settings_panel(&theme, self.settings.timeout_secs)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        components::ghost_button(&theme, "timeout-minus", "Timeout -5s")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.timeout_secs =
                                        this.settings.timeout_secs.saturating_sub(5).max(1);
                                    this.persist_settings();
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        components::ghost_button(&theme, "timeout-plus", "Timeout +5s")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.timeout_secs += 5;
                                    this.persist_settings();
                                    cx.notify();
                                }),
                            ),
                    ),
            )
            .child(
                ui::toggle_row(
                    &theme,
                    "toggle-redirect",
                    "Ikuti redirect",
                    self.settings.follow_redirects,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.follow_redirects = !this.settings.follow_redirects;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(
                ui::toggle_row(
                    &theme,
                    "toggle-tls",
                    "Verifikasi TLS",
                    self.settings.verify_tls,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.verify_tls = !this.settings.verify_tls;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(
                ui::toggle_row(
                    &theme,
                    "toggle-cookies",
                    "Cookie jar otomatis",
                    self.settings.cookies_enabled,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.cookies_enabled = !this.settings.cookies_enabled;
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(
                components::ghost_button(
                    &theme,
                    "proxy-mode",
                    format!(
                        "Proxy: {} (klik ganti off/manual/system)",
                        self.settings.proxy_mode.label()
                    ),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings.proxy_mode = this.settings.proxy_mode.next();
                        this.persist_settings();
                        cx.notify();
                    }),
                ),
            )
            .child(self.setting_field(
                cx,
                "proxy-url",
                "Proxy URL manual (http://host:port atau socks5://host:port)",
                &self.proxy_url_text.clone(),
                SettingField::ProxyUrl,
            ))
            .child(self.setting_field(
                cx,
                "proxy-bypass",
                "Proxy bypass (koma: localhost,*.internal)",
                &self.proxy_bypass_text.clone(),
                SettingField::ProxyBypass,
            ))
            .child(self.setting_field(
                cx,
                "custom-ca",
                "CA kustom: path file PEM",
                &self.custom_ca_text.clone(),
                SettingField::CustomCa,
            ))
            .child(self.setting_field(
                cx,
                "client-certs",
                "Sertifikat klien mTLS per baris: host=path.pem|.p12|passphrase",
                &self.client_certs_text.clone(),
                SettingField::ClientCerts,
            ))
            .child(
                components::primary_button(&theme, "settings-save", "Simpan settings")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.apply_settings_texts();
                            cx.notify();
                        }),
                    ),
            )
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let mut main_column = div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(self.render_tab_bar(cx));
        if self.settings_open {
            main_column = main_column.child(self.render_settings(cx));
        }
        if let Some(tab) = self.tabs.get(self.active_tab) {
            main_column = main_column
                .child(tab.editor.clone())
                .child(tab.response.clone());
        }

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.bg)
            .text_color(theme.text)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .child(self.render_sidebar())
                    .child(main_column),
            )
            .child(ui::status_bar(
                &theme,
                self.status_left.clone(),
                self.status_right.clone(),
            ))
    }
}

fn main() {
    nyawit_core::logging::init();
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(Shell::new);
                let focus = view
                    .read(cx)
                    .tabs
                    .first()
                    .map(|tab| tab.editor.read(cx).focus_handle());
                if let Some(focus) = focus {
                    window.focus(&focus, cx);
                }
                view
            },
        )
        .detach();
        cx.activate(true);
    });
}
