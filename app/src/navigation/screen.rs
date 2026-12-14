//! Kontrak Screen ala Voyager (docs/UI-MAP.md §13).
//!
//! Belajar pemetaan Voyager (Kotlin) -> Rust/GPUI di sini:
//! - `Screen` (class)        -> struct + `impl Screen`
//! - `ScreenModel`           -> associated type `Model`
//!   (state per layar di `state.rs`, mis. `AiState`)
//! - intent / event UI       -> associated type `Intent`,
//!   dikirim ke satu pintu dispatch di shell
//! - `Navigator`             -> `Navigator<T>` (stack push/pop)
//! - `TabNavigator`          -> `TabNavigator<T>` (workbench)
//! - dialog/bottom-sheet host-> `OverlayHost<T>` (tahap 4)
//! - lifecycle Voyager       -> `on_enter/on_exit/on_dispose`
//! - `Content()` composable  -> `render(&self, shell, cx)`
//!
//! Halaman penuh lama (Home/Mock/Git/Specs/AI/Devtools) sudah
//! dihapus: area utama selalu workbench, drawer ber-tab panel
//! (registry di `route::MODE_TABLE`). Kontrak Screen yang
//! tersisa dipakai seksi Settings pada nested navigator-nya.

#[allow(clippy::wildcard_imports)]
use crate::*;

/// Identitas screen untuk registry/shortcut.
pub(crate) struct ScreenIdentity {
    pub title: &'static str,
    pub icon: Icon,
}

/// Kontrak satu layar. `Model` = `ScreenModel` pemilik state
/// layar; `Intent` = aksi yang bisa dikirim UI layar ini.
/// Lifecycle/render adalah kontrak Voyager untuk layar
/// berikutnya; sheet Pengaturan saat ini dirender shell.
#[allow(dead_code)]
pub(crate) trait Screen {
    type Model;
    type Intent;

    fn identity(&self) -> ScreenIdentity;

    /// Dipanggil saat layar menjadi aktif (Voyager: screen
    /// masuk komposisi / `onDispose` pasangannya di bawah).
    fn on_enter(&self, _shell: &mut Shell, _cx: &mut Context<Shell>) {}

    /// Dipanggil saat layar ditinggalkan ke layar lain.
    fn on_exit(&self, _shell: &mut Shell, _cx: &mut Context<Shell>) {}

    /// Dipanggil saat screen dibuang permanen (pop terakhir /
    /// aplikasi tutup); default tidak melakukan apa-apa karena
    /// model layar hidup selama aplikasi (state bersama).
    #[allow(dead_code)] // dipanggil saat pop permanen/tutup aplikasi
    fn on_dispose(&self, _shell: &mut Shell, _cx: &mut Context<Shell>) {}

    /// Render murni dari state shell (tanpa I/O).
    fn render(&self, shell: &Shell, cx: &mut Context<Shell>) -> gpui::Div;
}

/// Navigator stack ala Voyager: `push` layar baru, `pop`
/// kembali, `replace` mengganti layar aktif tanpa menumpuk.
pub(crate) struct Navigator<T> {
    stack: Vec<T>,
}

impl<T: PartialEq> Navigator<T> {
    pub(crate) fn new(root: T) -> Self {
        Self { stack: vec![root] }
    }

    pub(crate) fn current(&self) -> &T {
        self.stack.last().expect("navigator tidak pernah kosong")
    }

    pub(crate) fn push(&mut self, item: T) {
        if self.current() == &item {
            return;
        }
        self.stack.push(item);
        // Batasi riwayat agar rail bolak-balik tidak menumpuk.
        if self.stack.len() > 32 {
            self.stack.remove(0);
        }
    }

    pub(crate) fn pop(&mut self) -> Option<T> {
        if self.stack.len() > 1 {
            self.stack.pop()
        } else {
            None
        }
    }

    pub(crate) fn replace(&mut self, item: T) {
        if let Some(top) = self.stack.last_mut() {
            *top = item;
        }
    }

    pub(crate) fn can_pop(&self) -> bool {
        self.stack.len() > 1
    }

    pub(crate) fn depth(&self) -> usize {
        self.stack.len()
    }
}

/// `TabNavigator` ala Voyager untuk workbench dokumen: daftar
/// tab + tab aktif, seleksi berikutnya/sebelumnya melingkar.
pub(crate) struct TabNavigator<T> {
    pub items: Vec<T>,
    pub active: usize,
}

impl<T> TabNavigator<T> {
    pub(crate) fn new() -> Self {
        Self {
            items: Vec::new(),
            active: 0,
        }
    }

    pub(crate) fn select(&mut self, index: usize) {
        if index < self.items.len() {
            self.active = index;
        }
    }

    pub(crate) fn next(&mut self) {
        if !self.items.is_empty() {
            self.active = (self.active + 1) % self.items.len();
        }
    }

    pub(crate) fn previous(&mut self) {
        if !self.items.is_empty() {
            self.active = (self.active + self.items.len() - 1) % self.items.len();
        }
    }
}

/// Host overlay ala Voyager dialog host: tumpukan, yang
/// teratas menerima Esc lebih dulu (dipakai tahap 4).
pub(crate) struct OverlayHost<T: PartialEq> {
    stack: Vec<T>,
}

impl<T: PartialEq> OverlayHost<T> {
    pub(crate) fn new() -> Self {
        Self { stack: Vec::new() }
    }

    pub(crate) fn push(&mut self, item: T) {
        self.stack.retain(|existing| existing != &item);
        self.stack.push(item);
    }

    pub(crate) fn pop(&mut self) -> Option<T> {
        self.stack.pop()
    }

    pub(crate) fn remove(&mut self, item: &T) {
        self.stack.retain(|existing| existing != item);
    }

    pub(crate) fn toggle(&mut self, item: T) {
        if self.contains(&item) {
            self.remove(&item);
        } else {
            self.push(item);
        }
    }

    pub(crate) fn contains(&self, item: &T) -> bool {
        self.stack.contains(item)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        self.stack.iter()
    }
}

/// Satu seksi Settings = screen pada nested navigator;
/// model bersama `SettingsUiState`.
pub(crate) struct SettingsScreen {
    pub section: PrefSection,
}
impl Screen for SettingsScreen {
    type Model = SettingsUiState;
    type Intent = ();
    fn identity(&self) -> ScreenIdentity {
        ScreenIdentity {
            title: self.section.label(),
            icon: self.section.icon(),
        }
    }
    fn render(&self, shell: &Shell, cx: &mut Context<Shell>) -> gpui::Div {
        // Render sheet settings utuh; seksi aktif dari model.
        let _ = self.section;
        shell.render_settings(cx)
    }
}
