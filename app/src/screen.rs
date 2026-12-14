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
//! Setiap halaman = satu struct Screen yang terdaftar di
//! registry route (`route::MODE_TABLE` + `page_screen` di sini).
//! Menambah halaman: baris registry + struct Screen + render fn.

#[allow(clippy::wildcard_imports)]
use crate::*;

/// Identitas screen untuk registry/rail/shortcut/gate.
pub(crate) struct ScreenIdentity {
    pub id: &'static str,
    pub title: &'static str,
    #[allow(dead_code)] // header halaman tahap 3
    pub icon: Icon,
    pub shortcut: Option<char>,
    pub gate: Option<BetaGate>,
}

/// Kontrak satu layar. `Model` = `ScreenModel` pemilik state
/// layar; `Intent` = aksi yang bisa dikirim UI layar ini.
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

    #[allow(dead_code)] // nested navigator settings tahap 6
    pub(crate) fn replace(&mut self, item: T) {
        if let Some(top) = self.stack.last_mut() {
            *top = item;
        }
    }

    pub(crate) fn can_pop(&self) -> bool {
        self.stack.len() > 1
    }

    #[allow(dead_code)]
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
#[allow(dead_code)] // dipakai stack overlay tahap 4
pub(crate) struct OverlayHost<T: PartialEq> {
    stack: Vec<T>,
}

#[allow(dead_code)] // dipakai stack overlay tahap 4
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

    pub(crate) fn top(&self) -> Option<&T> {
        self.stack.last()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        self.stack.iter()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }
}

fn identity_of(mode: SidebarSection) -> ScreenIdentity {
    let info = mode.info();
    ScreenIdentity {
        id: info.id,
        title: info.label,
        icon: info.icon,
        shortcut: info.shortcut,
        gate: info.gate,
    }
}

/// Layar Home (model: workspace).
pub(crate) struct HomeScreen;
impl Screen for HomeScreen {
    type Model = WorkspaceState;
    type Intent = ();
    fn identity(&self) -> ScreenIdentity {
        identity_of(SidebarSection::Home)
    }
    fn on_enter(&self, shell: &mut Shell, _cx: &mut Context<Shell>) {
        shell.sync_workspace_texts();
    }
    fn render(&self, shell: &Shell, cx: &mut Context<Shell>) -> gpui::Div {
        shell.render_home(cx)
    }
}

/// Layar Mock (model: layanan mock; view entity feature-mock).
pub(crate) struct MockScreen;
impl Screen for MockScreen {
    type Model = ServiceState;
    type Intent = ();
    fn identity(&self) -> ScreenIdentity {
        identity_of(SidebarSection::Mock)
    }
    fn render(&self, shell: &Shell, _cx: &mut Context<Shell>) -> gpui::Div {
        div().flex_1().min_h_0().child(shell.panels.mock.clone())
    }
}

/// Layar Git (view entity feature-git).
pub(crate) struct GitScreen;
impl Screen for GitScreen {
    type Model = PanelViews;
    type Intent = ();
    fn identity(&self) -> ScreenIdentity {
        identity_of(SidebarSection::Git)
    }
    fn render(&self, shell: &Shell, _cx: &mut Context<Shell>) -> gpui::Div {
        div().flex_1().min_h_0().child(shell.panels.git.clone())
    }
}

/// Layar Specs (model: `SpecState`).
pub(crate) struct SpecsScreen;
impl Screen for SpecsScreen {
    type Model = SpecState;
    type Intent = ();
    fn identity(&self) -> ScreenIdentity {
        identity_of(SidebarSection::Specs)
    }
    fn render(&self, shell: &Shell, cx: &mut Context<Shell>) -> gpui::Div {
        shell.render_specs(cx)
    }
}

/// Intent layar AI: satu pintu dispatch di shell.
#[derive(Clone, Copy)]
pub(crate) enum AiIntent {
    Send(&'static str),
    Test,
    ApplyCode,
}

/// Layar AI (model: `AiState`).
pub(crate) struct AiScreen;
impl Screen for AiScreen {
    type Model = AiState;
    type Intent = AiIntent;
    fn identity(&self) -> ScreenIdentity {
        identity_of(SidebarSection::Ai)
    }
    fn on_enter(&self, shell: &mut Shell, _cx: &mut Context<Shell>) {
        if shell.ai.status.is_empty() {
            shell.ai.status = "siap".to_string();
        }
    }
    fn render(&self, shell: &Shell, cx: &mut Context<Shell>) -> gpui::Div {
        shell.render_ai(cx)
    }
}

/// Layar Devtools (model: `DevtoolsState`).
pub(crate) struct DevtoolsScreen;
impl Screen for DevtoolsScreen {
    type Model = DevtoolsState;
    type Intent = ();
    fn identity(&self) -> ScreenIdentity {
        identity_of(SidebarSection::Devtools)
    }
    fn on_enter(&self, shell: &mut Shell, _cx: &mut Context<Shell>) {
        shell.refresh_monitor();
    }
    fn render(&self, shell: &Shell, cx: &mut Context<Shell>) -> gpui::Div {
        shell.render_devtools(cx)
    }
}

/// Satu seksi Settings = screen pada nested navigator
/// (tahap 6); model bersama `SettingsUiState`.
pub(crate) struct SettingsScreen {
    pub section: PrefSection,
}
impl Screen for SettingsScreen {
    type Model = SettingsUiState;
    type Intent = ();
    fn identity(&self) -> ScreenIdentity {
        ScreenIdentity {
            id: self.section.id(),
            title: self.section.label(),
            icon: Icon::Settings,
            shortcut: None,
            gate: None,
        }
    }
    fn render(&self, shell: &Shell, cx: &mut Context<Shell>) -> gpui::Div {
        // Render sheet settings utuh; seksi aktif dari model.
        let _ = self.section;
        shell.render_settings(cx)
    }
}

/// Screen halaman terdaftar untuk sebuah route (registry).
pub(crate) enum PageScreen {
    Home(HomeScreen),
    Mock(MockScreen),
    Git(GitScreen),
    Specs(SpecsScreen),
    Ai(AiScreen),
    Devtools(DevtoolsScreen),
}

pub(crate) fn page_screen(route: Route) -> PageScreen {
    match route {
        Route::Home => PageScreen::Home(HomeScreen),
        Route::Mock => PageScreen::Mock(MockScreen),
        Route::Git => PageScreen::Git(GitScreen),
        Route::Specs => PageScreen::Specs(SpecsScreen),
        Route::Ai => PageScreen::Ai(AiScreen),
        Route::Devtools => PageScreen::Devtools(DevtoolsScreen),
    }
}

impl PageScreen {
    pub(crate) fn identity(&self) -> ScreenIdentity {
        match self {
            PageScreen::Home(screen) => screen.identity(),
            PageScreen::Mock(screen) => screen.identity(),
            PageScreen::Git(screen) => screen.identity(),
            PageScreen::Specs(screen) => screen.identity(),
            PageScreen::Ai(screen) => screen.identity(),
            PageScreen::Devtools(screen) => screen.identity(),
        }
    }

    pub(crate) fn on_enter(&self, shell: &mut Shell, cx: &mut Context<Shell>) {
        match self {
            PageScreen::Home(screen) => screen.on_enter(shell, cx),
            PageScreen::Mock(screen) => screen.on_enter(shell, cx),
            PageScreen::Git(screen) => screen.on_enter(shell, cx),
            PageScreen::Specs(screen) => screen.on_enter(shell, cx),
            PageScreen::Ai(screen) => screen.on_enter(shell, cx),
            PageScreen::Devtools(screen) => screen.on_enter(shell, cx),
        }
    }

    pub(crate) fn on_exit(&self, shell: &mut Shell, cx: &mut Context<Shell>) {
        match self {
            PageScreen::Home(screen) => screen.on_exit(shell, cx),
            PageScreen::Mock(screen) => screen.on_exit(shell, cx),
            PageScreen::Git(screen) => screen.on_exit(shell, cx),
            PageScreen::Specs(screen) => screen.on_exit(shell, cx),
            PageScreen::Ai(screen) => screen.on_exit(shell, cx),
            PageScreen::Devtools(screen) => screen.on_exit(shell, cx),
        }
    }

    pub(crate) fn render(&self, shell: &Shell, cx: &mut Context<Shell>) -> gpui::Div {
        match self {
            PageScreen::Home(screen) => screen.render(shell, cx),
            PageScreen::Mock(screen) => screen.render(shell, cx),
            PageScreen::Git(screen) => screen.render(shell, cx),
            PageScreen::Specs(screen) => screen.render(shell, cx),
            PageScreen::Ai(screen) => screen.render(shell, cx),
            PageScreen::Devtools(screen) => screen.render(shell, cx),
        }
    }
}
