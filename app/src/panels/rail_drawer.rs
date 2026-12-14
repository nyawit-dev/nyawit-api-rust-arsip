//! Modul: `sidebar` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;
use ::ui::Component as _;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OverlayAlign {
    Start,
    Center,
    End,
}

impl Shell {
    /// Lebar viewport < 1100: drawer sidebar otomatis ciut
    /// (rail saja) supaya panel utama tetap lega di 1024px.
    pub(crate) fn sidebar_collapsed(&self) -> bool {
        self.nav.sidebar_pref.unwrap_or(self.nav.viewport.0 < 1100.)
    }
    /// Jendela sempit: aksi tab bar jadi icon-only + tooltip,
    /// padding konten lebih rapat.
    pub(crate) fn compact(&self) -> bool {
        self.nav.viewport.0 < 1280.
    }
    /// Lebar drawer efektif: pilihan pengguna dibatasi proporsi
    /// viewport (maks 38%, 220..420) agar tak menelan layar kecil.
    pub(crate) fn drawer_width(&self) -> f32 {
        let cap = (self.nav.viewport.0 * 0.38).clamp(220., 420.);
        f32::from(self.settings.sidebar_width).clamp(220., cap)
    }
    /// Tinggi panel response: default proporsional 45% tinggi
    /// jendela (split editor/response ~55/45, mengisi jendela
    /// berapa pun tingginya); setelah pengguna menyeret
    /// splitter, nilai tersimpan dipakai, dibatasi 25..65%
    /// viewport agar editor tidak tenggelam/terjepit.
    pub(crate) fn response_height(&self) -> f32 {
        let viewport_h = self.nav.viewport.1.max(400.);
        let stored = f32::from(self.settings.response_height);
        // 320 = default lama yang belum pernah diseret.
        let wanted = if (stored - 320.).abs() < f32::EPSILON {
            viewport_h * 0.45
        } else {
            stored
        };
        wanted.clamp(viewport_h * 0.25, viewport_h * 0.65)
    }
    /// Bungkus panel overlay: `deferred` + `anchored` (absolute,
    /// snap ke tepi jendela) di atas scrim selebar viewport.
    /// Membuka overlay tidak pernah menggeser layout di bawahnya;
    /// klik di scrim (luar panel) menutup lewat `on_close`,
    /// klik di panel berhenti propagasinya. Panel masuk dengan
    /// fade+geser halus (menghormati reduce-motion GPUI).
    #[allow(clippy::too_many_arguments)] // spesifikasi overlay shell
    pub(crate) fn overlay(
        &self,
        id: &'static str,
        modal: bool,
        align: OverlayAlign,
        left_inset: f32,
        top: f32,
        priority: usize,
        panel: gpui::Div,
        on_close: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Deferred {
        let theme = self.theme;
        let (vw, vh) = self.nav.viewport;
        let scrim = if modal {
            theme.scrim.opacity(0.45)
        } else {
            theme.scrim.opacity(0.)
        };
        let panel = panel
            .id((id, 1usize))
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .with_animation(
                (id, 2usize),
                Animation::new(Duration::from_millis(140)).with_easing(gpui::ease_out_quint()),
                |el, delta| el.opacity(0.3 + 0.7 * delta).mt(px((1. - delta) * 8.)),
            );
        let mut layer = div()
            .id((id, 3usize))
            .w(px((vw - left_inset).max(200.)))
            .h(px(vh))
            .flex()
            .items_start()
            .pt(px(top))
            .bg(scrim)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| on_close(this, cx)),
            )
            .child(panel);
        if left_inset == 0. {
            layer = layer.px_4().pb_4();
        }
        layer = match align {
            OverlayAlign::Start => layer.justify_start(),
            OverlayAlign::Center => layer.justify_center(),
            OverlayAlign::End => layer.justify_end(),
        };
        deferred(
            anchored()
                .anchor(Anchor::TopLeft)
                .position(point(px(left_inset), px(0.)))
                .snap_to_window()
                .child(layer),
        )
        .with_priority(priority)
    }

    /// Isi drawer untuk satu `PanelRoute` saja. Panel "Semua"
    /// ber-tab (Koleksi/Env/Cookie/Riwayat), tidak menumpuk.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_drawer_body(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        // Ala Bruno: drawer selalu ber-tab Koleksi/Env/Cookie/
        // Riwayat, tidak mengikuti mode rail (rail sudah hilang).
        let panel = PanelRoute::All;
        let effective = self.nav.all_tab;
        let mut body = div()
            .id("sidebar-drawer-scroll")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3();
        if panel == PanelRoute::All {
            let mut tabs = div().flex().flex_wrap().gap_1().flex_none();
            for (id, label, candidate) in [
                ("all-collections", "Koleksi", PanelRoute::Collections),
                ("all-env", "Env", PanelRoute::Environments),
                ("all-cookies", "Cookie", PanelRoute::Cookies),
                ("all-history", "Riwayat", PanelRoute::History),
            ] {
                tabs = tabs.child(
                    ::ui::Chip::new(id, label)
                        .selected(effective == candidate)
                        .render(&theme)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.nav.all_tab = candidate;
                                cx.notify();
                            }),
                        ),
                );
            }
            body = body.child(tabs).child(components::divider(&theme));
        }
        if effective == PanelRoute::Collections {
            // Switcher workspace hanya di panel Koleksi.
            let mut switcher = div().flex().flex_col().gap_1().min_w_0().flex_none().child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Workspace"),
            );
            let mut chips = div().flex().flex_wrap().gap_1();
            for (index, workspace) in self.workspace.registry.workspaces.iter().enumerate() {
                let name = workspace.name.clone();
                chips = chips.child(
                    components::filter_chip(
                        &theme,
                        format!("workspace-{index}"),
                        short_label(&workspace.name, 24),
                        workspace.name == self.workspace.registry.active,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| this.switch_workspace(&name, cx)),
                    ),
                );
            }
            switcher = switcher.child(chips).child(self.setting_field(
                cx,
                "workspace-new",
                "Workspace baru (Enter)",
                &self.workspace.name_text.clone(),
                SettingField::WorkspaceName,
            ));
            body = body.child(switcher).child(components::divider(&theme));
            body = body.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.panels.collections.clone()),
            );
            if !self.session.recent_collections.is_empty() {
                body = body.child(
                    div()
                        .flex_none()
                        .text_sm()
                        .text_color(theme.text_muted)
                        .child(SharedString::from(format!(
                            "Terakhir dibuka: {}",
                            short_label(&self.session.recent_collections.join(", "), 90)
                        ))),
                );
            }
        }
        if effective == PanelRoute::Environments {
            body = body
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(self.panels.environments.clone()),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .min_w_0()
                        .flex_none()
                        .child(components::section_title(&theme, Icon::Code, "File .env"))
                        .child(self.setting_field(
                            cx,
                            "dotenv-editor",
                            ".env folder data (KUNCI=nilai per baris, # komentar)",
                            &self.settings_ui.dotenv_text.clone(),
                            SettingField::DotEnv,
                        ))
                        .child(
                            components::button(
                                &theme,
                                "dotenv-save",
                                ButtonVariant::Tonal,
                                Some(Icon::Save),
                                "Simpan .env",
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.save_dotenv(cx)),
                            ),
                        ),
                );
        }
        if effective == PanelRoute::Runner {
            body = body.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.panels.runner.clone()),
            );
        }
        if effective == PanelRoute::Cookies {
            body = body.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.panels.cookies.clone()),
            );
        }
        if effective == PanelRoute::History {
            body = body.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.panels.history.clone()),
            );
        }
        body
    }

    /// Drawer utuh (header + body). `overlay_mode` = panel
    /// sementara saat ciut (D2), tombol tutup menutup overlay.
    pub(crate) fn render_drawer(&self, overlay_mode: bool, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let can_dock = overlay_mode && self.nav.viewport.0 >= 1100.;
        let mut header = div()
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .flex_none()
            .child(
                div()
                    .flex_none()
                    .child(icon(Icon::Bolt, icon_size::LARGE, theme.primary)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(theme.tokens().label_font())
                    .text_size(theme.text(typography::TITLE_LARGE))
                    .font_weight(theme.tokens().label_weight)
                    .text_color(theme.on_surface)
                    .child(SharedString::from(
                        theme.tokens().transform_label("Nyawit API"),
                    )),
            );
        if can_dock {
            header = header.child(
                components::icon_button_tooltip(
                    &theme,
                    "sidebar-pin",
                    Icon::ChevronRight,
                    "Sematkan sidebar",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.nav.sidebar_pref = Some(false);
                        this.overlays.close(Overlay::Panel);
                        cx.notify();
                    }),
                ),
            );
        }
        header = header.child(
            components::icon_button_tooltip(&theme, "drawer-settings", Icon::Settings, "Settings")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.overlays.toggle(Overlay::Settings);
                        cx.notify();
                    }),
                ),
        );
        header = header.child(
            components::icon_button_tooltip(
                &theme,
                "sidebar-collapse",
                if overlay_mode {
                    Icon::Close
                } else {
                    Icon::ChevronLeft
                },
                if overlay_mode {
                    "Tutup panel"
                } else {
                    "Ciutkan sidebar"
                },
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if overlay_mode {
                        this.overlays.close(Overlay::Panel);
                    } else {
                        this.nav.sidebar_pref = Some(true);
                    }
                    cx.notify();
                }),
            ),
        );
        bordered_right(
            div()
                .w(px(self.drawer_width()))
                .flex_none()
                .h_full()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .bg(theme.surface_container_low)
                .child(header)
                .child(components::divider(&theme))
                .child(self.render_drawer_body(cx)),
            theme.tokens().border_width.max(1.),
            theme.outline_variant,
        )
    }

    /// Sidebar ala Bruno: satu drawer ramping (Koleksi/Env/
    /// Cookie/Riwayat), tanpa rail 13 mode. Saat ciut hanya
    /// strip ikon buka + Settings.
    pub(crate) fn render_sidebar(&self, cx: &mut Context<Self>) -> gpui::Div {
        if self.sidebar_collapsed() {
            let theme = self.theme;
            return bordered_right(
                div()
                    .w(px(44.))
                    .flex_none()
                    .h_full()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .py_3()
                    .bg(theme.surface_container_low)
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            "sidebar-expand",
                            Icon::ChevronRight,
                            "Buka sidebar",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.nav.sidebar_pref = Some(false);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(div().flex_1())
                    .child(
                        components::icon_button_tooltip(
                            &theme,
                            "sidebar-settings",
                            Icon::Settings,
                            "Settings",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.overlays.toggle(Overlay::Settings);
                                cx.notify();
                            }),
                        ),
                    ),
                theme.tokens().border_width.max(1.),
                theme.outline_variant,
            );
        }
        div()
            .flex()
            .flex_none()
            .h_full()
            .child(self.render_drawer(false, cx))
            .child(
                components::splitter(&self.theme, "sidebar-splitter", true).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                        this.nav.split_drag = Some((
                            SplitDrag::Sidebar,
                            f32::from(event.position.x),
                            this.settings.sidebar_width,
                        ));
                        cx.notify();
                    }),
                ),
            )
    }
}
