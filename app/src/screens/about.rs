//! Tentang Nyawit API: overlay dialog + varian inline untuk
//! seksi Pengaturan > Tentang (tanpa kartu bersarang).

#[allow(clippy::wildcard_imports)] // modul internal satu crate
use crate::*;

impl Shell {
    /// Isi Tentang bersama. `inline` = di dalam sheet
    /// Pengaturan: tanpa panel sendiri dan tanpa tombol
    /// Tutup (yang menutup overlay dari dalam settings).
    fn about_content(&self, inline: bool, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut actions = div()
            .flex()
            .flex_wrap()
            .gap_1()
            .child(
                components::button(
                    &theme,
                    "about-updates",
                    ButtonVariant::Outlined,
                    Some(Icon::Refresh),
                    "Cek pembaruan",
                )
                .on_click(cx.listener(|this, _, _, cx| this.check_updates(cx))),
            )
            .child(
                components::button(
                    &theme,
                    "about-changelog",
                    ButtonVariant::Text,
                    Some(Icon::History),
                    "Changelog",
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.overlays.toggle(Overlay::Changelog);
                    cx.notify();
                })),
            );
        if !inline {
            actions = actions.child(
                components::button(
                    &theme,
                    "about-close",
                    ButtonVariant::Text,
                    Some(Icon::Close),
                    "Tutup",
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.overlays.close(Overlay::About);
                    cx.notify();
                })),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Info,
                "Tentang Nyawit API",
            ))
            .child(
                div()
                    .text_size(theme.text(typography::BODY_MEDIUM))
                    .line_height(theme.line(typography::BODY_MEDIUM))
                    .text_color(theme.on_surface)
                    .child(SharedString::from(format!(
                        "Nyawit API v{} — penguji API local-first (Rust + GPUI), lisensi MIT.",
                        env!("CARGO_PKG_VERSION")
                    ))),
            )
            .child(
                div()
                    .text_size(theme.text(typography::BODY_SMALL))
                    .line_height(theme.line(typography::BODY_SMALL))
                    .text_color(theme.on_surface_variant)
                    .child("Repositori: https://github.com/nyawit-dev/nyawit-api-rust"),
            )
            .child(
                div()
                    .text_size(theme.text(typography::BODY_SMALL))
                    .line_height(theme.line(typography::BODY_SMALL))
                    .text_color(theme.on_surface_variant)
                    .child(
                        "Semua fitur terbuka tanpa kunci lisensi. Dukungan terbaik: \
                         laporkan bug, kirim PR, atau traktir kopi pengembang Nyawit Dev.",
                    ),
            )
            .child(actions)
    }

    /// Overlay Tentang: panel dialog selebar diminta (tanpa
    /// clamp menu), isi scroll bila jendela pendek.
    pub(crate) fn render_about(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let width = 480f32.min(self.nav.viewport.0 - 32.).max(280.);
        components::dialog_panel(&theme, width).child(
            div()
                .id("about-scroll")
                .min_h_0()
                .max_h(px((self.nav.viewport.1 - 200.).clamp(160., 520.)))
                .overflow_y_scroll()
                .pr_1()
                .p_2()
                .child(self.about_content(false, cx)),
        )
    }

    /// Tentang inline di dalam Pengaturan (tanpa kartu).
    pub(crate) fn render_about_inline(&self, cx: &mut Context<Self>) -> gpui::Div {
        self.about_content(true, cx)
    }
}
