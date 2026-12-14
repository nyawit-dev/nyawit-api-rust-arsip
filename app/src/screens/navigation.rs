//! Navigasi shell: pindah panel drawer + deep link.
//!
//! Area utama selalu workbench; navigasi hanya memilih tab
//! drawer. Route lama (home/mock/git/specs/ai/devtools) tidak
//! ada di registry, jadi deep link ke sana jatuh ke Koleksi.

#[allow(clippy::wildcard_imports)] // modul internal satu crate
use crate::*;

impl Shell {
    /// Pindah panel drawer lewat registry (satu pintu
    /// navigasi; `NavState::go` menyinkronkan tab drawer).
    pub(crate) fn navigate(&mut self, mode: SidebarSection, cx: &mut Context<Self>) {
        self.nav.go(mode);
        self.reveal_drawer();
        self.status_left = mode.info().label.into();
        cx.notify();
    }

    /// Kembali ke panel sebelumnya (Navigator pop, Alt+Kiri).
    pub(crate) fn go_back(&mut self, cx: &mut Context<Self>) {
        if !self.nav.navigator.can_pop() {
            return;
        }
        self.nav.navigator.pop();
        let mode = self.nav.current();
        self.nav.all_tab = mode.panel();
        self.status_left = format!("{} · kembali", mode.info().label).into();
        self.persist_session(cx);
        cx.notify();
    }

    /// Terapkan deep link nyawit:// (arg CLI / palette).
    pub(crate) fn apply_deep_link(&mut self, link: domain::DeepLink, cx: &mut Context<Self>) {
        match link {
            domain::DeepLink::Settings { section } => {
                if let Some(section) = PrefSection::from_id(&section) {
                    self.settings_ui.go_section(section);
                }
                self.overlays.open(Overlay::Settings);
            }
            domain::DeepLink::Page { workspace, route } => {
                if workspace != self.workspace.registry.active
                    && self
                        .workspace
                        .registry
                        .workspaces
                        .iter()
                        .any(|candidate| candidate.name == workspace)
                {
                    self.switch_workspace(&workspace, cx);
                }
                // Route lama yang sudah dihapus jatuh ke Koleksi,
                // bukan diam-diam tidak melakukan apa-apa.
                let mode = SidebarSection::from_id(&route).unwrap_or(SidebarSection::Collections);
                self.navigate(mode, cx);
            }
            domain::DeepLink::Request {
                workspace,
                collection,
                request,
            } => {
                if workspace != self.workspace.registry.active
                    && self
                        .workspace
                        .registry
                        .workspaces
                        .iter()
                        .any(|candidate| candidate.name == workspace)
                {
                    self.switch_workspace(&workspace, cx);
                }
                let collections = self
                    .container
                    .manage_collections
                    .as_ref()
                    .and_then(|uc| uc.execute_list().ok())
                    .unwrap_or_default();
                let found = collections
                    .iter()
                    .find(|candidate| candidate.name == collection)
                    .and_then(|candidate| {
                        candidate
                            .requests
                            .iter()
                            .find(|candidate| candidate.name == request)
                            .map(|found| (candidate.clone(), found.clone()))
                    });
                match found {
                    Some((found_collection, found_request)) => {
                        self.workspace.collection_auth = found_collection.auth.clone();
                        self.workspace.collection_context = Some(found_collection);
                        let origin = DocumentOrigin {
                            workspace: self.workspace.registry.active.clone(),
                            collection,
                            request: found_request.name.clone(),
                        };
                        self.open_request(&found_request, Some(origin), cx);
                    }
                    None => {
                        self.status_left =
                            format!("Deep link: {collection}/{request} tidak ditemukan").into();
                    }
                }
            }
        }
        self.persist_session(cx);
        cx.notify();
    }
}
