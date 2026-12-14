//! Render akar shell (rail+drawer+main+overlay).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Render for Shell {
    #[allow(clippy::too_many_lines)] // rakitan shell: rail+drawer+main+overlay
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame_started = std::time::Instant::now();
        let theme = self.theme;
        // Breakpoint responsif dari ukuran jendela aktual.
        let viewport = window.viewport_size();
        self.nav.viewport = (f32::from(viewport.width), f32::from(viewport.height));
        let compact = self.compact();
        // Konten utama di-scroll vertikal: panel panjang tidak
        // lagi terpotong/terdorong keluar jendela pendek.
        // Konten mengisi jendela: workbench split flex_1,
        // halaman scroll di wrapper-nya sendiri, tanpa ruang
        // kosong mati di bawah/samping.
        let mut content = div()
            .id("main-content")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .h_full()
            .flex()
            .flex_col()
            .gap_3();
        if self.services.import_loading {
            content = content.child(components::loading_state(
                &theme,
                "Mengimport collection...",
            ));
        }
        if let Some(error) = &self.services.import_error {
            content = content.child(
                components::error_banner(&theme, "import-error-retry", error, true).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        let path = this.services.last_import_path.clone();
                        if !path.is_empty() {
                            this.import_collection(&path, cx);
                        }
                    }),
                ),
            );
        }
        if self.services.runner_running {
            content = content.child(components::loading_state(&theme, "Runner berjalan..."));
        }
        let surface = self.nav.current().surface();
        if let Surface::Page(route) = surface {
            if let Some(gate) = self
                .nav
                .current()
                .info()
                .gate
                .filter(|gate| !self.gate_enabled(*gate))
            {
                let _ = gate;
                content = content.child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(self.render_beta_disabled(route, cx)),
                );
            } else {
                // Render lewat struct Screen terdaftar (Voyager).
                content = content.child(
                    div()
                        .id("page-scroll")
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .w_full()
                        .overflow_y_scroll()
                        .child(
                            div()
                                .w_full()
                                .min_h_full()
                                .flex()
                                .flex_col()
                                .child(page_screen(route).render(self, cx)),
                        ),
                );
            }
        } else if let Some(tab) = self.workbench.tabs.items.get(self.workbench.tabs.active) {
            content = content
                .child(
                    div()
                        .id("editor-scroll")
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .w_full()
                        .overflow_y_scroll()
                        .child(tab.editor.clone()),
                )
                .child(
                    components::splitter(&theme, "response-splitter", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                            this.nav.split_drag = Some((
                                SplitDrag::Response,
                                f32::from(event.position.y),
                                this.settings.response_height,
                            ));
                            cx.notify();
                        }),
                    ),
                );
            let panel = match tab.kind {
                RequestKind::WebSocket => div().child(tab.websocket.clone()),
                RequestKind::Grpc => div().child(tab.grpc.clone()),
                RequestKind::Http | RequestKind::GraphQl => div().child(tab.response.clone()),
            };
            content = content.child(
                panel
                    .w_full()
                    .min_w_0()
                    .flex_none()
                    .h(px(self.response_height())),
            );
        }
        let mut main_column = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .p(if compact { px(12.) } else { px(16.) });
        // D4: tab bar hanya di workbench; halaman penuh tanpa
        // strip tab inert.
        match surface {
            Surface::Workbench => {
                main_column = main_column.child(self.render_tab_bar(cx));
            }
            Surface::Page(route) => {
                main_column = main_column.child(self.render_page_header(route, cx));
            }
        }
        main_column = main_column.child(content);
        if self.overlays.terminal_open {
            // Terminal = dock bawah berukuran terbatas, bukan
            // panel yang mendorong editor keluar layar.
            main_column = main_column.child(
                div()
                    .flex_none()
                    .w_full()
                    .min_w_0()
                    .child(self.render_terminal(cx)),
            );
        }
        // Overlay (deferred+anchored): palette, menu env/style,
        // settings, notifikasi, changelog, about, onboarding.
        // Semuanya melayang di atas layout, tidak menggesernya.
        let mut overlays: Vec<Deferred> = Vec::new();
        if self.sidebar_collapsed() && self.nav.panel_overlay_open {
            // D2: drawer ciut -> panel overlay sementara di
            // atas konten (klik luar/Esc menutup), bukan hilang.
            let panel = div()
                .h(px((self.nav.viewport.1 - 32.).max(240.)))
                .flex()
                .child(self.render_drawer(true, cx));
            overlays.push(self.overlay(
                "panel-overlay",
                false,
                false,
                16.,
                panel,
                |this, cx| {
                    this.nav.panel_overlay_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if self.overlays.overflow_open {
            overlays.push(self.overlay(
                "overflow-overlay",
                false,
                true,
                60.,
                self.render_overflow_menu(cx),
                |this, cx| {
                    this.overlays.overflow_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if self.overlays.env_menu_open {
            overlays.push(self.overlay(
                "env-menu-overlay",
                false,
                true,
                60.,
                self.render_env_menu(cx),
                |this, cx| {
                    this.overlays.env_menu_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if self.overlays.style_menu_open {
            overlays.push(self.overlay(
                "style-menu-overlay",
                false,
                true,
                60.,
                self.render_style_menu(cx),
                |this, cx| {
                    this.overlays.style_menu_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if self.overlays.settings_open {
            let sheet = div()
                .id("settings-scroll")
                .w(px(680f32.min(self.nav.viewport.0 - 32.).max(300.)))
                .max_h(px((self.nav.viewport.1 - 84.).max(240.)))
                .overflow_y_scroll()
                .pr_1()
                .child(self.render_settings(cx));
            let sheet = div().child(sheet);
            overlays.push(self.overlay(
                "settings-overlay",
                false,
                true,
                60.,
                sheet,
                |this, cx| {
                    this.overlays.settings_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if self.overlays.notifications_open {
            overlays.push(self.overlay(
                "notifications-overlay",
                false,
                true,
                60.,
                self.render_notifications(cx),
                |this, cx| {
                    this.overlays.notifications_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if self.overlays.changelog_open {
            overlays.push(self.overlay(
                "changelog-overlay",
                true,
                false,
                64.,
                self.render_changelog(cx),
                |this, cx| {
                    this.overlays.changelog_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if self.overlays.about_open {
            overlays.push(self.overlay(
                "about-overlay",
                true,
                false,
                80.,
                self.render_about(cx),
                |this, cx| {
                    this.overlays.about_open = false;
                    cx.notify();
                },
                cx,
            ));
        }
        if !self.settings.onboarding_done {
            overlays.push(self.overlay(
                "onboarding-overlay",
                true,
                false,
                (self.nav.viewport.1 * 0.16).clamp(48., 140.),
                self.render_onboarding(cx),
                |_, _| {},
                cx,
            ));
        }
        if self.overlays.palette_open {
            overlays.push(self.overlay(
                "palette-overlay",
                true,
                false,
                (self.nav.viewport.1 * 0.1).clamp(48., 96.),
                self.render_palette(cx),
                |this, cx| {
                    this.overlays.palette_open = false;
                    cx.notify();
                },
                cx,
            ));
        }

        let frame_ms = frame_started.elapsed().as_secs_f32() * 1000.0;
        self.devtools.frame_ms.push(frame_ms);
        if self.devtools.frame_ms.len() > 120 {
            self.devtools
                .frame_ms
                .drain(..self.devtools.frame_ms.len() - 120);
        }
        self.devtools.last_frame = frame_started;
        // Akar jendela = backdrop style aktif (aurora/scanline/
        // kertas/wash/polos), isi ditambahkan sesudahnya.
        let mut root = theme
            .style()
            .backdrop(&theme)
            .text_size(px(f32::from(self.settings.font_size)
                * f32::from(self.settings.zoom_percent)
                / 100.0))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_root_key))
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                if let Some((drag, start, original)) = this.nav.split_drag {
                    let delta = match drag {
                        SplitDrag::Sidebar => f32::from(event.position.x) - start,
                        // Seret splitter ke atas = panel response
                        // lebih tinggi.
                        SplitDrag::Response => start - f32::from(event.position.y),
                    };
                    let value = (f32::from(original) + delta).round();
                    match drag {
                        SplitDrag::Sidebar => {
                            #[allow(clippy::cast_sign_loss)]
                            {
                                this.settings.sidebar_width = value.clamp(220., 420.) as u16;
                            }
                        }
                        SplitDrag::Response => {
                            #[allow(clippy::cast_sign_loss)]
                            {
                                this.settings.response_height = value.clamp(140., 720.) as u16;
                            }
                        }
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.nav.split_drag.take().is_some() {
                        this.persist_settings();
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .child(self.render_sidebar(cx))
                    .child(main_column),
            )
            .child(ui::status_bar(
                &theme,
                self.status_left.clone(),
                SharedString::from(format!(
                    "{} · env {} · {}",
                    self.status_right,
                    self.settings.active_environment.as_deref().unwrap_or("—"),
                    theme.style_id.label()
                )),
            ));
        for overlay in overlays {
            root = root.child(overlay);
        }
        root
    }
}
