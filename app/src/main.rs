//! Nyawit API v2 — composition root desktop GPUI.
//!
//! Jendela custom: titlebar OS disembunyikan (`appears_transparent`
//! di Windows/macOS, `WindowDecorations::Client` di Linux) dan
//! aplikasi menggambar titlebar sendiri dengan area drag +
//! tombol minimize/maximize/close (lihat `shell::render`).
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod navigation;
mod panels;
mod screens;
mod shell;
#[allow(dead_code)]
mod state;
mod workbench;

use gpui::{
    point, prelude::*, px, size, App, Bounds, TitlebarOptions, WindowBounds, WindowDecorations,
    WindowOptions,
};
use shell::Shell;

fn main() {
    nyawit_core::logging::init();
    gpui_platform::application().run(|cx: &mut App| {
        cx.set_app_identity("dev.nyawit.api", "Nyawit API");
        let bounds = Bounds::centered(None, size(px(1360.), px(860.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(880.), px(540.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Nyawit API".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(12.), px(12.))),
                }),
                window_decorations: Some(WindowDecorations::Client),
                app_id: Some("dev.nyawit.api".to_string()),
                app_owns_titlebar_drag: true,
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(Shell::new);
                let focus = view.read(cx).focus_handle.clone();
                window.focus(&focus, cx);
                view
            },
        )
        .detach();
        cx.activate(true);
    });
}
