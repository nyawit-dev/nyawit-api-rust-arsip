//! app: shell desktop GPUI Nyawit API — composition root saja.
//!
//! Di sini tidak ada fitur: hanya merakit entity fitur
//! (collections, editor, response), menghubungkan event-nya,
//! dan menjalankan mesin `nyawit-core`. Layout mengikuti
//! DESIGN.md: Sidebar -> Tabs -> Editor -> Response + status bar.

// Di Windows aplikasi GUI tidak membuka jendela konsol.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use ::ui::Theme;
use domain::models::ApiRequest;
use domain::ports::{CollectionRepository, HttpTransport};
use feature_collections::{CollectionsEvent, CollectionsView};
use feature_editor::{EditorEvent, EditorView};
use feature_response::ResponseView;
use gpui::{
    div, prelude::*, px, size, App, Bounds, Context, Entity, SharedString, Subscription, Window,
    WindowBounds, WindowOptions,
};
use nyawit_core::{HttpEngine, Storage};

mod ui;

struct Shell {
    theme: Theme,
    collections: Entity<CollectionsView>,
    editor: Entity<EditorView>,
    response: Entity<ResponseView>,
    status_left: SharedString,
    status_right: SharedString,
    _subscriptions: Vec<Subscription>,
}

impl Shell {
    fn new(cx: &mut Context<Self>) -> Self {
        let theme = Theme::obsidian();
        let stored = Storage::open_default()
            .and_then(|s| {
                CollectionRepository::load_collections(&s)
                    .map_err(|e| nyawit_core::StorageError::Io(std::io::Error::other(e.0)))
            })
            .unwrap_or_default();
        let collections = cx.new(|_| CollectionsView::new(theme, stored));
        let editor = cx.new(|cx| EditorView::new(theme, cx));
        let response = cx.new(|_| ResponseView::new(theme));

        // Event fitur -> shell: pilih request memuat editor,
        // Kirim menjalankan mesin core di background.
        let editor_for_select = editor.clone();
        let sub_select = cx.subscribe(&collections, move |_, _, event, cx| {
            let CollectionsEvent::Selected(request) = event;
            let request = request.clone();
            editor_for_select.update(cx, |editor, cx| editor.load_request(request, cx));
        });
        let sub_send = cx.subscribe(&editor, |this, _, event, cx| {
            let EditorEvent::Send(request) = event;
            this.send_request(request.clone(), cx);
        });

        Self {
            theme,
            collections,
            editor,
            response,
            status_left: "siap".into(),
            status_right: "local-first".into(),
            _subscriptions: vec![sub_select, sub_send],
        }
    }

    fn send_request(&mut self, request: ApiRequest, cx: &mut Context<Self>) {
        self.status_left = "mengirim...".into();
        cx.notify();

        // Ownership: request dipindah (move) ke task background;
        // hasil kembali lewat entity.update di thread UI.
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Runtime::new().expect("runtime tokio");
                    runtime.block_on(HttpEngine.send(&request))
                })
                .await;
            let () = entity.update(cx, |this, cx| {
                match result {
                    Ok(response) => {
                        this.status_left = format!("status {}", response.status).into();
                        this.status_right =
                            format!("{} ms · {} byte", response.duration_ms, response.size_bytes)
                                .into();
                        this.response
                            .update(cx, |view, cx| view.set_response(&response, cx));
                    }
                    Err(error) => {
                        this.status_left = format!("gagal: {error}").into();
                        this.response.update(cx, ResponseView::clear);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.bg)
            .text_color(theme.text)
            .child(
                div().flex().flex_1().child(self.collections.clone()).child(
                    div()
                        .flex_1()
                        .h_full()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_4()
                        .child(self.editor.clone())
                        .child(self.response.clone()),
                ),
            )
            .child(ui::status_bar(
                &theme,
                self.status_left.clone(),
                self.status_right.clone(),
            ))
    }
}

fn main() {
    nyawit_core::logging::init();
    // GPUI 0.3: backend platform (Wayland/X11/Metal/DirectX) dipilih
    // crate gpui_platform sesuai sistem operasi.
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1180.), px(760.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(Shell::new);
                let focus = view.read(cx).editor.read(cx).focus_handle();
                window.focus(&focus, cx);
                view
            },
        )
        .detach();
        cx.activate(true);
    });
}
