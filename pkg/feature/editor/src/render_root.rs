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
            .gap_3()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .items_start()
                    .w_full()
                    .min_w_0()
                    .child(self.render_kind_picker(cx))
                    .child(method_picker)
                    .child(div().flex_1().min_w(px(220.)).child(
                        components::outlined_text_field(
                            &theme,
                            "url-field",
                            &{
                                let mut spec = TextField::new(
                                    "URL",
                                    &url,
                                    active == Field::Url,
                                );
                                spec.leading = Some(Icon::Globe);
                                spec.supporting = Some(
                                    "Ctrl+Enter kirim, Ctrl+S simpan, Ctrl+T tab baru, Ctrl+W tutup",
                                );
                                spec
                            },
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.active = Field::Url;
                                this.cursor = TextCursor::at_end(&this.url.clone());
                                window.focus(&this.focus, cx);
                                cx.notify();
                            }),
                        ),
                    ))
                    .child(
                        div().flex_shrink_0().child(
                        components::extended_fab(&theme, "send-button", send_icon, send_label).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                cx.emit(EditorEvent::Send(Box::new(this.build_request())));
                            }),
                        )),
                    ),
            )
            .child(self.render_tabs(cx))
            .child(self.render_tab_content(cx))
    }
}
