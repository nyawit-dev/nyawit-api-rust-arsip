//! Fondasi bersama semua komponen: keadaan (state) builder dan penerapan
//! hover/active/focus/disabled/selected/cursor/tooltip ke elemen GPUI.

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{
    div, prelude::*, px, App, ClickEvent, Div, Hsla, Render, SharedString, Stateful, Window,
};

use crate::theme::Theme;

/// Penangan klik komponen.
pub type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Bentuk kursor di atas komponen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    /// Kursor standar aplikasi; bawaan untuk kontrol nonaktif.
    #[default]
    Default,
    /// Tangan penunjuk untuk elemen yang bisa diklik.
    Pointer,
    /// I-beam untuk teks yang bisa disunting/dipilih.
    Text,
    /// Kursor geser untuk elemen yang bisa diseret.
    Move,
}

/// Seberapa menonjol cincin fokus keyboard komponen. Cincin selalu
/// gaya `:focus-visible`: tampil untuk navigasi keyboard, tidak
/// menetap sesudah klik mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusRing {
    /// Garis tepi aksen penuh; untuk tombol dan field teks.
    #[default]
    Accent,
    /// Garis tepi `border_strong` yang halus. Dipakai komponen yang
    /// sudah punya penanda terpilih sendiri (chip, baris pohon, item
    /// menu) agar fokus sesudah klik tidak menggambar kotak neon
    /// menetap di atas keadaan terpilihnya.
    Subtle,
    /// Tanpa cincin fokus; untuk komponen non-interaktif semantik
    /// (badge, empty state) yang tidak seharusnya menerima fokus.
    None,
}

static TOOLTIPS_SUPPRESSED: AtomicBool = AtomicBool::new(false);

/// Sembunyikan semua tooltip komponen UI sampai diaktifkan lagi.
///
/// Host memanggil `set_tooltips_suppressed(true)` saat overlay/menu/
/// dialog terbuka dan `false` saat tertutup, agar tooltip tombol
/// pemicu tidak melayang di atas overlay. Per komponen, builder
/// `.tooltip_enabled(bool)` memberi kendali yang lebih halus; tooltip
/// hanya digambar bila keduanya mengizinkan. Berlaku pada render
/// berikutnya, jadi host tetap perlu `cx.notify()` sesudah mengubahnya.
pub fn set_tooltips_suppressed(suppressed: bool) {
    TOOLTIPS_SUPPRESSED.store(suppressed, Ordering::Relaxed);
}

/// Benar bila tooltip sedang disembunyikan secara global lewat
/// [`set_tooltips_suppressed`].
#[must_use]
pub fn tooltips_suppressed() -> bool {
    TOOLTIPS_SUPPRESSED.load(Ordering::Relaxed)
}

/// Keadaan bersama setiap komponen interaktif. Setiap komponen membungkus
/// struct ini dan mengekspos builder-nya lewat makro `base_builder!`.
pub struct Base {
    /// Identitas elemen GPUI, wajib unik di antara saudara kandungnya.
    pub id: SharedString,
    /// Tema token yang dipakai menggambar.
    pub theme: Theme,
    /// Nonaktif: redup, tidak bisa difokus, klik diabaikan.
    pub disabled: bool,
    /// Terpilih/aktif secara semantik (tab aktif, chip aktif, baris aktif).
    pub selected: bool,
    /// Urutan fokus Tab; negatif berarti keluar dari urutan Tab.
    pub tab_index: isize,
    /// Teks tooltip saat kursor berhenti di atas komponen.
    pub tooltip: Option<SharedString>,
    /// Tooltip komponen ini diizinkan tampil. Host mematikan ini saat
    /// overlay terbuka; lihat juga [`set_tooltips_suppressed`].
    pub tooltip_enabled: bool,
    /// Gaya cincin fokus keyboard komponen ini.
    pub focus_ring: FocusRing,
    /// Kursor khusus; `None` memakai kursor bawaan komponen.
    pub cursor: Option<Cursor>,
    /// Penangan klik.
    pub on_click: Option<ClickHandler>,
}

impl Base {
    /// Keadaan awal untuk komponen ber-id `id` dengan tema aktif
    /// global ([`Theme::current`], bawaan Hutan Malam; host
    /// memasang versi terskala font/zoom lewat `Theme::set_current`).
    #[must_use]
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            theme: Theme::current(),
            disabled: false,
            selected: false,
            tab_index: 0,
            tooltip: None,
            tooltip_enabled: true,
            focus_ring: FocusRing::default(),
            cursor: None,
            on_click: None,
        }
    }
}

/// Versi transparan penuh dari sebuah warna token, untuk latar ghost
/// yang harus menyatu dengan permukaan apa pun di belakangnya.
pub fn transparent(color: Hsla) -> Hsla {
    Hsla { a: 0.0, ..color }
}

/// Hasilkan builder keadaan bersama untuk satu komponen yang memiliki
/// field `base: Base`. Dipakai semua komponen agar API-nya seragam:
/// `.theme() .disabled() .selected() .tab_index() .tooltip()`
/// `.tooltip_enabled() .focus_ring() .cursor()
/// .on_click()`.
macro_rules! base_builder {
    () => {
        /// Pakai tema token lain selain Hutan Malam bawaan.
        #[must_use]
        pub fn theme(mut self, theme: $crate::Theme) -> Self {
            self.base.theme = theme;
            self
        }

        /// Tandai komponen nonaktif (redup, tanpa fokus dan klik).
        #[must_use]
        pub fn disabled(mut self, disabled: bool) -> Self {
            self.base.disabled = disabled;
            self
        }

        /// Tandai komponen terpilih/aktif secara semantik.
        #[must_use]
        pub fn selected(mut self, selected: bool) -> Self {
            self.base.selected = selected;
            self
        }

        /// Atur urutan fokus Tab komponen ini.
        #[must_use]
        pub fn tab_index(mut self, tab_index: isize) -> Self {
            self.base.tab_index = tab_index;
            self
        }

        /// Tampilkan tooltip berisi `text` saat kursor berhenti di atasnya.
        #[must_use]
        pub fn tooltip(mut self, text: impl Into<gpui::SharedString>) -> Self {
            self.base.tooltip = Some(text.into());
            self
        }

        /// Izinkan atau larang tooltip komponen ini tampil, mis.
        /// `.tooltip_enabled(overlay.is_none())` agar tooltip tidak
        /// melayang di atas menu/dialog yang sedang terbuka.
        #[must_use]
        pub fn tooltip_enabled(mut self, enabled: bool) -> Self {
            self.base.tooltip_enabled = enabled;
            self
        }

        /// Atur gaya cincin fokus keyboard komponen ini.
        #[must_use]
        pub fn focus_ring(mut self, focus_ring: $crate::components::FocusRing) -> Self {
            self.base.focus_ring = focus_ring;
            self
        }

        /// Paksa bentuk kursor di atas komponen ini.
        #[must_use]
        pub fn cursor(mut self, cursor: $crate::components::Cursor) -> Self {
            self.base.cursor = Some(cursor);
            self
        }

        /// Pasang penangan klik.
        #[must_use]
        pub fn on_click(
            mut self,
            handler: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
        ) -> Self {
            self.base.on_click = Some(Box::new(handler));
            self
        }
    };
}

pub(crate) use base_builder;

/// Nada semantik untuk chip, badge, dan nilai key-value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// Netral mengikuti permukaan tema.
    #[default]
    Neutral,
    /// Aksen cyan-green.
    Accent,
    /// Berhasil.
    Success,
    /// Peringatan amber.
    Warning,
    /// Berbahaya.
    Danger,
    /// Informasi.
    Info,
    /// Variabel amber.
    Variable,
}

impl Tone {
    /// Warna teks/ikon nada ini pada tema `theme`.
    pub fn foreground(&self, theme: &Theme) -> Hsla {
        let c = &theme.colors;
        match self {
            Self::Neutral => c.text_secondary,
            Self::Accent => c.accent,
            Self::Success => c.success,
            Self::Warning => c.warning,
            Self::Danger => c.danger,
            Self::Info => c.info,
            Self::Variable => c.variable,
        }
    }

    /// Warna latar lembut nada ini pada tema `theme`.
    pub fn background(&self, theme: &Theme) -> Hsla {
        let c = &theme.colors;
        match self {
            Self::Neutral => c.surface,
            Self::Accent | Self::Success | Self::Info => c.accent_bg,
            Self::Warning | Self::Variable => c.variable_bg,
            Self::Danger => c.danger_bg,
        }
    }
}

/// View kecil yang digambar GPUI sebagai isi tooltip.
struct TooltipView {
    text: SharedString,
    theme: Theme,
}

impl Render for TooltipView {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let c = &t.colors;
        div()
            .px(px(t.spacing.lg))
            .py(px(t.spacing.sm))
            .rounded(px(t.radius.md))
            .bg(c.surface_raised)
            .border_1()
            .border_color(c.border_strong)
            .text_size(px(t.type_scale.small))
            .text_color(c.text)
            .font_family(t.ui_font.clone())
            .child(self.text.clone())
    }
}

/// Terapkan keadaan bersama ke elemen: `tab_index` + cincin fokus, hover,
/// active, kursor, tooltip, klik, dan peredupan saat nonaktif.
///
/// `hover_bg`/`active_bg` adalah latar keadaan tersebut; komponen yang
/// tidak ingin latarnya berubah mengoper warna latar diamnya sendiri.
pub fn interactive(
    base: Base,
    el: Stateful<Div>,
    default_cursor: Cursor,
    hover_bg: Hsla,
    active_bg: Hsla,
) -> Stateful<Div> {
    let theme = base.theme.clone();
    let c = theme.colors;
    let cursor = if base.disabled {
        Cursor::Default
    } else {
        base.cursor.unwrap_or(default_cursor)
    };
    let mut el = el;
    el = match cursor {
        Cursor::Default => el.cursor_default(),
        Cursor::Pointer => el.cursor_pointer(),
        Cursor::Text => el.cursor_text(),
        Cursor::Move => el.cursor_move(),
    };
    if base.disabled {
        return el.opacity(0.45);
    }
    el = el
        .tab_index(base.tab_index)
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(active_bg));
    // focus_visible (bukan focus): cincin hanya digambar saat
    // navigasi keyboard (Tab), bukan sesudah klik mouse — klik
    // Chip/tombol tidak lagi meninggalkan cincin menetap. GPUI
    // men-gate gaya ini pada `last_input_was_keyboard`.
    el = match base.focus_ring {
        FocusRing::Accent => el.focus_visible(move |s| s.border_color(c.accent)),
        FocusRing::Subtle => el.focus_visible(move |s| s.border_color(c.border_strong)),
        FocusRing::None => el,
    };
    if let Some(handler) = base.on_click {
        el = el.on_click(move |event, window, cx| handler(event, window, cx));
    }
    if base.tooltip_enabled && !tooltips_suppressed() {
        if let Some(text) = base.tooltip {
            el = el.tooltip(move |_window, cx| {
                cx.new(|_| TooltipView {
                    text: text.clone(),
                    theme: theme.clone(),
                })
                .into()
            });
        }
    }
    el
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_bisa_disembunyikan_global() {
        assert!(!tooltips_suppressed());
        set_tooltips_suppressed(true);
        assert!(tooltips_suppressed());
        set_tooltips_suppressed(false);
        assert!(!tooltips_suppressed());
    }

    #[test]
    fn base_bawaan_tooltip_aktif_dan_cincin_aksen() {
        let base = Base::new("uji");
        assert!(base.tooltip_enabled);
        assert_eq!(base.focus_ring, FocusRing::Accent);
    }
}
