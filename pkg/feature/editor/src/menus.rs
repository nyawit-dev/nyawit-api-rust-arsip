//! Menu dropdown editor di atas komponen bersama pkg/ui
//! (`menu_panel` + `menu_item` + `select_trigger` +
//! `overlay_menu`): satu sistem menu, tidak ada permukaan/
//! item menu lokal. Hanya satu menu terbuka; menu menempel
//! di bawah trigger (flip/snap oleh `overlay_menu`), tutup
//! saat memilih, Escape, atau klik di luar menu/trigger.

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EditorView {
    /// Bungkus tombol trigger menu: canvas tak terlihat
    /// mencatat bounds trigger tiap frame; klik men-toggle
    /// menu overlay-nya. Wrapper tidak mengubah layout.
    pub(crate) fn menu_trigger(
        &self,
        cx: &mut Context<Self>,
        menu: EditorMenu,
        trigger: Stateful<gpui::Div>,
    ) -> gpui::Div {
        let cell = self.menu_anchors[menu.index()].clone();
        div()
            .relative()
            .flex_shrink_0()
            .h_full()
            .flex()
            .items_center()
            .child(
                canvas(move |bounds, _, _| cell.set(Some(bounds)), |_, (), _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(
                trigger
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.open_menu = if this.open_menu == Some(menu) {
                                None
                            } else {
                                Some(menu)
                            };
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                            this.open_menu = if this.open_menu == Some(menu) {
                                None
                            } else {
                                Some(menu)
                            };
                            cx.notify();
                        }
                    })),
            )
    }

    /// Overlay menu terbuka lewat `components::overlay_menu`
    /// pkg/ui: deferred+anchored di bawah trigger, di atas
    /// semua konten tanpa reflow. Klik di luar menu (dan di
    /// luar trigger, agar toggle tetap bekerja) menutupnya.
    pub(crate) fn menu_overlay(
        &self,
        cx: &mut Context<Self>,
        menu: EditorMenu,
        content: Stateful<gpui::Div>,
    ) -> Option<AnyElement> {
        if self.open_menu != Some(menu) {
            return None;
        }
        let cell = self.menu_anchors[menu.index()].clone();
        let trigger_cell = cell.clone();
        let content =
            content.on_mouse_down_out(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                let on_trigger = trigger_cell
                    .get()
                    .is_some_and(|bounds| bounds.contains(&event.position));
                if !on_trigger && this.open_menu == Some(menu) {
                    this.open_menu = None;
                    cx.notify();
                }
            }));
        let bounds = cell.get().unwrap_or_else(|| Bounds {
            origin: gpui::point(px(16.), px(16.)),
            size: gpui::size(px(0.), px(0.)),
        });
        Some(
            components::overlay_menu(bounds, components::OverlayPlacement::BelowStart, content)
                .into_any_element(),
        )
    }

    /// Panel menu bersama: `menu_panel_sized` pkg/ui dengan
    /// daftar item yang scroll di dalam panel (menu panjang
    /// seperti Auth 12 item tidak terpotong diam-diam).
    pub(crate) fn menu_panel(
        &self,
        id: impl Into<gpui::ElementId>,
        items: Vec<Stateful<gpui::Div>>,
    ) -> Stateful<gpui::Div> {
        let theme = self.theme;
        components::menu_panel_sized(&theme, Some(200.), Some(340.), Some(380.))
            .id(id)
            .child(
                div()
                    .id("editor-menu-scroll")
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(items),
            )
    }

    pub(crate) fn render_method_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let method = self.method;
        let items = Method::all()
            .into_iter()
            .map(|candidate| {
                components::menu_item(
                    &theme,
                    ("method", candidate as usize),
                    None,
                    candidate.to_string(),
                    candidate == method,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.method = candidate;
                    this.open_menu = None;
                    this.dirty = true;
                    cx.emit(EditorEvent::Changed);
                    cx.notify();
                }))
            })
            .collect();
        div()
            .flex_shrink_0()
            .h_full()
            .child(self.menu_trigger(
                cx,
                EditorMenu::Method,
                ui::url_segment(
                    &theme,
                    "method-button",
                    &method.to_string(),
                    theme.method_color(&method.to_string()),
                    theme.surface_container_low,
                    false,
                    true,
                ),
            ))
            .children(self.menu_overlay(
                cx,
                EditorMenu::Method,
                self.menu_panel("method-menu", items),
            ))
    }

    /// Trigger + overlay satu menu pilihan generik: pemicu
    /// `select_trigger` pkg/ui (label + nilai + chevron),
    /// opsi `menu_item` (label, terpilih), aksi saat memilih
    /// (indeks opsi). Menu menutup otomatis setelah memilih.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_select_picker(
        &self,
        cx: &mut Context<Self>,
        menu: EditorMenu,
        trigger_id: &'static str,
        label: &'static str,
        value: String,
        options: Vec<(String, bool)>,
        on_select: impl Fn(&mut Self, usize, &mut Context<Self>) + 'static,
    ) -> gpui::Div {
        let theme = self.theme;
        let on_select = Rc::new(on_select);
        let items = options
            .into_iter()
            .enumerate()
            .map(|(index, (option_label, selected))| {
                let on_select = on_select.clone();
                components::menu_item(&theme, (trigger_id, index), None, option_label, selected)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_menu = None;
                        on_select(this, index, cx);
                        cx.notify();
                    }))
            })
            .collect();
        div()
            .flex_shrink_0()
            .min_w(px(200.))
            .max_w(px(340.))
            .child(self.menu_trigger(
                cx,
                menu,
                components::select_trigger(
                    &theme,
                    trigger_id,
                    label,
                    value,
                    self.open_menu == Some(menu),
                ),
            ))
            .children(self.menu_overlay(
                cx,
                menu,
                self.menu_panel(format!("{trigger_id}-menu"), items),
            ))
    }

    /// Pemilih jenis ringkas sebagai segmen pertama grup URL
    /// bar (label pendek: HTTP/GraphQL/WS/gRPC), latar sama
    /// dengan grup agar tidak terlihat blok terpisah.
    pub(crate) fn render_kind_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let items = RequestKind::all()
            .into_iter()
            .map(|candidate| {
                components::menu_item(
                    &theme,
                    ("request-kind", candidate as usize),
                    None,
                    candidate.label(),
                    candidate == self.kind,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.kind = candidate;
                    if this.kind == RequestKind::GraphQl && this.body_kind == BodyKind::None {
                        this.body_kind = BodyKind::GraphQl;
                        this.method = Method::Post;
                    }
                    if this.kind != RequestKind::GraphQl && this.tab == RequestTab::GraphQl {
                        this.tab = RequestTab::Params;
                        this.active = Field::Params;
                    }
                    this.open_menu = None;
                    this.dirty = true;
                    cx.emit(EditorEvent::KindChanged(this.kind));
                    cx.emit(EditorEvent::Changed);
                    cx.notify();
                }))
            })
            .collect();
        let short = match self.kind {
            RequestKind::Http => "HTTP",
            RequestKind::GraphQl => "GraphQL",
            RequestKind::WebSocket => "WS",
            RequestKind::Grpc => "gRPC",
        };
        div()
            .flex_shrink_0()
            .h_full()
            .child(self.menu_trigger(
                cx,
                EditorMenu::Kind,
                ui::url_segment(
                    &theme,
                    "request-kind",
                    short,
                    theme.on_surface_variant,
                    theme.surface_container_low,
                    true,
                    false,
                ),
            ))
            .children(self.menu_overlay(
                cx,
                EditorMenu::Kind,
                self.menu_panel("request-kind-menu", items),
            ))
    }

    pub(crate) fn render_auth_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        self.render_select_picker(
            cx,
            EditorMenu::Auth,
            "auth-kind",
            "Auth",
            self.auth_kind.label().to_string(),
            AuthKind::all()
                .iter()
                .map(|kind| (kind.label().to_string(), *kind == self.auth_kind))
                .collect(),
            |this, index, cx| {
                this.auth_kind = AuthKind::all()[index];
                if this.auth_text.trim().is_empty() {
                    this.auth_text =
                        auth_to_lines(&auth_from_lines(this.auth_kind.kind_name(), ""));
                }
                this.auth_edit_key = None;
                if auth_keys(this.auth_kind).is_empty() {
                    this.active = Field::Auth;
                } else {
                    this.active = Field::AuthKey(0);
                    this.load_auth_buffer(0);
                    let text = this.auth_edit.clone();
                    this.cursor = TextCursor::at_end(&text);
                }
                this.dirty = true;
                cx.emit(EditorEvent::Changed);
            },
        )
    }

    pub(crate) fn render_body_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        self.render_select_picker(
            cx,
            EditorMenu::Body,
            "body-kind",
            "Body",
            self.body_kind.short_label().to_string(),
            BodyKind::all()
                .iter()
                .map(|kind| (kind.label().to_string(), *kind == self.body_kind))
                .collect(),
            |this, index, cx| {
                this.body_kind = BodyKind::all()[index];
                this.dirty = true;
                cx.emit(EditorEvent::Changed);
            },
        )
    }

    pub(crate) fn render_data_type_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        self.render_select_picker(
            cx,
            EditorMenu::DataType,
            "body-data-type",
            "Tipe data",
            self.raw_content_type.clone(),
            DATA_TYPES
                .iter()
                .map(|kind| (kind.to_string(), *kind == self.raw_content_type))
                .collect(),
            |this, index, cx| {
                this.raw_content_type = DATA_TYPES[index].to_string();
                this.dirty = true;
                cx.emit(EditorEvent::Changed);
            },
        )
    }

    pub(crate) fn render_gql_operation_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        let operations = [
            GqlOperation::Query,
            GqlOperation::Mutation,
            GqlOperation::Subscription,
        ];
        self.render_select_picker(
            cx,
            EditorMenu::GqlOperation,
            "gql-operation",
            "Operasi",
            self.gql_operation.label().to_string(),
            operations
                .iter()
                .map(|op| (op.label().to_string(), *op == self.gql_operation))
                .collect(),
            |this, index, _cx| {
                this.gql_operation = [
                    GqlOperation::Query,
                    GqlOperation::Mutation,
                    GqlOperation::Subscription,
                ][index];
                this.gql_selected.clear();
            },
        )
    }
}
