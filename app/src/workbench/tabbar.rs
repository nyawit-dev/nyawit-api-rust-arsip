//! Tab bar workbench + aksi atas (pemilih environment, menu
//! overflow) + field teks pengaturan bersama.

#[allow(clippy::wildcard_imports)] // modul internal satu crate
use crate::*;
use ::ui::Component as _;

impl Shell {
    pub(crate) fn render_tab_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        // Strip tab h32: scroll horizontal, tab tidak menyusut;
        // aksi kanan selalu terlihat (flex_none). Tab aktif
        // menyatu ke panel di bawah (folder-tab), jadi strip
        // tanpa padding bawah.
        let mut tabs = div()
            .id("tab-strip")
            .flex()
            .gap_1()
            .items_end()
            .flex_1()
            .min_w_0()
            .h(px(32.))
            .overflow_x_scroll();
        if self.sidebar_collapsed() {
            tabs = tabs.child(
                components::icon_button_tooltip(
                    &theme,
                    "sidebar-expand",
                    Icon::ChevronRight,
                    "Buka sidebar",
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.nav.viewport.0 < 1100. {
                        this.overlays.toggle(Overlay::Panel);
                    } else {
                        this.nav.sidebar_pref = Some(false);
                    }
                    cx.notify();
                })),
            );
        }
        for (index, tab) in self.workbench.tabs.items.iter().enumerate() {
            let (title, dirty, method_label) = {
                let editor = tab.editor.read(cx);
                let method_label = match tab.kind {
                    RequestKind::WebSocket => "WS".to_string(),
                    RequestKind::Grpc => "gRPC".to_string(),
                    RequestKind::Http | RequestKind::GraphQl => {
                        format!("{:?}", editor.build_request().method).to_uppercase()
                    }
                };
                (editor.title(), editor.is_dirty(), method_label)
            };
            let active = index == self.workbench.tabs.active;
            // Tombol tutup selalu ada (tab terakhir pun bisa
            // ditutup; keadaan kosong punya aksinya sendiri).
            let close_button =
                widgets::request_tab_close_button(&theme, ("tab-close", index), active)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.close_tab(index, cx);
                        }),
                    );
            tabs = tabs.child(
                widgets::request_tab(
                    &theme,
                    ("tab", index),
                    &title,
                    &method_label,
                    active,
                    dirty,
                    Some(close_button),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.workbench.tabs.active = index;
                        cx.notify();
                    }),
                ),
            );
        }
        tabs = tabs.child(
            components::icon_button_tooltip(&theme, "tab-new", Icon::Plus, "Tab baru (Ctrl+T)")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.add_tab(cx);
                    this.workbench.tabs.active = this.workbench.tabs.items.len() - 1;
                    cx.notify();
                })),
        );
        ::ui::style::bordered_bottom(
            div()
                .flex()
                .gap_2()
                .items_end()
                .w_full()
                .min_w_0()
                .flex_none()
                .child(tabs)
                .child(self.render_top_actions(cx)),
            theme.tokens().border_width.max(1.),
            theme.outline_variant,
        )
    }

    /// Bungkus trigger popover: canvas tak terlihat mencatat
    /// bounds trigger tiap frame agar popover menempel tepat
    /// di bawahnya. Wrapper tidak mengubah layout.
    fn popover_trigger(
        cell: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
        trigger: gpui::Stateful<gpui::Div>,
    ) -> gpui::Div {
        div()
            .relative()
            .flex_none()
            .child(
                canvas(move |bounds, _, _| cell.set(Some(bounds)), |_, (), _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(trigger)
    }

    /// Aksi atas minimal ala Bruno: pemilih environment +
    /// menu overflow. Di jendela sempit label environment
    /// dipersingkat; tooltip selalu nama penuh.
    pub(crate) fn render_top_actions(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let env_full = self
            .settings
            .active_environment
            .clone()
            .unwrap_or_else(|| "Tanpa environment".to_string());
        let env_label = match &self.settings.active_environment {
            Some(name) => short_label(name, if self.compact() { 10 } else { 20 }),
            None => "Environment".to_string(),
        };
        let env_button = components::with_tooltip(
            components::button_sized(
                &theme,
                "env-selector",
                if self.overlays.is_open(Overlay::EnvMenu) {
                    ButtonVariant::Tonal
                } else {
                    ButtonVariant::Outlined
                },
                Some(Icon::Globe),
                env_label,
                components::ControlSize::Sm,
                false,
            ),
            &theme,
            format!("Environment aktif: {env_full}"),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.overlays.toggle(Overlay::EnvMenu);
                this.overlays.close(Overlay::Overflow);
                cx.notify();
            }),
        );
        let overflow_button =
            components::icon_button_tooltip(&theme, "overflow-open", Icon::More, "Menu lainnya")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.overlays.toggle(Overlay::Overflow);
                    this.overlays.close(Overlay::EnvMenu);
                    cx.notify();
                }));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .pb_1()
            .child(Self::popover_trigger(
                self.overlays.env_anchor.clone(),
                env_button,
            ))
            .child(Self::popover_trigger(
                self.overlays.overflow_anchor.clone(),
                overflow_button,
            ))
    }

    pub(crate) fn setting_field(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: SettingField,
    ) -> gpui::Div {
        let theme = self.theme;
        let leading = match field {
            SettingField::ProxyUrl | SettingField::ProxyBypass | SettingField::ProxyPac => {
                Icon::Globe
            }
            SettingField::DotEnv
            | SettingField::GlobalVars
            | SettingField::PromptVars
            | SettingField::Keybindings => Icon::Code,
            SettingField::CustomCa | SettingField::ClientCerts => Icon::Key,
            SettingField::WorkspaceName => Icon::Layers,
        };
        let is_active = self.settings_ui.active_setting == Some(field);
        let display = if is_active {
            self.settings_ui.setting_cursor.render_marked(value)
        } else {
            value.to_string()
        };
        div().w_full().min_w_0().child(
            ::ui::Field::new(id, label, &display, is_active)
                .leading(leading)
                .multiline(Self::setting_is_multiline(field))
                .render(&theme)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.settings_ui.active_setting = Some(field);
                        this.settings_ui.setting_cursor =
                            ::ui::TextCursor::at_end(this.setting_text(field));
                        window.focus(&this.focus, cx);
                        cx.notify();
                    }),
                ),
        )
    }
}
