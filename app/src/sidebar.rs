//! Modul: `sidebar` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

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
    /// Tinggi panel response efektif dibatasi 60% viewport.
    pub(crate) fn response_height(&self) -> f32 {
        let cap = (self.nav.viewport.1 * 0.6).clamp(160., 720.);
        f32::from(self.settings.response_height).clamp(140., cap)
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
        align_end: bool,
        top: f32,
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
            .w(px(vw))
            .h(px(vh))
            .flex()
            .items_start()
            .pt(px(top))
            .px_4()
            .pb_4()
            .bg(scrim)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| on_close(this, cx)),
            )
            .child(panel);
        layer = if align_end {
            layer.justify_end()
        } else {
            layer.justify_center()
        };
        deferred(
            anchored()
                .anchor(Anchor::TopLeft)
                .position(point(px(0.), px(0.)))
                .snap_to_window()
                .child(layer),
        )
        .with_priority(10)
    }
    /// Navigation rail M3 (kiri) + drawer (seksi terpilih).
    /// Rail "Semua" menampilkan seluruh seksi seperti sebelumnya.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_sidebar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let section = self.nav.section;
        let panel = section.panel();
        let collapsed = self.sidebar_collapsed();
        // Rail: sempit + bisa di-scroll vertikal, jadi 13 item
        // tetap terjangkau di jendela 600px tingginya.
        let mut rail = div()
            .id("nav-rail")
            .w(px(if self.compact() { 64. } else { 76. }))
            .flex_none()
            .h_full()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .py_3()
            .bg(theme.surface_container_low)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(44.))
                    .rounded(px(theme.tokens().radius_card))
                    .bg(theme.primary_container)
                    .child(icon(
                        Icon::Bolt,
                        icon_size::LARGE,
                        theme.on_primary_container,
                    )),
            )
            .child(
                components::icon_button_tooltip(
                    &theme,
                    "sidebar-toggle",
                    Icon::ChevronRight,
                    if collapsed {
                        "Tampilkan sidebar"
                    } else {
                        "Ciutkan sidebar"
                    },
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.nav.sidebar_pref = Some(!collapsed);
                        cx.notify();
                    }),
                ),
            );
        rail = bordered_right(
            rail,
            theme.tokens().border_width.max(1.),
            theme.outline_variant,
        );
        for info in MODE_TABLE {
            let candidate = info.mode;
            rail = rail.child(
                components::navigation_rail_item(
                    &theme,
                    format!("rail-{}", info.id),
                    info.icon,
                    info.label,
                    section == candidate,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.navigate(candidate, cx);
                        if this.sidebar_collapsed() {
                            this.nav.sidebar_pref = Some(false);
                            cx.notify();
                        }
                    }),
                ),
            );
        }
        rail = rail.child(components::divider(&theme)).child(
            components::navigation_rail_item(
                &theme,
                "rail-settings",
                Icon::Settings,
                "Settings",
                self.overlays.settings_open,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.overlays.settings_open = !this.overlays.settings_open;
                    cx.notify();
                }),
            ),
        );
        if collapsed {
            return div().flex().flex_none().h_full().child(rail);
        }
        // Drawer: header tetap, isi di-scroll; lebar dibatasi
        // proporsi viewport (lihat `drawer_width`).
        let mut body = div()
            .id("sidebar-drawer-scroll")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .pr_1();
        // Switcher multi-workspace + buat workspace baru.
        {
            let mut switcher = div().flex().flex_col().gap_1().min_w_0().child(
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
                        cx.listener(move |this, _, _, cx| {
                            this.switch_workspace(&name, cx);
                        }),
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
        }
        if matches!(section, SidebarSection::Git) {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Git Studio di panel utama. Token push/pull: env NYAWIT_GIT_TOKEN."),
            );
        }
        if matches!(section, SidebarSection::Specs) {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("API specs + sinkron OpenAPI di panel utama."),
            );
        }
        if matches!(section, SidebarSection::Ai) {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Asisten AI di panel utama; penyedia di Preferences > AI."),
            );
        }
        if matches!(panel, PanelRoute::All | PanelRoute::Environments) {
            body = body.child(self.panels.environments.clone()).child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .min_w_0()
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
        if matches!(panel, PanelRoute::All | PanelRoute::Collections) {
            body = body.child(self.panels.collections.clone());
        }
        if panel == PanelRoute::Runner {
            body = body.child(self.panels.runner.clone());
        }
        if matches!(section, SidebarSection::Mock) {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Dashboard + editor route mock di panel utama. CLI: mock serve collection.yaml --port 4010"),
            );
        }
        if !self.session.recent_collections.is_empty()
            && matches!(panel, PanelRoute::All | PanelRoute::Collections)
        {
            body = body.child(div().text_sm().text_color(theme.text_muted).child(
                SharedString::from(format!(
                    "Terakhir dibuka: {}",
                    short_label(&self.session.recent_collections.join(", "), 90)
                )),
            ));
        }
        if matches!(panel, PanelRoute::All | PanelRoute::Cookies) {
            body = body.child(self.panels.cookies.clone());
        }
        if matches!(panel, PanelRoute::All | PanelRoute::History) {
            body = body.child(self.panels.history.clone());
        }
        let drawer = bordered_right(
            div()
                .w(px(self.drawer_width()))
                .flex_none()
                .h_full()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .bg(theme.surface_container_low)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(div().flex_none().child(icon(
                            Icon::Bolt,
                            icon_size::LARGE,
                            theme.primary,
                        )))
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
                        )
                        .child(
                            components::icon_button_tooltip(
                                &theme,
                                "sidebar-collapse",
                                Icon::ChevronRight,
                                "Ciutkan sidebar",
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.nav.sidebar_pref = Some(true);
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .child(components::divider(&theme))
                .child(body),
            theme.tokens().border_width.max(1.),
            theme.outline_variant,
        );
        div()
            .flex()
            .flex_none()
            .h_full()
            .child(rail)
            .child(drawer)
            .child(
                components::splitter(&theme, "sidebar-splitter", true).on_mouse_down(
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
