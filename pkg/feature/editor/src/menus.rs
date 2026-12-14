//! Modul: `menus` (pecahan lib.rs tahap 2, mekanis).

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
            .child(
                canvas(move |bounds, _, _| cell.set(Some(bounds)), |_, (), _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(trigger.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.open_menu = if this.open_menu == Some(menu) {
                        None
                    } else {
                        Some(menu)
                    };
                    cx.notify();
                }),
            ))
    }
    /// Overlay menu terbuka: deferred+anchored menempel di
    /// bawah trigger (flip ke atas/samping bila tak muat),
    /// di atas semua konten tanpa reflow. Klik di luar menu
    /// (dan di luar trigger, agar toggle tetap bekerja)
    /// menutupnya.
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
        let content = content.on_mouse_down_out(cx.listener(
            move |this, event: &gpui::MouseDownEvent, _, cx| {
                let on_trigger = trigger_cell
                    .get()
                    .is_some_and(|bounds| bounds.contains(&event.position));
                if !on_trigger && this.open_menu == Some(menu) {
                    this.open_menu = None;
                    cx.notify();
                }
            },
        ));
        let anchored = match cell.get() {
            Some(bounds) => anchored()
                .attach(bounds, Anchor::BottomLeft)
                .anchor(Anchor::TopLeft),
            None => anchored().position(point(px(16.), px(16.))),
        };
        Some(
            deferred(
                anchored
                    .offset(point(px(0.), px(4.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(content),
            )
            .with_priority(10)
            .into_any_element(),
        )
    }
    pub(crate) fn render_method_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let method = self.method;
        let mut menu = ui::menu_surface(&theme, "method-menu");
        for candidate in Method::all() {
            menu = menu.child(
                ui::method_option(
                    &theme,
                    ("method", candidate as usize),
                    &candidate.to_string(),
                    candidate == method,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.method = candidate;
                        this.open_menu = None;
                        this.dirty = true;
                        cx.emit(EditorEvent::Changed);
                        cx.notify();
                    }),
                ),
            );
        }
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
            .children(self.menu_overlay(cx, EditorMenu::Method, menu))
    }
    /// Trigger + overlay satu menu pilihan generik: label
    /// trigger, opsi (label, terpilih), aksi saat memilih
    /// (indeks opsi). Menu menutup otomatis setelah memilih.
    pub(crate) fn render_select_picker(
        &self,
        cx: &mut Context<Self>,
        menu: EditorMenu,
        trigger_id: &'static str,
        trigger_label: String,
        options: Vec<(String, bool)>,
        on_select: impl Fn(&mut Self, usize, &mut Context<Self>) + 'static,
    ) -> gpui::Div {
        let theme = self.theme;
        let on_select = Rc::new(on_select);
        let mut surface = ui::menu_surface(&theme, format!("{trigger_id}-menu"));
        for (index, (label, selected)) in options.into_iter().enumerate() {
            let on_select = on_select.clone();
            surface = surface.child(
                ui::menu_item(&theme, (trigger_id, index), &label, selected).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.open_menu = None;
                        on_select(this, index, cx);
                        cx.notify();
                    }),
                ),
            );
        }
        div()
            .flex_shrink_0()
            .child(
                self.menu_trigger(
                    cx,
                    menu,
                    components::button(
                        &theme,
                        trigger_id,
                        ButtonVariant::Outlined,
                        Some(Icon::ChevronDown),
                        trigger_label,
                    )
                    .px_3(),
                ),
            )
            .children(self.menu_overlay(cx, menu, surface))
    }
    /// Pemilih jenis ringkas sebagai segmen pertama grup URL
    /// bar (label pendek: HTTP/GraphQL/WS/gRPC).
    pub(crate) fn render_kind_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut menu = ui::menu_surface(&theme, "request-kind-menu");
        for candidate in RequestKind::all() {
            menu = menu.child(
                ui::menu_item(
                    &theme,
                    ("request-kind", candidate as usize),
                    candidate.label(),
                    candidate == self.kind,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.kind = candidate;
                        if this.kind == RequestKind::GraphQl && this.body_kind == BodyKind::None {
                            this.body_kind = BodyKind::GraphQl;
                            this.method = Method::Post;
                        }
                        this.open_menu = None;
                        this.dirty = true;
                        cx.emit(EditorEvent::KindChanged(this.kind));
                        cx.emit(EditorEvent::Changed);
                        cx.notify();
                    }),
                ),
            );
        }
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
                    theme.surface_container,
                    true,
                    false,
                ),
            ))
            .children(self.menu_overlay(cx, EditorMenu::Kind, menu))
    }
    pub(crate) fn render_auth_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        self.render_select_picker(
            cx,
            EditorMenu::Auth,
            "auth-kind",
            format!("Auth: {}", self.auth_kind.label()),
            AuthKind::all()
                .iter()
                .map(|kind| (kind.label().to_string(), *kind == self.auth_kind))
                .collect(),
            |this, index, _cx| {
                this.auth_kind = AuthKind::all()[index];
                if this.auth_text.trim().is_empty() {
                    this.auth_text =
                        auth_to_lines(&auth_from_lines(this.auth_kind.kind_name(), ""));
                }
                this.dirty = true;
            },
        )
    }
    pub(crate) fn render_body_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        self.render_select_picker(
            cx,
            EditorMenu::Body,
            "body-kind",
            format!("Body: {}", self.body_kind.short_label()),
            BodyKind::all()
                .iter()
                .map(|kind| (kind.label().to_string(), *kind == self.body_kind))
                .collect(),
            |this, index, _cx| {
                this.body_kind = BodyKind::all()[index];
                this.dirty = true;
            },
        )
    }
    pub(crate) fn render_data_type_picker(&self, cx: &mut Context<Self>) -> gpui::Div {
        self.render_select_picker(
            cx,
            EditorMenu::DataType,
            "body-data-type",
            format!("Data type: {}", self.raw_content_type),
            DATA_TYPES
                .iter()
                .map(|kind| (kind.to_string(), *kind == self.raw_content_type))
                .collect(),
            |this, index, _cx| {
                this.raw_content_type = DATA_TYPES[index].to_string();
                this.dirty = true;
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
            format!("Operasi: {}", self.gql_operation.label()),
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
