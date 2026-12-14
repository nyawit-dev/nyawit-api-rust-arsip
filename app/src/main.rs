//! app: shell desktop GPUI Nyawit API — composition root saja.
//!
//! Merakit fitur (collections, environments, history, editor,
//! response, websocket, grpc), mengelola tab request per jenis
//! (HTTP/GraphQL/WebSocket/gRPC), settings, dan menjalankan
//! mesin `nyawit-core` (termasuk sesi WebSocket, stream SSE,
//! introspection GraphQL, panggilan gRPC). Layout: Sidebar ->
//! Tabs -> Editor -> panel sesuai jenis + status bar.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

pub(crate) use ::ui::components::{self, ButtonVariant};
pub(crate) use ::ui::icons::{icon, icon_size, Icon};
pub(crate) use ::ui::style::{bordered_right, StyleId};
pub(crate) use ::ui::theme::typography;
pub(crate) use ::ui::Theme;
pub(crate) use std::collections::BTreeMap;
pub(crate) use std::rc::Rc;
pub(crate) use std::sync::atomic::{AtomicBool, Ordering};
pub(crate) use std::sync::mpsc::Receiver;
pub(crate) use std::sync::Arc;
pub(crate) use std::time::Duration;

pub(crate) use domain::actions::{
    action_for_chord, chord_from_parts, effective_keybindings, keybinding_conflicts,
    keybindings_to_text, parse_keybindings_text, search_palette, AppAction, PaletteAction,
    PaletteItem,
};
pub(crate) use domain::contract::{GrpcTransport, WebSocketTransport};
pub(crate) use domain::mock::MockServerConfig;
pub(crate) use domain::models::{
    ApiRequest, ApiResponse, Auth, ClientCert, Collection, Environment, RequestBody, RequestKind,
    ResponseExample, Settings, ThemeStyle,
};
pub(crate) use domain::response_tools::TimelineEntry;
pub(crate) use domain::scripting::{PromptFn, Variable};
pub(crate) use domain::usecases;
pub(crate) use domain::websocket::{WsConfig, WsLogEntry, WsState};
pub(crate) use domain::SessionState;
pub(crate) use feature_collections::{CollectionsEvent, CollectionsView};
pub(crate) use feature_cookies::{CookiesEvent, CookiesView};
pub(crate) use feature_editor::{EditorEvent, EditorView};
pub(crate) use feature_environments::{EnvironmentsEvent, EnvironmentsView};
pub(crate) use feature_git::{GitCommand, GitEvent, GitView};
pub(crate) use feature_grpc::{GrpcCallConfig, GrpcEvent, GrpcView};
pub(crate) use feature_history::{HistoryEvent, HistoryView};
pub(crate) use feature_mock::{MockEvent, MockView};
pub(crate) use feature_response::{ResponseEvent, ResponseView};
pub(crate) use feature_runner::{RunnerEvent, RunnerView};
pub(crate) use feature_websocket::{WebSocketEvent, WebSocketView};
pub(crate) use gpui::{
    anchored, deferred, div, point, prelude::*, px, size, Anchor, Animation, AnimationExt, App,
    Bounds, Context, Deferred, Entity, FocusHandle, KeyDownEvent, MouseButton, SharedString,
    Subscription, Window, WindowBounds, WindowOptions,
};
pub(crate) use nyawit_core::WsSessionHandle;

pub(crate) use crate::di::AppContainer;

mod di;
mod route;
mod screen;
mod ui;

pub(crate) use route::{BetaGate, PanelRoute, Route, SidebarSection, Surface, MODE_TABLE};

mod actions;
mod ai;
mod devtools_svc;
mod overlays_render;
mod render;
mod runner_svc;
mod screens;
mod screens2;
mod services;
mod settings_arms;
mod settings_arms2;
mod settings_render;
mod settings_svc;
mod shell;
mod sidebar;
mod state;
mod tabbar;
mod transport;
mod workbench;
mod workspace;

#[allow(clippy::wildcard_imports)]
pub(crate) use screen::{
    page_screen, AiIntent, Navigator, OverlayHost, SettingsScreen, TabNavigator,
};
#[allow(clippy::wildcard_imports)]
pub(crate) use state::*;
pub(crate) use sidebar::OverlayAlign;

static DEEP_LINK_ARG: std::sync::OnceLock<Option<domain::DeepLink>> = std::sync::OnceLock::new();

pub(crate) fn take_deep_link_arg() -> Option<domain::DeepLink> {
    DEEP_LINK_ARG.get().cloned().flatten()
}

fn main() {
    nyawit_core::logging::init();
    // Deep link dari argumen CLI: nyawit-api nyawit://settings/proxy
    let deep_link = std::env::args().find_map(|arg| domain::parse_deep_link(&arg));
    let _ = DEEP_LINK_ARG.set(deep_link);
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(880.), px(540.))),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(Shell::new);
                let focus = view
                    .read(cx)
                    .workbench
                    .tabs
                    .items
                    .first()
                    .map(|tab| tab.editor.read(cx).focus_handle());
                if let Some(focus) = focus {
                    window.focus(&focus, cx);
                }
                view
            },
        )
        .detach();
        cx.activate(true);
    });
}
