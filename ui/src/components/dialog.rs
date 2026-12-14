//! Dialog modal di atas selubung gelap.

use gpui::{
    div, prelude::*, px, AnyElement, App, BoxShadow, FontWeight, Point, SharedString, Window,
};

use super::base::{base_builder, interactive, Base, ClickHandler, Cursor, FocusRing};

/// Dialog Voyager-like: selubung memenuhi induk, panel terangkat di
/// tengah berisi judul, isi bebas, dan baris aksi di kaki. Host memasang
/// dialog sebagai anak terakhir layar dan menangani tombol Escape.
#[derive(IntoElement)]
pub struct Dialog {
    base: Base,
    title: SharedString,
    description: Option<SharedString>,
    body: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    width: f32,
    on_backdrop: Option<ClickHandler>,
}

impl Dialog {
    /// Dialog baru ber-id `id` dengan judul `title`.
    #[must_use]
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        let mut dialog = Self {
            base: Base::new(id),
            title: title.into(),
            description: None,
            body: Vec::new(),
            actions: Vec::new(),
            width: 440.0,
            on_backdrop: None,
        };
        // Selubung dialog bukan kontrol: tanpa cincin fokus layar penuh.
        dialog.base.tab_index = -1;
        dialog.base.focus_ring = FocusRing::None;
        dialog
    }

    /// Teks penjelasan redup di bawah judul.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Tambahkan elemen isi dialog.
    #[must_use]
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.body.push(child.into_any_element());
        self
    }

    /// Tambahkan tombol aksi di kaki dialog (rata kanan).
    #[must_use]
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Lebar panel dalam px.
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Penangan klik pada selubung di luar panel, biasanya menutup dialog.
    #[must_use]
    pub fn on_backdrop(
        mut self,
        handler: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_backdrop = Some(Box::new(handler));
        self
    }

    base_builder!();
}

impl RenderOnce for Dialog {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let panel = div()
            .id(SharedString::from(format!("{}-panel", self.base.id)))
            .on_click(|_event, _window, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .w(px(self.width))
            .rounded(px(theme.radius.lg))
            .bg(c.surface_raised)
            .border_1()
            .border_color(c.border_strong)
            .shadow(vec![BoxShadow {
                color: c.shadow,
                offset: Point {
                    x: px(0.0),
                    y: px(theme.spacing.lg),
                },
                blur_radius: px(theme.spacing.xxxl * 2.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .font_family(theme.ui_font.clone())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(theme.spacing.sm))
                    .px(px(theme.spacing.xxxl))
                    .pt(px(theme.spacing.xxxl))
                    .child(
                        div()
                            .text_size(px(theme.type_scale.title))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text)
                            .child(self.title),
                    )
                    .when_some(self.description, |el, description| {
                        el.child(
                            div()
                                .text_size(px(theme.type_scale.body))
                                .text_color(c.text_secondary)
                                .child(description),
                        )
                    }),
            )
            .when(!self.body.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(theme.spacing.lg))
                        .px(px(theme.spacing.xxxl))
                        .py(px(theme.spacing.xxxl))
                        .children(self.body),
                )
            })
            .when(!self.actions.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .gap(px(theme.spacing.lg))
                        .px(px(theme.spacing.xxxl))
                        .py(px(theme.spacing.xxl))
                        .border_t_1()
                        .border_color(c.border_subtle)
                        .children(self.actions),
                )
            });
        let mut base = self.base;
        if base.on_click.is_none() {
            base.on_click = self.on_backdrop;
        }
        let el = div()
            .id(base.id.clone())
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(c.overlay)
            .border_1()
            .border_color(c.overlay)
            .child(panel);
        interactive(base, el, Cursor::Default, c.overlay, c.overlay)
    }
}
