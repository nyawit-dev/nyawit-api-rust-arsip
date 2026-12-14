//! Tab dokumen dan baris pohon koleksi.

use gpui::{
    div, prelude::*, px, AnyElement, App, ClickEvent, FontWeight, Hsla, SharedString, Window,
};

use super::base::{base_builder, interactive, transparent, Base, ClickHandler, Cursor, FocusRing};

/// Lebar tetap kolom metode HTTP pada [`TreeRow`] (px), agar label
/// request sejajar vertikal apa pun metodenya.
pub const TREE_ROW_METHOD_WIDTH: f32 = 36.0;

/// Benar bila `glyph` adalah chevron buka/tutup pohon. [`TreeRow`]
/// menggambar chevronnya sendiri, jadi glyph seperti ini dibuang agar
/// tidak tampil ganda (`▸ ▸`) bila host ikut mengisinya.
#[must_use]
pub fn is_chevron_glyph(glyph: &str) -> bool {
    matches!(glyph.trim(), "▸" | "▾" | "▹" | "▿" | "›" | "⌄" | ">" | "v")
}

/// Benar bila `glyph` tampak seperti metode HTTP (`GET`, `POST`, ...),
/// sehingga [`TreeRow`] menggambarnya di kolom metode 36px monospace
/// alih-alih slot ikon. Host yang eksplisit sebaiknya memakai
/// [`TreeRow::method`]; deteksi ini menjaga pemanggil lama yang
/// mengoper metode lewat `.glyph(...)` tetap rapi.
#[must_use]
pub fn is_method_glyph(glyph: &str) -> bool {
    matches!(
        glyph.trim(),
        "GET"
            | "POST"
            | "PUT"
            | "PATCH"
            | "DELETE"
            | "HEAD"
            | "OPTIONS"
            | "TRACE"
            | "CONNECT"
            | "WS"
            | "WSS"
            | "GRPC"
            | "SSE"
    )
}

/// Kolom metode tetap 36px monospace; metode panjang (DELETE/OPTIONS)
/// dikecilkan sedikit agar tetap muat.
fn method_element(theme: &crate::Theme, method: SharedString, color: Hsla) -> AnyElement {
    let size = match method.chars().count() {
        0..=4 => theme.type_scale.micro,
        5 => theme.type_scale.micro - 1.0,
        _ => theme.type_scale.micro - 2.0,
    };
    div()
        .flex_none()
        .w(px(TREE_ROW_METHOD_WIDTH))
        .overflow_hidden()
        .whitespace_nowrap()
        .font_family(theme.mono_font.clone())
        .text_size(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(method)
        .into_any_element()
}

/// Tab dokumen 34px: glyph metode, label, titik kotor (dirty), dan
/// tombol tutup. Tab terpilih menyatu dengan panel dan bergaris aksen.
#[derive(IntoElement)]
pub struct Tab {
    base: Base,
    label: SharedString,
    glyph: Option<SharedString>,
    glyph_color: Option<Hsla>,
    dirty: bool,
    on_close: Option<ClickHandler>,
}

impl Tab {
    /// Tab baru ber-id `id` dengan label `label`.
    #[must_use]
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            base: Base::new(id),
            label: label.into(),
            glyph: None,
            glyph_color: None,
            dirty: false,
            on_close: None,
        }
    }

    /// Glyph kecil di kiri label, mis. singkatan metode HTTP.
    #[must_use]
    pub fn glyph(mut self, glyph: impl Into<SharedString>) -> Self {
        self.glyph = Some(glyph.into());
        self
    }

    /// Warna glyph, mis. warna metode HTTP dari token host.
    #[must_use]
    pub fn glyph_color(mut self, color: Hsla) -> Self {
        self.glyph_color = Some(color);
        self
    }

    /// Tandai dokumen berubah belum disimpan (titik amber).
    #[must_use]
    pub fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }

    /// Tampilkan tombol × dan pasang penangan penutupannya.
    #[must_use]
    pub fn on_close(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Box::new(handler));
        self
    }

    base_builder!();
}

impl RenderOnce for Tab {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let selected = self.base.selected;
        let bg = if selected {
            c.panel_bg
        } else {
            transparent(c.panel_bg)
        };
        let close = self.on_close.map(|handler| {
            div()
                .id(SharedString::from(format!("{}-close", self.base.id)))
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .size(px(theme.metrics.icon_button_size - theme.spacing.sm))
                .rounded(px(theme.radius.sm))
                .text_color(c.text_muted)
                .hover(|s| s.bg(c.surface_hover).text_color(c.text))
                .on_click(move |event, window, cx| handler(event, window, cx))
                .child("×")
        });
        let glyph_color = self.glyph_color.unwrap_or(c.accent);
        let el = div()
            .id(self.base.id.clone())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(theme.spacing.md))
            .h(px(theme.metrics.tab_height))
            .min_w(px(80.0))
            .max_w(px(230.0))
            .flex_none()
            .px(px(theme.spacing.xl))
            .bg(bg)
            // Hanya garis bawah: lebar border sisi lain tetap 0, jadi
            // border_color aksen (termasuk dari cincin fokus) hanya
            // mengecat indikator bawah, bukan kotak 4 sisi. Ketebalan
            // selalu 2px (transparan saat tidak aktif) agar tidak
            // ada lompatan tata letak saat tab berganti.
            .border_b_2()
            .border_color(if selected {
                c.accent
            } else {
                transparent(c.accent)
            })
            .text_size(px(theme.type_scale.small))
            .font_family(theme.ui_font.clone())
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(if selected { c.text } else { c.text_secondary })
            .when_some(self.glyph, |el, glyph| {
                el.child(
                    div()
                        .flex_none()
                        .text_size(px(theme.type_scale.micro))
                        .font_weight(FontWeight::BOLD)
                        .text_color(glyph_color)
                        .child(glyph),
                )
            })
            .child(div().flex_1().min_w_0().truncate().child(self.label))
            .when(self.dirty, |el| {
                el.child(
                    div()
                        .flex_none()
                        .size(px(theme.spacing.md))
                        .rounded(px(theme.radius.pill))
                        .bg(c.variable),
                )
            })
            .when_some(close, gpui::ParentElement::child);
        interactive(
            self.base,
            el,
            Cursor::Pointer,
            if selected {
                c.panel_bg
            } else {
                c.surface_hover
            },
            c.surface_active,
        )
    }
}

/// Baris pohon koleksi 27px: indentasi per kedalaman, chevron buka/tutup,
/// glyph, label, dan teks ekor (jumlah anak, metode, status).
#[derive(IntoElement)]
pub struct TreeRow {
    base: Base,
    label: SharedString,
    depth: usize,
    expandable: bool,
    expanded: bool,
    glyph: Option<SharedString>,
    glyph_color: Option<Hsla>,
    method: Option<SharedString>,
    method_color: Option<Hsla>,
    trailing: Option<SharedString>,
}

impl TreeRow {
    /// Baris baru ber-id `id` dengan label `label` di kedalaman 0.
    #[must_use]
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let mut row = Self {
            base: Base::new(id),
            label: label.into(),
            depth: 0,
            expandable: false,
            expanded: false,
            glyph: None,
            glyph_color: None,
            method: None,
            method_color: None,
            trailing: None,
        };
        // Baris terpilih sudah berpenanda latar; cincin fokus dibuat
        // halus agar tidak menetap sebagai kotak aksen sesudah klik.
        row.base.focus_ring = FocusRing::Subtle;
        row
    }

    /// Kedalaman indentasi; tiap tingkat bergeser 12px.
    #[must_use]
    pub fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// Baris ini punya anak sehingga chevron ditampilkan.
    #[must_use]
    pub fn expandable(mut self, expandable: bool) -> Self {
        self.expandable = expandable;
        self
    }

    /// Anak-anak baris ini sedang terbuka.
    #[must_use]
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Glyph ikon di kiri label.
    #[must_use]
    pub fn glyph(mut self, glyph: impl Into<SharedString>) -> Self {
        self.glyph = Some(glyph.into());
        self
    }

    /// Warna glyph, mis. warna metode HTTP.
    #[must_use]
    pub fn glyph_color(mut self, color: Hsla) -> Self {
        self.glyph_color = Some(color);
        self
    }

    /// Metode HTTP baris request, digambar di kolom tetap
    /// [`TREE_ROW_METHOD_WIDTH`]px monospace agar label sejajar.
    /// Lebih dianjurkan daripada mengoper metode lewat `.glyph(...)`.
    #[must_use]
    pub fn method(mut self, method: impl Into<SharedString>) -> Self {
        self.method = Some(method.into());
        self
    }

    /// Warna teks metode; bawaan mengikuti `.glyph_color(...)` lalu redup.
    #[must_use]
    pub fn method_color(mut self, color: Hsla) -> Self {
        self.method_color = Some(color);
        self
    }

    /// Teks redup di ujung kanan baris.
    #[must_use]
    pub fn trailing(mut self, trailing: impl Into<SharedString>) -> Self {
        self.trailing = Some(trailing.into());
        self
    }

    base_builder!();
}

impl RenderOnce for TreeRow {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.base.theme.clone();
        let c = theme.colors;
        let selected = self.base.selected;
        #[allow(clippy::cast_precision_loss)]
        let indent = theme.spacing.xxl * self.depth as f32;
        let chevron = if !self.expandable {
            ""
        } else if self.expanded {
            "▾"
        } else {
            "▸"
        };
        let glyph_color = self.glyph_color.unwrap_or(c.text_muted);
        // Satu chevron saja: glyph chevron dari host dibuang karena
        // slot chevron di bawah sudah menggambarnya. Glyph berbentuk
        // metode HTTP dipindah ke kolom metode tetap.
        let mut glyph = self.glyph;
        let mut method = self.method;
        if let Some(text) = glyph.as_ref() {
            if is_chevron_glyph(text) {
                glyph = None;
            } else if method.is_none() && is_method_glyph(text) {
                method = glyph.take();
            }
        }
        let method_color = self.method_color.unwrap_or(glyph_color);
        let el = div()
            .id(self.base.id.clone())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(theme.spacing.sm))
            .h(px(theme.metrics.tree_row_height))
            .pl(px(theme.spacing.lg + indent))
            .pr(px(theme.spacing.lg))
            .mx(px(theme.spacing.sm))
            .rounded(px(theme.radius.md))
            .bg(if selected {
                c.selected_bg
            } else {
                transparent(c.surface)
            })
            .border_1()
            .border_color(transparent(c.border))
            .text_size(px(theme.type_scale.small))
            .font_family(theme.ui_font.clone())
            .text_color(if selected { c.text } else { c.text_secondary })
            .child(
                div()
                    .flex_none()
                    .w(px(theme.spacing.xxl))
                    .text_color(c.text_muted)
                    .child(chevron),
            )
            .when_some(method, |el, method| {
                el.child(method_element(&theme, method, method_color))
            })
            .when_some(glyph, |el, glyph| {
                el.child(
                    div()
                        .flex_none()
                        .w(px(theme.spacing.xxxl))
                        .text_color(glyph_color)
                        .child(glyph),
                )
            })
            .child(div().flex_1().min_w_0().truncate().child(self.label))
            .when_some(self.trailing, |el, trailing| {
                el.child(
                    div()
                        .flex_none()
                        .text_size(px(theme.type_scale.micro))
                        .text_color(c.text_muted)
                        .child(trailing),
                )
            });
        interactive(
            self.base,
            el,
            Cursor::Pointer,
            if selected {
                c.selected_bg
            } else {
                c.surface_hover
            },
            c.surface_active,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chevron_host_dikenali_agar_tidak_ganda() {
        for glyph in ["▸", "▾", " › "] {
            assert!(is_chevron_glyph(glyph), "{glyph}");
        }
        assert!(!is_chevron_glyph("◈"));
        assert!(!is_chevron_glyph("GET"));
    }

    #[test]
    fn metode_http_dikenali_untuk_kolom_tetap() {
        for method in ["GET", "POST", "DELETE", "OPTIONS", "WS"] {
            assert!(is_method_glyph(method), "{method}");
        }
        assert!(!is_method_glyph("Register"));
        assert!(!is_method_glyph("▸"));
        assert_eq!(TREE_ROW_METHOD_WIDTH, 36.0);
    }
}
