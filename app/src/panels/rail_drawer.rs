//! Drawer kiri ala Bruno: header rapat + tab panel sama lebar
//! (Koleksi/Env/Cookie/Riwayat/Runner) + isi panel yang scroll.
//! Juga pembungkus overlay shell (modal vs popover non-modal).

#[allow(clippy::wildcard_imports)] // modul internal satu crate
use crate::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OverlayAlign {
    Start,
    Center,
    End,
}

impl Shell {
    /// Lebar viewport < 1100: drawer otomatis ciut supaya panel
    /// utama tetap lega; dibuka lagi sebagai overlay dari tab bar.
    pub(crate) fn sidebar_collapsed(&self) -> bool {
        self.nav.sidebar_pref.unwrap_or(self.nav.viewport.0 < 1100.)
    }

    /// Jendela sempit (<1280): padding konten rapat dan label
    /// environment di tab bar dipersingkat (tooltip nama penuh).
    pub(crate) fn compact(&self) -> bool {
        self.nav.viewport.0 < 1280.
    }

    /// Pastikan drawer terlihat: overlay bila jendela sempit,
    /// dock kembali bila ciut manual di jendela lebar.
    pub(crate) fn reveal_drawer(&mut self) {
        if self.sidebar_collapsed() {
            if self.nav.viewport.0 < 1100. {
                self.overlays.open(Overlay::Panel);
            } else {
                self.nav.sidebar_pref = Some(false);
            }
        }
    }

    /// Lebar drawer efektif: pilihan pengguna dibatasi proporsi
    /// viewport (maks 38%, 220..420).
    pub(crate) fn drawer_width(&self) -> f32 {
        let cap = (self.nav.viewport.0 * 0.38).clamp(220., 420.);
        f32::from(self.settings.sidebar_width).clamp(220., cap)
    }

    /// Tinggi panel response: default 45% tinggi jendela;
    /// setelah splitter diseret, nilai tersimpan dipakai,
    /// dibatasi 25..65% viewport.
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

    /// Bungkus panel overlay (`deferred` + `anchored`, tidak
    /// menggeser layout).
    ///
    /// - Modal (dialog): scrim selebar viewport yang memang
    ///   memblokir aplikasi; klik scrim menutup.
    /// - Non-modal (popover): TANPA lapisan scrim, jadi
    ///   aplikasi di belakang tetap bisa diklik; klik di luar
    ///   panel menutup lewat `on_mouse_down_out` (kecuali klik
    ///   pada trigger-nya sendiri, agar toggle tetap bekerja).
    ///   Bila `anchor_bounds` ada, popover menempel di bawah
    ///   trigger; selain itu di tepi sesuai `align`/`top`.
    #[allow(clippy::too_many_arguments)] // spesifikasi overlay shell
    pub(crate) fn overlay(
        &self,
        id: &'static str,
        modal: bool,
        align: OverlayAlign,
        top: f32,
        priority: usize,
        anchor_bounds: Option<Bounds<Pixels>>,
        panel: gpui::Div,
        on_close: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Deferred {
        let theme = self.theme;
        let (vw, vh) = self.nav.viewport;
        let on_close = Rc::new(on_close);
        let mut panel = panel.id((id, 1usize)).occlude().on_mouse_down(
            MouseButton::Left,
            cx.listener(|_, _, _, cx| cx.stop_propagation()),
        );
        if !modal {
            // Klik di luar panel menutup popover (handler
            // dipasang sebelum animasi membungkus elemen).
            let close = on_close.clone();
            panel = panel.on_mouse_down_out(cx.listener(
                move |this, event: &gpui::MouseDownEvent, _, cx| {
                    let on_trigger =
                        anchor_bounds.is_some_and(|bounds| bounds.contains(&event.position));
                    if !on_trigger {
                        close(this, cx);
                    }
                },
            ));
        }
        let panel = panel.with_animation(
            (id, 2usize),
            Animation::new(Duration::from_millis(140)).with_easing(gpui::ease_out_quint()),
            |el, delta| el.opacity(0.3 + 0.7 * delta).mt(px((1. - delta) * 8.)),
        );
        if modal {
            let close = on_close.clone();
            let mut layer = div()
                .id((id, 3usize))
                .w(px(vw.max(200.)))
                .h(px(vh))
                .flex()
                .items_start()
                .pt(px(top))
                .px_4()
                .pb_4()
                .bg(theme.scrim.opacity(0.45))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| close(this, cx)),
                )
                .child(panel);
            layer = match align {
                OverlayAlign::Start => layer.justify_start(),
                OverlayAlign::Center => layer.justify_center(),
                OverlayAlign::End => layer.justify_end(),
            };
            return deferred(
                anchored()
                    .anchor(Anchor::TopLeft)
                    .position(point(px(0.), px(0.)))
                    .snap_to_window()
                    .child(layer),
            )
            .with_priority(priority);
        }
        // Non-modal: panel saja, tanpa lapisan penutup layar.
        let anchored = match (anchor_bounds, align) {
            (Some(bounds), OverlayAlign::End) => anchored()
                .attach(bounds, Anchor::BottomRight)
                .anchor(Anchor::TopRight)
                .offset(point(px(0.), px(6.))),
            (Some(bounds), _) => anchored()
                .attach(bounds, Anchor::BottomLeft)
                .anchor(Anchor::TopLeft)
                .offset(point(px(0.), px(6.))),
            (None, OverlayAlign::Start) => anchored()
                .anchor(Anchor::TopLeft)
                .position(point(px(0.), px(top))),
            (None, OverlayAlign::Center) => anchored()
                .anchor(Anchor::TopCenter)
                .position(point(px(vw / 2.), px(top))),
            (None, OverlayAlign::End) => anchored()
                .anchor(Anchor::TopRight)
                .position(point(px(vw - 16.), px(top))),
        };
        deferred(anchored.snap_to_window_with_margin(px(8.)).child(panel)).with_priority(priority)
    }

    /// Satu tab drawer: lebar sama rata, tanpa wrap, label
    /// terpotong ellipsis bila drawer sempit.
    fn drawer_tab(
        &self,
        cx: &mut Context<Self>,
        mode: SidebarSection,
        selected: bool,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let info = mode.info();
        let bg = if selected {
            theme.row_selected_bg
        } else {
            gpui::Rgba {
                r: 0.,
                g: 0.,
                b: 0.,
                a: 0.,
            }
        };
        let hover = theme.row_hover_bg;
        let pressed = ::ui::theme::mix(theme.row_selected_bg, theme.on_surface, 0.12);
        div()
            .id(format!("drawer-tab-{}", info.id))
            .flex_1()
            .min_w_0()
            .h(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .px_1()
            .rounded(px(theme.tokens().radius_chip))
            .bg(bg)
            .cursor_pointer()
            .tab_index(0)
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed))
            .focus(move |s| s.bg(hover))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.text(typography::LABEL_LARGE))
                    .line_height(theme.line(typography::LABEL_LARGE))
                    .font_family(theme.tokens().label_font())
                    .text_color(if selected {
                        theme.on_surface
                    } else {
                        theme.on_surface_variant
                    })
                    .child(info.label),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.nav.go(mode);
                    cx.notify();
                }),
            )
    }

    /// Pemilih workspace ringkas: satu baris dropdown; daftar
    /// workspace + field buat-baru hanya muncul saat dibuka,
    /// jadi pohon koleksi tidak terdorong ke bawah.
    fn workspace_switcher(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let open = self.workspace.menu_open;
        let mut switcher = div().flex().flex_col().gap_1().min_w_0().flex_none().child(
            div()
                .id("workspace-switcher")
                .flex()
                .items_center()
                .gap_2()
                .h(px(28.))
                .px_2()
                .rounded(px(theme.tokens().radius_field))
                .bg(theme.surface_container)
                .cursor_pointer()
                .tab_index(0)
                .hover(|s| s.bg(theme.row_hover_bg))
                .child(icon(Icon::Layers, icon_size::SMALL, theme.primary))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(theme.text(typography::BODY_SMALL))
                        .line_height(theme.line(typography::BODY_SMALL))
                        .text_color(theme.on_surface)
                        .child(SharedString::from(self.workspace.registry.active.clone())),
                )
                .child(icon(
                    if open {
                        Icon::ChevronUp
                    } else {
                        Icon::ChevronDown
                    },
                    icon_size::SMALL,
                    theme.on_surface_variant,
                ))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.workspace.menu_open = !this.workspace.menu_open;
                        cx.notify();
                    }),
                ),
        );
        if open {
            let mut menu = components::menu_panel(&theme).w_full().min_w_0();
            for (index, workspace) in self.workspace.registry.workspaces.iter().enumerate() {
                let name = workspace.name.clone();
                let active = workspace.name == self.workspace.registry.active;
                menu = menu.child(
                    components::menu_item(
                        &theme,
                        ("workspace-item", index),
                        Some(Icon::Layers),
                        workspace.name.clone(),
                        active,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.workspace.menu_open = false;
                        this.switch_workspace(&name, cx);
                    })),
                );
            }
            menu = menu
                .child(components::menu_separator(&theme))
                .child(div().p_1().child(self.setting_field(
                    cx,
                    "workspace-new",
                    "Workspace baru (Enter)",
                    &self.workspace.name_text.clone(),
                    SettingField::WorkspaceName,
                )));
            switcher = switcher.child(menu);
        }
        switcher
    }

    /// Isi drawer sesuai tab aktif. Kontainer scroll hanya
    /// membungkus kolom ber-tinggi alami: semua anak
    /// `flex_none` (anak `flex_1` di dalam scroll menyusut
    /// mengikuti viewport dan memotong isi — bug Ronde 4).
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_drawer_body(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let effective = self.nav.all_tab;
        let mut tabs = div().flex().gap_1().flex_none().w_full().min_w_0();
        for info in crate::navigation::route::MODE_TABLE {
            tabs = tabs.child(self.drawer_tab(cx, info.mode, effective == info.panel));
        }
        let mut body = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .flex_none()
            .pb_2()
            .child(tabs)
            .child(components::divider(&theme));
        match effective {
            PanelRoute::Collections => {
                body = body.child(self.workspace_switcher(cx)).child(
                    div()
                        .flex_none()
                        .w_full()
                        .min_w_0()
                        .child(self.panels.collections.clone()),
                );
                if !self.session.recent_collections.is_empty() {
                    let mut recent = div().flex().flex_col().gap_1().flex_none().child(
                        div()
                            .text_size(theme.text(typography::LABEL_SMALL))
                            .line_height(theme.line(typography::LABEL_SMALL))
                            .text_color(theme.on_surface_variant)
                            .child("Terakhir dibuka"),
                    );
                    let mut chips = div().flex().flex_wrap().gap_1();
                    for (index, name) in self.session.recent_collections.iter().take(5).enumerate()
                    {
                        let name = name.clone();
                        chips = chips.child(
                            components::filter_chip(
                                &theme,
                                ("recent-collection", index),
                                short_label(&name, 24),
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.nav.go(SidebarSection::Collections);
                                    this.session.push_recent(&name);
                                    this.status_left = format!("Koleksi {name}").into();
                                    cx.notify();
                                },
                            )),
                        );
                    }
                    recent = recent.child(chips);
                    body = body.child(recent);
                }
            }
            PanelRoute::Environments => {
                body = body
                    .child(
                        div()
                            .flex_none()
                            .w_full()
                            .min_w_0()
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
                                .on_click(cx.listener(|this, _, _, cx| this.save_dotenv(cx))),
                            ),
                    );
            }
            PanelRoute::Cookies => {
                body = body.child(
                    div()
                        .flex_none()
                        .w_full()
                        .min_w_0()
                        .child(self.panels.cookies.clone()),
                );
            }
            PanelRoute::History => {
                body = body.child(
                    div()
                        .flex_none()
                        .w_full()
                        .min_w_0()
                        .child(self.panels.history.clone()),
                );
            }
            PanelRoute::Runner => {
                body = body.child(
                    div()
                        .flex_none()
                        .w_full()
                        .min_w_0()
                        .child(self.panels.runner.clone()),
                );
            }
        }
        body
    }

    /// Drawer utuh (header rapat + body scroll). `overlay_mode`
    /// = panel sementara saat ciut; tombol tutup menutup overlay.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_drawer(&self, overlay_mode: bool, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let can_dock = overlay_mode && self.nav.viewport.0 >= 1100.;
        let mut header = div()
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .flex_none()
            .h(px(32.))
            .child(icon(Icon::Nyawit, icon_size::MEDIUM, theme.primary))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(theme.tokens().label_font())
                    .text_size(theme.text(typography::TITLE_SMALL))
                    .line_height(theme.line(typography::TITLE_SMALL))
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
                .on_click(cx.listener(|this, _, _, cx| {
                    this.nav.sidebar_pref = Some(false);
                    this.overlays.close(Overlay::Panel);
                    cx.notify();
                })),
            );
        }
        header = header
            .child(
                components::icon_button_tooltip(
                    &theme,
                    "drawer-settings",
                    Icon::Settings,
                    "Pengaturan",
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.overlays.toggle(Overlay::Settings);
                    cx.notify();
                })),
            )
            .child(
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
                .on_click(cx.listener(move |this, _, _, cx| {
                    if overlay_mode {
                        this.overlays.close(Overlay::Panel);
                    } else {
                        this.nav.sidebar_pref = Some(true);
                    }
                    cx.notify();
                })),
            );
        bordered_right(
            div()
                .w(px(self.drawer_width()))
                .h_full()
                .flex_none()
                .min_h_0()
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap_2()
                .px_2()
                .py_2()
                .bg(theme.surface_container_low)
                .child(header)
                .child(components::divider(&theme))
                // Satu-satunya bagian drawer yang scroll; header
                // tetap di atas, status bar memesan ruang sendiri.
                .child(
                    div()
                        .id("sidebar-drawer-scroll")
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .w_full()
                        .overflow_y_scroll()
                        .pr_1()
                        .child(self.render_drawer_body(cx)),
                ),
            theme.tokens().border_width.max(1.),
            theme.outline_variant,
        )
    }

    /// Sidebar ala Bruno: satu drawer ramping ber-tab. Saat
    /// ciut lebarnya 0; tombol buka ada di tab bar.
    pub(crate) fn render_sidebar(&self, cx: &mut Context<Self>) -> gpui::Div {
        if self.sidebar_collapsed() {
            return div().flex_none().w(px(0.)).min_h_0();
        }
        div()
            .flex()
            .flex_none()
            .min_h_0()
            .overflow_hidden()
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
