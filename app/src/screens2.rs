//! Modul: `screens2` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn render_ai(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let mut panel = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_settings_key))
            .child(components::section_title(
                &theme,
                Icon::Bolt,
                "Asisten AI (beta)",
            ))
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(SharedString::from(format!(
                        "Penyedia: {} · model {} · key {} (Preferences > AI untuk mengubah)",
                        if self.ai.endpoint_text.trim().is_empty() {
                            "(endpoint kosong)"
                        } else {
                            self.ai.endpoint_text.trim()
                        },
                        if self.ai.model_text.trim().is_empty() {
                            "(model kosong)"
                        } else {
                            self.ai.model_text.trim()
                        },
                        domain::mask_secret(&self.ai.api_key_text)
                    ))),
            );
        if self.ai.chat.is_empty() {
            panel = panel.child(components::empty_state(
                &theme,
                Icon::Bolt,
                "Belum ada percakapan AI",
                "Tanya AI, generate script, atau jelaskan script tab aktif.",
            ));
        }
        if self.ai.status.contains("berpikir") || self.ai.status.contains("menguji") {
            panel = panel.child(components::loading_state(&theme, &self.ai.status.clone()));
        } else if self.ai.status.contains("gagal") {
            panel = panel.child(
                components::error_banner(&theme, "ai-error-retry", &self.ai.status.clone(), true)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.dispatch_ai(AiIntent::Send("chat"), cx)),
                    ),
            );
        }
        for message in self.ai.chat.iter().rev().take(12).rev() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(if message.role == domain::AiRole::User {
                        theme.primary
                    } else {
                        theme.text
                    })
                    .child(SharedString::from(format!(
                        "{}: {}",
                        if message.role == domain::AiRole::User {
                            "Kamu"
                        } else {
                            "AI"
                        },
                        message.content
                    ))),
            );
        }
        panel = panel
            .child(self.setting_field(
                cx,
                "ai-chat-input",
                "Tanya AI / prompt generate script (Enter = chat)",
                &self.ai.input.clone(),
                SettingField::AiChat,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(
                        components::button(
                            &theme,
                            "ai-chat-send",
                            ButtonVariant::Filled,
                            Some(Icon::Send),
                            "Chat",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.dispatch_ai(AiIntent::Send("chat"), cx);
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ai-generate",
                            ButtonVariant::Tonal,
                            Some(Icon::Code),
                            "Generate script",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.dispatch_ai(AiIntent::Send("generate"), cx);
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ai-explain",
                            ButtonVariant::Outlined,
                            Some(Icon::Search),
                            "Jelaskan script tab",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.dispatch_ai(AiIntent::Send("explain"), cx);
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ai-fix",
                            ButtonVariant::Outlined,
                            Some(Icon::Check),
                            "Perbaiki script tab",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.dispatch_ai(AiIntent::Send("fix"), cx);
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ai-apply",
                            ButtonVariant::Outlined,
                            Some(Icon::Save),
                            "Terapkan kode ke script",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.dispatch_ai(AiIntent::ApplyCode, cx)),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "ai-test-2",
                            ButtonVariant::Text,
                            Some(Icon::Plug),
                            "Tes koneksi",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.dispatch_ai(AiIntent::Test, cx)),
                        ),
                    ),
            );
        if !self.ai.status.is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child(SharedString::from(self.ai.status.clone())),
            );
        }
        panel
    }
    pub(crate) fn render_devtools(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let frame_summary = if self.devtools.frame_ms.is_empty() {
            "frame: belum terukur".to_string()
        } else {
            let mut sorted = self.devtools.frame_ms.clone();
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let median = sorted[sorted.len() / 2];
            let max = sorted.last().copied().unwrap_or_default();
            format!(
                "frame render terakhir: median {median:.1} ms · maks {max:.1} ms ({} sampel)",
                sorted.len()
            )
        };
        let mut panel = components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Terminal,
                "Devtools: console + performa",
            ))
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(frame_summary)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(format!(
                        "Monitor: {}",
                        self.devtools.monitor_text
                    ))),
            )
            .child(components::section_title(
                &theme,
                Icon::Clock,
                "Waktu kirim request",
            ));
        if self.devtools.send_timings.is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("(belum ada request terkirim sesi ini)"),
            );
        }
        for line in self.devtools.send_timings.iter().rev().take(15) {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(line.clone())),
            );
        }
        panel = panel
            .child(components::section_title(
                &theme,
                Icon::Code,
                "Console log aplikasi",
            ))
            .child(
                components::button(
                    &theme,
                    "devtools-clear-log",
                    ButtonVariant::Text,
                    Some(Icon::Trash),
                    "Bersihkan log",
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.devtools.app_logs.clear();
                        cx.notify();
                    }),
                ),
            );
        for line in self.devtools.app_logs.iter().rev().take(30).rev() {
            panel = panel.child(
                div()
                    .font_family(theme.tokens().label_font())
                    .text_sm()
                    .text_color(theme.text)
                    .child(SharedString::from(line.clone())),
            );
        }
        panel
    }
    pub(crate) fn render_about(&self, cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        components::panel(&theme)
            .flex()
            .flex_col()
            .gap_2()
            .w(px(540f32.min(self.nav.viewport.0 - 32.).max(280.)))
            .min_w_0()
            .child(components::section_title(
                &theme,
                Icon::Star,
                "Tentang Nyawit API (Golden/support)",
            ))
            .child(div().text_sm().text_color(theme.text).child(SharedString::from(
                format!(
                    "Nyawit API v{} — penguji API local-first (Rust + GPUI), lisensi MIT.\n\
                     Repositori: https://github.com/nyawit-dev/nyawit-api-rust\n\
                     Edisi Golden aplikasi asli adalah dukungan berbayar; di sini semua fitur \
                     (termasuk Git Studio, AI, mock, Collection Apps) terbuka tanpa kunci lisensi. \
                     Dukungan terbaik: laporkan bug, kirim PR, atau traktir kopi pengembang Nyawit Dev.",
                    env!("CARGO_PKG_VERSION")
                ),
            )))
            .child(
                div()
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
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.check_updates(cx)),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "about-changelog",
                            ButtonVariant::Text,
                            Some(Icon::History),
                            "Changelog",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.overlays.changelog_open = !this.overlays.changelog_open;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "about-close",
                            ButtonVariant::Text,
                            Some(Icon::Close),
                            "Tutup",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.overlays.about_open = false;
                                cx.notify();
                            }),
                        ),
                    ),
            )
    }
}
