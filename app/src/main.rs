//! Nyawit API v2 — composition root desktop GPUI.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod navigation;
mod panels;
mod screens;
mod shell;
#[allow(dead_code)]
mod state;
mod workbench;

use gpui::{prelude::*, px, size, App, Bounds, WindowBounds, WindowOptions};
use shell::Shell;

fn main() {
    nyawit_core::logging::init();
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1360.), px(860.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(880.), px(540.))),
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
