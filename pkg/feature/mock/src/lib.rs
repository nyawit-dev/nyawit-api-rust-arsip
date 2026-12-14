//! feature-mock: GUI mock server (beta).
//!
//! Daftar mock (buat/clone/rename/hapus), dashboard
//! (status/port/route/log), editor route (matcher
//! method/path/header/query/body-contains + response
//! status/header/body/delay), buat dari examples collection
//! atau file `OpenAPI`. Server HTTP dijalankan shell (core);
//! feature ini hanya state UI + event.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::{apply_text_key, Icon, TextCursor, TextKeyOutcome, Theme};
use domain::mock::{MockLogEntry, MockMatcher, MockResponseSpec, MockRoute, MockServerConfig};
use domain::models::{Collection, Header, KeyValue, Method};
use gpui::{
    anchored, canvas, deferred, div, point, prelude::*, px, Anchor, Bounds, Context, EventEmitter,
    FocusHandle, KeyDownEvent, MouseButton, Pixels, SharedString, Window,
};

pub enum MockEvent {
    /// Daftar mock berubah; shell menyimpan ke mocks.yaml.
    Changed(Vec<MockServerConfig>),
    Start(Box<MockServerConfig>),
    Stop(String),
    /// Buat mock dari response examples collection bernama ini.
    CreateFromCollection(String),
    /// Buat mock dari file `OpenAPI` di path ini.
    CreateFromOpenApi(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    None,
    Name,
    Port,
    OpenApiPath,
    RouteName,
    RoutePath,
    RouteStatus,
    RouteDelay,
    RouteHeaders,
    RouteQuery,
    RouteBodyContains,
    ResponseHeaders,
    ResponseBody,
}

pub struct MockView {
    theme: Theme,
    mocks: Vec<MockServerConfig>,
    collections: Vec<Collection>,
    selected: usize,
    route_index: usize,
    running: BTreeMap<String, u16>,
    logs: BTreeMap<String, Vec<MockLogEntry>>,
    active: Field,
    name_text: String,
    port_text: String,
    openapi_path_text: String,
    route_name_text: String,
    route_method: Option<Method>,
    route_path_text: String,
    route_status_text: String,
    route_delay_text: String,
    route_headers_text: String,
    route_query_text: String,
    route_body_contains_text: String,
    response_headers_text: String,
    response_body_text: String,
    status: String,
    method_menu_open: bool,
    method_menu_anchor: Rc<Cell<Option<Bounds<Pixels>>>>,
    cursor: TextCursor,
    focus: FocusHandle,
}

impl MockView {
    pub fn new(
        theme: Theme,
        mocks: Vec<MockServerConfig>,
        collections: Vec<Collection>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self {
            theme,
            mocks,
            collections,
            selected: 0,
            route_index: 0,
            running: BTreeMap::new(),
            logs: BTreeMap::new(),
            active: Field::None,
            name_text: String::new(),
            port_text: "4010".to_string(),
            openapi_path_text: String::new(),
            route_name_text: String::new(),
            route_method: Some(Method::Get),
            route_path_text: "/".to_string(),
            route_status_text: "200".to_string(),
            route_delay_text: "0".to_string(),
            route_headers_text: String::new(),
            route_query_text: String::new(),
            route_body_contains_text: String::new(),
            response_headers_text: String::new(),
            response_body_text: "{}".to_string(),
            status: String::new(),
            method_menu_open: false,
            method_menu_anchor: Rc::new(Cell::new(None)),
            cursor: TextCursor::default(),
            focus: cx.focus_handle(),
        };
        view.load_selected();
        view
    }

    pub fn set_mocks(&mut self, mocks: Vec<MockServerConfig>, cx: &mut Context<Self>) {
        self.mocks = mocks;
        if self.selected >= self.mocks.len() {
            self.selected = self.mocks.len().saturating_sub(1);
        }
        self.load_selected();
        cx.notify();
    }

    pub fn set_collections(&mut self, collections: Vec<Collection>, cx: &mut Context<Self>) {
        self.collections = collections;
        cx.notify();
    }

    /// Status jalan dari shell: nama -> port terikat.
    pub fn set_running(&mut self, running: BTreeMap<String, u16>, cx: &mut Context<Self>) {
        self.running = running;
        cx.notify();
    }

    pub fn set_log(&mut self, name: String, log: Vec<MockLogEntry>, cx: &mut Context<Self>) {
        self.logs.insert(name, log);
        cx.notify();
    }

    pub fn set_status(&mut self, status: String, cx: &mut Context<Self>) {
        self.status = status;
        cx.notify();
    }

    fn selected_mock(&self) -> Option<&MockServerConfig> {
        self.mocks.get(self.selected)
    }

    fn load_selected(&mut self) {
        if let Some(mock) = self.selected_mock().cloned() {
            self.name_text.clone_from(&mock.name);
            self.port_text = mock.port.to_string();
            self.route_index = self.route_index.min(mock.routes.len().saturating_sub(1));
            self.load_route();
        }
    }

    fn load_route(&mut self) {
        let route = self
            .selected_mock()
            .and_then(|mock| mock.routes.get(self.route_index))
            .cloned();
        if let Some(route) = route {
            self.route_name_text.clone_from(&route.name);
            self.route_method = route.matcher.method;
            self.route_path_text.clone_from(&route.matcher.path);
            self.route_status_text = route.response.status.to_string();
            self.route_delay_text = route.response.delay_ms.to_string();
            self.route_headers_text = route
                .matcher
                .headers
                .iter()
                .map(|h| format!("{}: {}", h.name, h.value))
                .collect::<Vec<_>>()
                .join("\n");
            self.route_query_text = route
                .matcher
                .query
                .iter()
                .map(|p| format!("{}={}", p.key, p.value))
                .collect::<Vec<_>>()
                .join("\n");
            self.route_body_contains_text
                .clone_from(&route.matcher.body_contains);
            self.response_headers_text = route
                .response
                .headers
                .iter()
                .map(|h| format!("{}: {}", h.name, h.value))
                .collect::<Vec<_>>()
                .join("\n");
            self.response_body_text.clone_from(&route.response.body);
        }
    }

    fn emit_changed(&self, cx: &mut Context<Self>) {
        cx.emit(MockEvent::Changed(self.mocks.clone()));
    }

    fn unique_name(&self, base: &str) -> String {
        if !self.mocks.iter().any(|mock| mock.name == base) {
            return base.to_string();
        }
        for index in 2..100 {
            let candidate = format!("{base} {index}");
            if !self.mocks.iter().any(|mock| mock.name == candidate) {
                return candidate;
            }
        }
        format!("{base} baru")
    }

    fn create_blank(&mut self, cx: &mut Context<Self>) {
        let name = self.unique_name("Mock baru");
        self.mocks.push(MockServerConfig {
            name,
            routes: vec![MockRoute::new("halo", Method::Get, "/halo")],
            ..MockServerConfig::default()
        });
        self.selected = self.mocks.len() - 1;
        self.route_index = 0;
        self.load_selected();
        self.emit_changed(cx);
        cx.notify();
    }

    fn clone_selected(&mut self, cx: &mut Context<Self>) {
        let Some(mock) = self.selected_mock().cloned() else {
            return;
        };
        let mut clone = mock.clone();
        clone.name = self.unique_name(&format!("{} salinan", mock.name));
        clone.port = clone.port.saturating_add(1);
        self.mocks.push(clone);
        self.selected = self.mocks.len() - 1;
        self.load_selected();
        self.emit_changed(cx);
        cx.notify();
    }

    fn delete_selected(&mut self, cx: &mut Context<Self>) {
        if self.selected < self.mocks.len() {
            let removed = self.mocks.remove(self.selected);
            cx.emit(MockEvent::Stop(removed.name));
            self.selected = self.selected.min(self.mocks.len().saturating_sub(1));
            self.route_index = 0;
            self.load_selected();
            self.emit_changed(cx);
        }
        cx.notify();
    }

    /// Terapkan nama/port dari field (rename) ke mock terpilih.
    fn apply_name_port(&mut self, cx: &mut Context<Self>) {
        let name = self.name_text.trim().to_string();
        let port: u16 = self.port_text.trim().parse().unwrap_or(4010);
        if let Some(mock) = self.mocks.get_mut(self.selected) {
            if !name.is_empty() {
                mock.name = name;
            }
            mock.port = port;
        }
        self.emit_changed(cx);
        self.status = "mock tersimpan".to_string();
        cx.notify();
    }

    fn build_route(&self) -> MockRoute {
        let parse_headers = |text: &str| -> Vec<Header> {
            text.lines()
                .filter_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    if name.trim().is_empty() {
                        None
                    } else {
                        Some(Header::new(name.trim(), value.trim()))
                    }
                })
                .collect()
        };
        MockRoute {
            name: if self.route_name_text.trim().is_empty() {
                "route".to_string()
            } else {
                self.route_name_text.trim().to_string()
            },
            matcher: MockMatcher {
                method: self.route_method,
                path: {
                    let path = self.route_path_text.trim();
                    if path.is_empty() {
                        "/".to_string()
                    } else {
                        path.to_string()
                    }
                },
                headers: parse_headers(&self.route_headers_text),
                query: self
                    .route_query_text
                    .lines()
                    .filter_map(|line| {
                        let (key, value) = line.split_once('=')?;
                        if key.trim().is_empty() {
                            None
                        } else {
                            Some(KeyValue::new(key.trim(), value.trim()))
                        }
                    })
                    .collect(),
                body_contains: self.route_body_contains_text.trim().to_string(),
            },
            response: MockResponseSpec {
                status: self.route_status_text.trim().parse().unwrap_or(200),
                headers: parse_headers(&self.response_headers_text),
                body: self.response_body_text.clone(),
                delay_ms: self.route_delay_text.trim().parse().unwrap_or(0),
            },
        }
    }

    fn save_route(&mut self, cx: &mut Context<Self>) {
        let route = self.build_route();
        if let Some(mock) = self.mocks.get_mut(self.selected) {
            if self.route_index < mock.routes.len() {
                mock.routes[self.route_index] = route;
            } else {
                mock.routes.push(route);
                self.route_index = mock.routes.len() - 1;
            }
        }
        self.emit_changed(cx);
        self.status = "route tersimpan (restart mock untuk menerapkan)".to_string();
        cx.notify();
    }

    fn add_route(&mut self, cx: &mut Context<Self>) {
        if let Some(mock) = self.mocks.get_mut(self.selected) {
            mock.routes
                .push(MockRoute::new("route baru", Method::Get, "/baru"));
            self.route_index = mock.routes.len() - 1;
        }
        self.load_route();
        self.emit_changed(cx);
        cx.notify();
    }

    fn delete_route(&mut self, cx: &mut Context<Self>) {
        if let Some(mock) = self.mocks.get_mut(self.selected) {
            if self.route_index < mock.routes.len() {
                mock.routes.remove(self.route_index);
                self.route_index = self.route_index.min(mock.routes.len().saturating_sub(1));
            }
        }
        self.load_route();
        self.emit_changed(cx);
        cx.notify();
    }

    fn active_text_mut(&mut self) -> Option<&mut String> {
        match self.active {
            Field::Name => Some(&mut self.name_text),
            Field::Port => Some(&mut self.port_text),
            Field::OpenApiPath => Some(&mut self.openapi_path_text),
            Field::RouteName => Some(&mut self.route_name_text),
            Field::RoutePath => Some(&mut self.route_path_text),
            Field::RouteStatus => Some(&mut self.route_status_text),
            Field::RouteDelay => Some(&mut self.route_delay_text),
            Field::RouteHeaders => Some(&mut self.route_headers_text),
            Field::RouteQuery => Some(&mut self.route_query_text),
            Field::RouteBodyContains => Some(&mut self.route_body_contains_text),
            Field::ResponseHeaders => Some(&mut self.response_headers_text),
            Field::ResponseBody => Some(&mut self.response_body_text),
            Field::None => None,
        }
    }

    fn is_multiline(field: Field) -> bool {
        matches!(
            field,
            Field::RouteHeaders | Field::RouteQuery | Field::ResponseHeaders | Field::ResponseBody
        )
    }

    fn field_text(&self, field: Field) -> &str {
        match field {
            Field::Name => &self.name_text,
            Field::Port => &self.port_text,
            Field::OpenApiPath => &self.openapi_path_text,
            Field::RouteName => &self.route_name_text,
            Field::RoutePath => &self.route_path_text,
            Field::RouteStatus => &self.route_status_text,
            Field::RouteDelay => &self.route_delay_text,
            Field::RouteHeaders => &self.route_headers_text,
            Field::RouteQuery => &self.route_query_text,
            Field::RouteBodyContains => &self.route_body_contains_text,
            Field::ResponseHeaders => &self.response_headers_text,
            Field::ResponseBody => &self.response_body_text,
            Field::None => "",
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.active == Field::None {
            if event.keystroke.key == "escape" {
                self.method_menu_open = false;
                cx.notify();
            }
            return;
        }
        let multiline = Self::is_multiline(self.active);
        let mut cursor = self.cursor;
        let outcome = if let Some(text) = self.active_text_mut() {
            apply_text_key(text, &mut cursor, event, multiline, cx)
        } else {
            return;
        };
        self.cursor = cursor;
        match outcome {
            TextKeyOutcome::Escape => {
                self.active = Field::None;
                self.method_menu_open = false;
            }
            TextKeyOutcome::Submit if !multiline => {
                self.active = Field::None;
            }
            _ => {}
        }
        cx.notify();
    }

    /// Pemilih method route sebagai dropdown overlay
    /// deferred+anchored (SEMUA + semua method), menempel di
    /// bawah trigger, tanpa menggeser layout; tutup saat
    /// memilih, Escape, atau klik di luar.
    #[allow(clippy::too_many_lines)]
    fn render_method_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let cell = self.method_menu_anchor.clone();
        let trigger = div()
            .relative()
            .flex_shrink_0()
            .child(
                canvas(move |bounds, _, _| cell.set(Some(bounds)), |_, (), _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(
                components::button(
                    &theme,
                    "mock-route-method",
                    ButtonVariant::Outlined,
                    Some(Icon::ChevronDown),
                    format!(
                        "Method: {}",
                        self.route_method
                            .map_or_else(|| "SEMUA".to_string(), |m| m.to_string())
                    ),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.method_menu_open = !this.method_menu_open;
                        cx.notify();
                    }),
                ),
            );
        let mut wrapper = div().flex_shrink_0().child(trigger);
        if self.method_menu_open {
            let mut options: Vec<Option<Method>> = vec![None];
            options.extend(Method::all().into_iter().map(Some));
            let mut menu = div()
                .id("mock-route-method-menu")
                .flex()
                .flex_col()
                .gap_1()
                .p_1()
                .min_w(px(180.))
                .max_w(px(320.))
                .max_h(px(360.))
                .overflow_y_scroll()
                .occlude()
                .rounded(px(theme.tokens().radius_card))
                .bg(theme.surface_container)
                .border_1()
                .border_color(theme.outline_variant)
                .shadow_lg();
            for (index, option) in options.into_iter().enumerate() {
                let selected = option == self.route_method;
                let label = option.map_or_else(|| "SEMUA".to_string(), |m| m.to_string());
                let bg = if selected {
                    theme.secondary_container
                } else {
                    theme.surface_container
                };
                let fg = if selected {
                    theme.on_secondary_container
                } else {
                    theme.on_surface
                };
                let hover = ::ui::theme::mix(bg, fg, ::ui::theme::state_layer::HOVER);
                menu = menu.child(
                    div()
                        .id(("mock-route-method-option", index))
                        .flex()
                        .items_center()
                        .gap_2()
                        .w_full()
                        .min_h(px(36.))
                        .px_3()
                        .py_1()
                        .rounded(px(theme.tokens().radius_chip))
                        .bg(bg)
                        .text_color(fg)
                        .cursor_pointer()
                        .hover(move |style| style.bg(hover))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(SharedString::from(label)),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.route_method = option;
                                this.method_menu_open = false;
                                cx.notify();
                            }),
                        ),
                );
            }
            let trigger_cell = self.method_menu_anchor.clone();
            let menu = menu.on_mouse_down_out(cx.listener(
                move |this, event: &gpui::MouseDownEvent, _, cx| {
                    let on_trigger = trigger_cell
                        .get()
                        .is_some_and(|bounds| bounds.contains(&event.position));
                    if !on_trigger && this.method_menu_open {
                        this.method_menu_open = false;
                        cx.notify();
                    }
                },
            ));
            let anchored = match self.method_menu_anchor.get() {
                Some(bounds) => anchored()
                    .attach(bounds, Anchor::BottomLeft)
                    .anchor(Anchor::TopLeft),
                None => anchored().position(point(px(16.), px(16.))),
            };
            wrapper = wrapper.child(
                deferred(
                    anchored
                        .offset(point(px(0.), px(4.)))
                        .snap_to_window_with_margin(px(8.))
                        .child(menu),
                )
                .with_priority(10),
            );
        }
        wrapper
    }

    fn field(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: Field,
    ) -> gpui::Div {
        let theme = self.theme;
        let is_active = self.active == field;
        let display = if is_active {
            self.cursor.render_marked(value)
        } else {
            value.to_string()
        };
        let mut spec = TextField::new(label, &display, is_active);
        spec.leading = Some(Icon::Plug);
        spec.multiline = Self::is_multiline(field);
        div().w_full().min_w_0().child(
            components::outlined_text_field(&theme, id, &spec).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.active = field;
                    this.cursor = TextCursor::at_end(this.field_text(field));
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
        )
    }
}

impl EventEmitter<MockEvent> for MockView {}

impl Render for MockView {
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
            .child(components::section_title(
                &theme,
                Icon::Plug,
                "Mock server (beta)",
            ));
        // Daftar mock + buat/clone/hapus.
        let mut mock_row = div().flex().flex_wrap().gap_1();
        for (index, mock) in self.mocks.iter().enumerate() {
            let running = self.running.contains_key(&mock.name);
            mock_row = mock_row.child(
                components::filter_chip(
                    &theme,
                    format!("mock-{index}"),
                    format!("{}{}", if running { "● " } else { "" }, mock.name),
                    index == self.selected,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.selected = index;
                        this.route_index = 0;
                        this.load_selected();
                        cx.notify();
                    }),
                ),
            );
        }
        column = column.child(mock_row).child(
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .child(
                    components::button(
                        &theme,
                        "mock-new",
                        ButtonVariant::Tonal,
                        Some(Icon::Plus),
                        "Mock baru",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.create_blank(cx)),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "mock-clone",
                        ButtonVariant::Text,
                        Some(Icon::Copy),
                        "Clone",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.clone_selected(cx)),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "mock-delete",
                        ButtonVariant::Text,
                        Some(Icon::Trash),
                        "Hapus",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.delete_selected(cx)),
                    ),
                ),
        );
        // Buat dari collection / OpenAPI.
        if !self.collections.is_empty() {
            let mut row = div().flex().flex_wrap().gap_1().child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(SharedString::from("Dari examples collection:")),
            );
            for (index, collection) in self.collections.iter().enumerate() {
                let name = collection.name.clone();
                row = row.child(
                    components::filter_chip(
                        &theme,
                        format!("mock-from-{index}"),
                        collection.name.clone(),
                        false,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |_, _, _, cx| {
                            cx.emit(MockEvent::CreateFromCollection(name.clone()));
                        }),
                    ),
                );
            }
            column = column.child(row);
        }
        column = column
            .child(self.field(
                cx,
                "mock-openapi-path",
                "Path file OpenAPI untuk mock",
                &self.openapi_path_text.clone(),
                Field::OpenApiPath,
            ))
            .child(
                components::button(
                    &theme,
                    "mock-from-openapi",
                    ButtonVariant::Outlined,
                    Some(Icon::Import),
                    "Buat mock dari OpenAPI",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        let path = this.openapi_path_text.trim().to_string();
                        if !path.is_empty() {
                            cx.emit(MockEvent::CreateFromOpenApi(path));
                        }
                    }),
                ),
            );
        let Some(mock) = self.selected_mock().cloned() else {
            return components::scroll_area(
                "mock-scroll",
                640.,
                column.child(components::empty_state(
                    &theme,
                    Icon::Plug,
                    "Belum ada mock server",
                    "Buat baru atau generate dari collection/OpenAPI.",
                )),
            );
        };
        // Dashboard mock terpilih.
        let running_port = self.running.get(&mock.name).copied();
        let log = self.logs.get(&mock.name).cloned().unwrap_or_default();
        column = column
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(match running_port {
                        Some(port) => format!(
                            "● jalan di http://127.0.0.1:{port} · {} route · {} request masuk",
                            mock.routes.len(),
                            log.len()
                        ),
                        None => format!(
                            "○ berhenti · port {} · {} route{}",
                            mock.port,
                            mock.routes.len(),
                            if mock.source_collection.is_empty() {
                                String::new()
                            } else {
                                format!(" · sumber {}", mock.source_collection)
                            }
                        ),
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(
                        components::button(
                            &theme,
                            "mock-start",
                            ButtonVariant::Filled,
                            Some(Icon::Play),
                            "Start",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(mock) = this.selected_mock().cloned() {
                                    cx.emit(MockEvent::Start(Box::new(mock)));
                                }
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "mock-stop",
                            ButtonVariant::Outlined,
                            Some(Icon::Stop),
                            "Stop",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                if let Some(mock) = this.selected_mock() {
                                    cx.emit(MockEvent::Stop(mock.name.clone()));
                                }
                            }),
                        ),
                    ),
            )
            .child(self.field(
                cx,
                "mock-name",
                "Nama mock (rename)",
                &self.name_text.clone(),
                Field::Name,
            ))
            .child(self.field(
                cx,
                "mock-port",
                "Port",
                &self.port_text.clone(),
                Field::Port,
            ))
            .child(
                components::button(
                    &theme,
                    "mock-rename",
                    ButtonVariant::Tonal,
                    Some(Icon::Save),
                    "Simpan nama/port",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.apply_name_port(cx)),
                ),
            );
        // Daftar route.
        let mut route_row = div().flex().flex_wrap().gap_1();
        for (index, route) in mock.routes.iter().enumerate() {
            route_row = route_row.child(
                components::filter_chip(
                    &theme,
                    format!("mock-route-{index}"),
                    format!(
                        "{} {} -> {}",
                        route
                            .matcher
                            .method
                            .map_or_else(|| "*".to_string(), |m| m.to_string()),
                        route.matcher.path,
                        route.response.status
                    ),
                    index == self.route_index,
                )
                .max_w(px(340.))
                .overflow_hidden()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.route_index = index;
                        this.load_route();
                        cx.notify();
                    }),
                ),
            );
        }
        column = column.child(route_row).child(
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .child(
                    components::button(
                        &theme,
                        "mock-route-add",
                        ButtonVariant::Tonal,
                        Some(Icon::Plus),
                        "Route baru",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.add_route(cx)),
                    ),
                )
                .child(
                    components::button(
                        &theme,
                        "mock-route-delete",
                        ButtonVariant::Text,
                        Some(Icon::Trash),
                        "Hapus route",
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.delete_route(cx)),
                    ),
                )
                .child(self.render_method_picker(cx)),
        );
        // Editor route terpilih.
        column = column
            .child(self.field(
                cx,
                "mock-route-name",
                "Nama route",
                &self.route_name_text.clone(),
                Field::RouteName,
            ))
            .child(self.field(
                cx,
                "mock-route-path",
                "Path pola (/produk/{id}, * = sisa)",
                &self.route_path_text.clone(),
                Field::RoutePath,
            ))
            .child(self.field(
                cx,
                "mock-route-headers",
                "Matcher header per baris Nama: nilai",
                &self.route_headers_text.clone(),
                Field::RouteHeaders,
            ))
            .child(self.field(
                cx,
                "mock-route-query",
                "Matcher query per baris kunci=nilai",
                &self.route_query_text.clone(),
                Field::RouteQuery,
            ))
            .child(self.field(
                cx,
                "mock-route-body-contains",
                "Matcher body mengandung teks",
                &self.route_body_contains_text.clone(),
                Field::RouteBodyContains,
            ))
            .child(self.field(
                cx,
                "mock-route-status",
                "Status response",
                &self.route_status_text.clone(),
                Field::RouteStatus,
            ))
            .child(self.field(
                cx,
                "mock-route-delay",
                "Delay response (ms)",
                &self.route_delay_text.clone(),
                Field::RouteDelay,
            ))
            .child(self.field(
                cx,
                "mock-response-headers",
                "Header response per baris Nama: nilai",
                &self.response_headers_text.clone(),
                Field::ResponseHeaders,
            ))
            .child(self.field(
                cx,
                "mock-response-body",
                "Body response",
                &self.response_body_text.clone(),
                Field::ResponseBody,
            ))
            .child(
                components::button(
                    &theme,
                    "mock-route-save",
                    ButtonVariant::Filled,
                    Some(Icon::Save),
                    "Simpan route",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.save_route(cx)),
                ),
            );
        if !self.status.is_empty() {
            column = column.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(SharedString::from(self.status.clone())),
            );
        }
        // Log request terakhir.
        if !log.is_empty() {
            column = column.child(components::section_title(
                &theme,
                Icon::History,
                "Log request",
            ));
            for entry in log.iter().rev().take(12) {
                column = column.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .truncate()
                        .font_family(::ui::theme::font::MONO)
                        .text_sm()
                        .text_color(theme.text)
                        .child(SharedString::from(format!(
                            "{} {} {} -> {}{}",
                            entry.at,
                            entry.method,
                            entry.path,
                            entry.status,
                            if entry.matched_route.is_empty() {
                                String::new()
                            } else {
                                format!(" ({})", entry.matched_route)
                            }
                        ))),
                );
            }
        }
        components::scroll_area("mock-scroll", 640., column)
    }
}

impl ::ui::ThemedView for MockView {
    fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }
}
