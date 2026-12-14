//! Render akar shell: drawer + tab bar + workbench + status
//! bar + tumpukan overlay. Area utama selalu workbench.

#[allow(clippy::wildcard_imports)] // modul internal satu crate
use crate::*;

impl Render for Shell {
    #[allow(clippy::too_many_lines)] // rakitan shell utuh
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame_started = std::time::Instant::now();
        let theme = self.theme;
        let viewport = window.viewport_size();
        self.nav.viewport = (f32::from(viewport.width), f32::from(viewport.height));
        let compact = self.compact();

        // Konten workbench mengisi jendela: editor flex_1,
        // splitter, response tinggi tetap. Banner import/runner
        // TIDAK di kolom ini (menggeser layout) melainkan
        // overlay melayang di bawah tab bar.
        let mut content = div()
            .id("main-content")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .flex()
            .flex_col()
            .gap_1();
        if let Some(tab) = self.workbench.tabs.items.get(self.workbench.tabs.active) {
            // Highlight {{variabel}} di response: nama dikenal
            // dari editor aktif hijau, sisa token merah.
            let known_vars = tab.editor.read(cx).known_var_names();
            tab.response
                .update(cx, |view, cx| view.set_known_vars(known_vars, cx));
            content = content
                .child(
                    div()
                        .id("editor-panel")
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .w_full()
                        .flex()
                        .flex_col()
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
                RequestKind::WebSocket => div()
                    .id("ws-panel-scroll")
                    .overflow_y_scroll()
                    .child(tab.websocket.clone()),
                RequestKind::Grpc => div()
                    .id("grpc-panel-scroll")
                    .overflow_y_scroll()
                    .child(tab.grpc.clone()),
                RequestKind::Http | RequestKind::GraphQl => div()
                    .id("http-panel-box")
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .overflow_hidden()
                    .child(tab.response.clone()),
            };
            content = content.child(
                panel
                    .w_full()
                    .min_w_0()
                    .flex_none()
                    .h(px(self.response_height())),
            );
        } else {
            // Tanpa tab: keadaan kosong dengan aksi, bukan ruang hampa.
            content = content.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .child(components::empty_state(
                        &theme,
                        Icon::Folder,
                        "Belum ada tab terbuka",
                        "Buat tab request baru, atau import koleksi yang sudah ada.",
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                components::button(
                                    &theme,
                                    "empty-new-tab",
                                    ButtonVariant::Filled,
                                    Some(Icon::Plus),
                                    "Tab baru",
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| {
                                        this.execute_action(AppAction::NewTab, window, cx);
                                    },
                                )),
                            )
                            .child(
                                components::button(
                                    &theme,
                                    "empty-import",
                                    ButtonVariant::Outlined,
                                    Some(Icon::Import),
                                    "Import koleksi",
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| {
                                        this.execute_action(AppAction::Import, window, cx);
                                    },
                                )),
                            ),
                    ),
            );
        }

        let main_column = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_1()
            .px(if compact { px(8.) } else { px(10.) })
            .pt_1()
            .pb_2()
            .child(self.render_tab_bar(cx))
            .child(content);

        // Banner melayang (import/runner): overlay di bawah
        // tab bar, tidak menggeser editor/response.
        let mut banners: Vec<Deferred> = Vec::new();
        let mut banner = div()
            .flex()
            .flex_col()
            .gap_1()
            .w(px(520f32.min(self.nav.viewport.0 - 32.).max(260.)));
        let mut has_banner = false;
        if self.services.import_loading {
            has_banner = true;
            banner = banner.child(components::loading_state(&theme, "Mengimport koleksi…"));
        }
        if let Some(error) = &self.services.import_error {
            has_banner = true;
            banner = banner.child(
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
            has_banner = true;
            banner = banner.child(components::loading_state(&theme, "Runner berjalan…"));
        }
        if has_banner {
            banners.push(
                deferred(
                    anchored()
                        .anchor(Anchor::TopCenter)
                        .position(point(px(self.nav.viewport.0 / 2.), px(44.)))
                        .snap_to_window_with_margin(px(8.))
                        .child(banner.occlude()),
                )
                .with_priority(5),
            );
        }

        // Tumpukan overlay: urutan render/z = urutan stack,
        // Esc menutup teratas. Dialog modal berscrim; popover
        // non-modal menempel ke trigger tanpa memblokir app.
        let stack: Vec<Overlay> = self.overlays.host.iter().copied().collect();
        let mut overlays: Vec<Deferred> = Vec::new();
        for (index, overlay_kind) in stack.into_iter().enumerate() {
            let priority = 10 + index;
            let (id, modal, align, top, anchor_bounds, panel) = match overlay_kind {
                Overlay::Panel => {
                    if !self.sidebar_collapsed() {
                        continue;
                    }
                    (
                        "panel-overlay",
                        false,
                        OverlayAlign::Start,
                        0.,
                        None,
                        div()
                            .h(px((self.nav.viewport.1 - 24.).max(240.)))
                            .flex()
                            .shadow_lg()
                            .child(self.render_drawer(true, cx)),
                    )
                }
                Overlay::Overflow => (
                    "overflow-overlay",
                    false,
                    OverlayAlign::End,
                    40.,
                    self.overlays.overflow_anchor.get(),
                    self.render_overflow_menu(cx),
                ),
                Overlay::EnvMenu => (
                    "env-menu-overlay",
                    false,
                    OverlayAlign::End,
                    40.,
                    self.overlays.env_anchor.get(),
                    self.render_env_menu(cx),
                ),
                Overlay::Settings => (
                    "settings-overlay",
                    true,
                    OverlayAlign::Center,
                    40.,
                    None,
                    self.render_settings(cx),
                ),
                Overlay::Notifications => (
                    "notifications-overlay",
                    false,
                    OverlayAlign::End,
                    40.,
                    None,
                    self.render_notifications(cx),
                ),
                Overlay::Changelog => (
                    "changelog-overlay",
                    true,
                    OverlayAlign::Center,
                    56.,
                    None,
                    self.render_changelog(cx),
                ),
                Overlay::About => (
                    "about-overlay",
                    true,
                    OverlayAlign::Center,
                    72.,
                    None,
                    self.render_about(cx),
                ),
                Overlay::Palette => (
                    "palette-overlay",
                    true,
                    OverlayAlign::Center,
                    (self.nav.viewport.1 * 0.1).clamp(48., 96.),
                    None,
                    self.render_palette(cx),
                ),
            };
            overlays.push(self.overlay(
                id,
                modal,
                align,
                top,
                priority,
                anchor_bounds,
                panel,
                move |this, cx| {
                    this.overlays.close(overlay_kind);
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

        let env_label = format!(
            "env {}",
            self.settings.active_environment.as_deref().unwrap_or("—")
        );
        let mut root = theme
            .style()
            .backdrop(&theme)
            .text_size(theme.text(typography::BODY_MEDIUM))
            .line_height(theme.line(typography::BODY_MEDIUM))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_root_key))
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                if let Some((drag, start, original)) = this.nav.split_drag {
                    let delta = match drag {
                        SplitDrag::Sidebar => f32::from(event.position.x) - start,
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
                // Baris isi memesan sisa tinggi di atas status
                // bar h24.
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_hidden()
                    .child(self.render_sidebar(cx))
                    .child(main_column),
            )
            .child(widgets::status_bar(
                &theme,
                self.status_left.clone(),
                self.status_right.clone(),
                env_label,
            ));
        for banner in banners {
            root = root.child(banner);
        }
        for overlay in overlays {
            root = root.child(overlay);
        }
        root
    }
}
