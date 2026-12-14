//! Shell v2: layout akar, title bar, sidebar, workbench, overlay, status.
//! Satu tema Hutan Malam, komponen baru dari crate `ui`, state dari
//! `state::StateStore`, persistensi lewat `nyawit_core::Storage`.

mod actions;
mod render;

use std::collections::HashSet;
use std::path::PathBuf;

use domain::models::{
    ApiRequest, ApiResponse, Environment, HistoryEntry, Method, RequestBody, Settings,
};
use gpui::{
    div, prelude::*, px, AnyElement, App, Context, Entity, FocusHandle, KeyDownEvent, Window,
};
use nyawit_core::Storage;
use ui::{
    Badge, Button, ButtonVariant, Chip, Dialog, Divider, IconButton, Menu, MenuItem, TextField,
    TextFieldModel, Theme, Tone,
};

use crate::navigation::Navigator;
use crate::navigation::Screen as _;
use crate::screens::{SettingsIntent, SettingsModel, SettingsScreen};
use crate::state::StateStore;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DrawerTab {
    Collections,
    Environments,
    History,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EditorTab {
    Params,
    Headers,
    Body,
    Auth,
    Docs,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum FocusField {
    None,
    Search,
    Url,
    DialogInput,
    DialogInput2,
    Body,
    KvKey,
    KvValue,
}

#[derive(Clone)]
pub(crate) enum Overlay {
    None,
    WorkspaceMenu,
    MethodMenu,
    EnvMenu,
    EntityMenu(EntityRef),
    Prompt(PromptKind),
    Confirm(ConfirmKind),
    Settings,
}

#[derive(Clone)]
pub(crate) enum EntityRef {
    Collection(String),
    Folder(String, String),
    Request(String, Option<String>, String),
    Environment(String),
}

#[derive(Clone)]
pub(crate) enum PromptKind {
    NewWorkspace,
    ImportWorkspace,
    RenameWorkspace(String),
    NewCollection,
    ImportCollection,
    RenameCollection(String),
    NewFolder(String, Option<String>),
    RenameFolder(String, String),
    MoveFolder(String, String),
    NewRequest(String, Option<String>),
    RenameRequest(String, Option<String>, String),
    MoveRequest(String, Option<String>, String),
    NewEnvironment,
    RenameEnvironment(String),
    SaveAs,
}

#[derive(Clone)]
pub(crate) enum ConfirmKind {
    DeleteWorkspace(String),
    DeleteCollection(String),
    DeleteFolder(String, String),
    DeleteRequest(String, Option<String>, String),
    DeleteEnvironment(String),
    ClearHistory,
}

pub(crate) struct Shell {
    pub(crate) theme: Theme,
    pub(crate) store: StateStore,
    pub(crate) storage: Storage,
    pub(crate) settings: Settings,
    pub(crate) navigator: Navigator,
    pub(crate) settings_model: SettingsModel,
    pub(crate) drawer: DrawerTab,
    pub(crate) editor_tab: EditorTab,
    pub(crate) sidebar_open: bool,
    pub(crate) overlay: Overlay,
    pub(crate) focus: FocusField,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) search: TextFieldModel,
    pub(crate) url: TextFieldModel,
    pub(crate) dialog_input: TextFieldModel,
    pub(crate) dialog_input2: TextFieldModel,
    pub(crate) body: TextFieldModel,
    pub(crate) kv_key: TextFieldModel,
    pub(crate) kv_value: TextFieldModel,
    pub(crate) kv_index: Option<usize>,
    pub(crate) expanded: HashSet<String>,
    pub(crate) selected_collection: Option<String>,
    pub(crate) response: Option<ApiResponse>,
    pub(crate) response_error: Option<String>,
    pub(crate) sending: bool,
    pub(crate) status: String,
    pub(crate) history: Vec<HistoryEntry>,
}

impl Shell {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let storage = Storage::open_default().unwrap_or_else(|_| {
            Storage::open(PathBuf::from(".nyawit-api")).expect("storage cadangan")
        });
        let (registry, ws_storage) = storage.active_workspace_storage().unwrap_or_else(|_| {
            (
                domain::WorkspaceRegistry::default(),
                storage.clone_for_test(),
            )
        });
        let collections = ws_storage.load_collections().unwrap_or_default();
        let environments = ws_storage.load_environments().unwrap_or_default();
        let settings = storage.load_settings().unwrap_or_default();
        let history = storage.load_history().unwrap_or_default();
        let mut store = StateStore::new(registry, collections, environments);
        if let Some(env) = &settings.active_environment {
            let _ = store.collections.select_environment(Some(env));
        }
        let expanded = store
            .collections
            .collection_names()
            .into_iter()
            .collect::<HashSet<_>>();
        Self {
            theme: Theme::hutan_malam(),
            store,
            storage: ws_storage,
            settings,
            navigator: Navigator::new("workbench"),
            settings_model: SettingsModel { section: "umum" },
            drawer: DrawerTab::Collections,
            editor_tab: EditorTab::Params,
            sidebar_open: true,
            overlay: Overlay::None,
            focus: FocusField::None,
            focus_handle: cx.focus_handle(),
            search: TextFieldModel::new(),
            url: TextFieldModel::with_value("https://httpbin.org/get"),
            dialog_input: TextFieldModel::new(),
            dialog_input2: TextFieldModel::new(),
            body: TextFieldModel::new(),
            kv_key: TextFieldModel::new(),
            kv_value: TextFieldModel::new(),
            kv_index: None,
            expanded,
            selected_collection: None,
            response: None,
            response_error: None,
            sending: false,
            status: "Siap".to_string(),
            history,
        }
    }

    pub(crate) fn active_request(&self) -> Option<&ApiRequest> {
        self.store.documents.active().map(|doc| &doc.request)
    }

    pub(crate) fn known_variables(&self) -> Vec<String> {
        self.store
            .collections
            .active_environment()
            .map_or_default(|env| env.variables.keys().cloned().collect())
    }

    pub(crate) fn sync_editor_from_document(&mut self) {
        if let Some(request) = self.active_request().cloned() {
            self.url.set_value(request.url.clone());
            let body_text = match &request.body {
                RequestBody::Json(text) | RequestBody::Xml(text) | RequestBody::Sparql(text) => {
                    text.clone()
                }
                RequestBody::Raw { text, .. } => text.clone(),
                RequestBody::GraphQl { query, .. } => query.clone(),
                _ => String::new(),
            };
            self.body.set_value(body_text);
        }
    }

    pub(crate) fn apply_editor_to_document(&mut self) {
        let url = self.url.value().to_string();
        let body_text = self.body.value().to_string();
        if let Some(index) = self.store.documents.active_index() {
            if let Some(doc) = self.store.documents.get(index).cloned() {
                let mut request = doc.request;
                request.url = url;
                if !body_text.trim().is_empty() {
                    request.body = RequestBody::Json(body_text);
                }
                let _ = self.store.documents.update_request(index, request);
            }
        }
    }

    pub(crate) fn persist_collection(&mut self, name: &str) {
        if let Some(collection) = self.store.collections.collection(name).cloned() {
            match self.storage.save_collection(&collection) {
                Ok(()) => self.status = format!("Koleksi {name} tersimpan"),
                Err(error) => self.status = format!("Gagal simpan: {error}"),
            }
        }
    }

    pub(crate) fn persist_registry(&mut self) {
        self.store.workspace.sync_active_lists(
            &self.store.collections.collection_names(),
            &self.store.collections.environment_names(),
        );
        if let Err(error) = self.storage.save_registry(self.store.workspace.registry()) {
            self.status = format!("Gagal simpan workspace: {error}");
        }
    }

    pub(crate) fn persist_environments(&mut self) {
        for env in self.store.collections.environments().to_vec() {
            if let Err(error) = self.storage.save_environment(&env) {
                self.status = format!("Gagal simpan environment: {error}");
                return;
            }
        }
        self.settings.active_environment = self
            .store
            .collections
            .active_environment_name()
            .map(ToString::to_string);
        let _ = self.storage.save_settings(&self.settings);
    }

    pub(crate) fn reload_workspace(&mut self) {
        let active = self.store.workspace.active_name().to_string();
        match self.storage.workspace_storage(&active) {
            Ok((_registry, storage)) => {
                let collections = storage.load_collections().unwrap_or_default();
                let environments = storage.load_environments().unwrap_or_default();
                self.storage = storage;
                self.store.load_workspace_data(collections, environments);
                self.expanded = self
                    .store
                    .collections
                    .collection_names()
                    .into_iter()
                    .collect();
                self.response = None;
                self.status = format!("Workspace {} dibuka", self.store.workspace.active_name());
            }
            Err(error) => self.status = format!("Gagal buka workspace: {error}"),
        }
    }

    pub(crate) fn open_request(
        &mut self,
        collection: &str,
        folder: Option<&str>,
        name: &str,
        cx: &mut Context<Self>,
    ) {
        match self.store.open_request_document(collection, folder, name) {
            Ok(_) => {
                self.selected_collection = Some(collection.to_string());
                self.sync_editor_from_document();
                self.status = format!("{name} dibuka");
            }
            Err(error) => self.status = error.to_string(),
        }
        cx.notify();
    }

    pub(crate) fn new_tab(&mut self, cx: &mut Context<Self>) {
        let request = ApiRequest::new("Request baru", Method::Get, "https://httpbin.org/get");
        self.store.documents.open_untitled(request);
        self.sync_editor_from_document();
        cx.notify();
    }

    pub(crate) fn save_active(&mut self, cx: &mut Context<Self>) {
        self.apply_editor_to_document();
        let Some(doc) = self.store.documents.active().cloned() else {
            self.status = "Tidak ada dokumen aktif".to_string();
            cx.notify();
            return;
        };
        if let Some(origin) = doc.origin.clone() {
            if let Some(existing) = self.store.collections.request_mut(
                &origin.collection,
                origin.folder.as_deref(),
                &origin.request_name,
            ) {
                *existing = doc.request.clone();
            }
            self.persist_collection(&origin.collection);
            if let Some(index) = self.store.documents.active_index() {
                let _ = self.store.documents.mark_saved(index);
            }
        } else {
            self.overlay = Overlay::Prompt(PromptKind::SaveAs);
            self.dialog_input.set_value(doc.request.name.clone());
            self.focus = FocusField::DialogInput;
        }
        cx.notify();
    }

    pub(crate) fn send(&mut self, cx: &mut Context<Self>) {
        self.apply_editor_to_document();
        let Some(request) = self.active_request().cloned() else {
            self.status = "Buka request dulu".to_string();
            cx.notify();
            return;
        };
        let env = self
            .store
            .collections
            .active_environment()
            .cloned()
            .unwrap_or_else(|| Environment::new(""));
        let prepared = domain::usecases::prepare_request(&request, &env);
        let settings = self.settings.clone();
        self.sending = true;
        self.response_error = None;
        self.status = "Mengirim…".to_string();
        cx.notify();
        let rx = spawn_send_request(prepared.clone(), settings);
        cx.spawn(async move |this, cx| {
            let result = rx
                .await
                .unwrap_or_else(|_| Err("Pengiriman request dibatalkan".to_string()));
            let _ = this.update(cx, |shell, cx| {
                shell.sending = false;
                match result {
                    Ok(response) => {
                        let entry = HistoryEntry::new(
                            nyawit_core::now_timestamp(),
                            prepared.clone(),
                            &response,
                        );
                        let _ = shell.storage.append_history(entry.clone());
                        shell.history.push(entry);
                        shell.status = format!(
                            "{} · {} ms · {} B",
                            response.status, response.duration_ms, response.size_bytes
                        );
                        shell.response = Some(response);
                    }
                    Err(error) => {
                        shell.response_error = Some(error.clone());
                        shell.status = format!("Gagal: {error}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn spawn_send_request(
    request: ApiRequest,
    settings: Settings,
) -> tokio::sync::oneshot::Receiver<Result<ApiResponse, String>> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    match tokio_runtime() {
        Ok(runtime) => {
            runtime.spawn(async move {
                let result = nyawit_core::send_with_settings(&request, &settings)
                    .await
                    .map_err(|error| error.to_string());
                let _ = tx.send(result);
            });
        }
        Err(error) => {
            let _ = tx.send(Err(error));
        }
    }
    rx
}

fn tokio_runtime() -> Result<&'static tokio::runtime::Runtime, String> {
    static RUNTIME: std::sync::OnceLock<Result<tokio::runtime::Runtime, String>> =
        std::sync::OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Runtime::new()
                .map_err(|error| format!("Gagal memulai runtime Tokio: {error}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

trait StorageClone {
    fn clone_for_test(&self) -> Storage;
}

impl StorageClone for Storage {
    fn clone_for_test(&self) -> Storage {
        Storage::open(self.root().clone()).expect("storage")
    }
}

pub(crate) fn method_color(theme: &Theme, method: Method) -> gpui::Hsla {
    let c = theme.colors;
    match method {
        Method::Get => c.success,
        Method::Post => c.accent,
        Method::Put | Method::Patch => c.warning,
        Method::Delete => c.danger,
        Method::Head | Method::Options => c.info,
    }
}

pub(crate) fn click(
    entity: &Entity<Shell>,
    action: impl Fn(&mut Shell, &mut Context<Shell>) + 'static,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let entity = entity.clone();
    move |_event, _window, cx| {
        entity.update(cx, |shell, cx| action(shell, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::pin::Pin;
    use std::sync::Arc;
    use std::task::{Context as TaskContext, Poll, Wake, Waker};

    struct ThreadWake(std::thread::Thread);

    impl Wake for ThreadWake {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    fn block_on_non_tokio<F: Future>(future: F) -> F::Output {
        let waker = Waker::from(Arc::new(ThreadWake(std::thread::current())));
        let mut cx = TaskContext::from_waker(&waker);
        let mut future = std::pin::pin!(future);
        loop {
            match Pin::as_mut(&mut future).poll(&mut cx) {
                Poll::Ready(output) => return output,
                Poll::Pending => std::thread::park(),
            }
        }
    }

    #[test]
    fn kirim_request_berjalan_di_executor_non_tokio_tanpa_panic() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind port uji");
        let addr = listener.local_addr().expect("alamat lokal");
        let server = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0_u8; 512];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                );
            }
        });

        let request = ApiRequest::new("Uji", Method::Get, format!("http://{addr}/ping"));
        let rx = spawn_send_request(request, Settings::default());
        let result = block_on_non_tokio(rx).expect("channel selesai");
        let response = result.expect("request berhasil lewat runtime Tokio");
        assert_eq!(response.status, 200);
        assert_eq!(response.body, "ok");

        let _ = server.join();
    }
}
