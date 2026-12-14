//! Modul: `render_root` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EventEmitter<EditorEvent> for EditorView {}

impl Render for EditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let url = self.display_value(Field::Url, &self.url.clone());
        let active = self.active;
        let kind = self.kind;
        let method_picker = self.render_method_picker(cx);
        let (send_label, send_icon) = match kind {
            RequestKind::Http | RequestKind::GraphQl => ("Kirim", Icon::Send),
            RequestKind::WebSocket => ("Hubungkan", Icon::Plug),
            RequestKind::Grpc => ("Panggil", Icon::Bolt),
        };

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .h_full()
            .min_h_0()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            // URL bar satu baris ringkas ~40px: jenis, method,
            // field URL, Kirim. Hint shortcut = tooltip Kirim +
            // placeholder, bukan teks yang memakan ruang vertikal.
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .w_full()
                    .min_w_0()
                    .flex_none()
                    .h(px(40.))
                    .child(self.render_kind_picker(cx))
                    .child(method_picker)
                    .child(
                        div().flex_1().min_w(px(160.)).child(
                            components::outlined_text_field(&theme, "url-field", &{
                                let mut spec = TextField::new(
                                    "https://api.contoh.com/endpoint",
                                    &url,
                                    active == Field::Url,
                                );
                                spec.leading = Some(Icon::Globe);
                                spec.compact = true;
                                spec
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| {
                                    this.active = Field::Url;
                                    this.cursor = TextCursor::at_end(&this.url.clone());
                                    window.focus(&this.focus, cx);
                                    cx.notify();
                                }),
                            ),
                        ),
                    )
                    .child(
                        div().flex_shrink_0().child(
                            components::with_tooltip(
                                components::button(
                                    &theme,
                                    "send-button",
                                    ButtonVariant::Filled,
                                    Some(send_icon),
                                    send_label,
                                ),
                                &theme,
                                "Ctrl+Enter kirim · Ctrl+S simpan · Ctrl+T tab baru · Ctrl+W tutup",
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    cx.emit(EditorEvent::Send(Box::new(this.build_request())));
                                }),
                            ),
                        ),
                    ),
            )
            .child(div().flex_none().child(self.render_tabs(cx)))
            // Konten tab mengisi sisa tinggi panel editor dan
            // scroll di dalam panelnya sendiri (bukan void mati).
            .child(
                div()
                    .id("editor-tab-scroll")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_y_scroll()
                    .child(self.render_tab_content(cx)),
            )
    }
}
