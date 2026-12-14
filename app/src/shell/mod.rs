//! Shell v2: layout akar, title bar, sidebar, workbench, overlay, status.
//! Satu tema Hutan Malam, komponen baru dari crate `ui`, state dari
//! `state::StateStore`, persistensi lewat `nyawit_core::Storage`.
//!
//! Penyimpanan dipisah tegas (perbaikan inkonsistensi root vs
//! workspace): `root_storage` adalah folder data akar untuk
//! settings/history/cookies/registry, sedangkan `storage` adalah
//! folder workspace aktif untuk collections/environments. Keduanya
//! tidak pernah tertukar lagi saat workspace berganti.

mod actions;
mod render;
mod settings;

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use domain::cookies::CookieJar;
use domain::models::{
    ApiKeyPlacement, ApiRequest, ApiResponse, Auth, Environment, FormField, FormValue,
    HistoryEntry, KeyValue, Method, OAuth2Grant, RequestBody, Settings,
};
use domain::scripting::TestResult;
use gpui::{
    canvas, div, prelude::*, px, AnyElement, App, Bounds, ClickEvent, Context, Entity, FocusHandle,
    KeyDownEvent, MouseButton, Pixels, Point, Window,
};
use nyawit_core::Storage;
use ui::{
    Badge, Button, ButtonVariant, Chip, Dialog, Divider, IconButton, Menu, MenuItem, Selection,
    Switch, TextField, TextFieldModel, Theme, Tone,
};

use crate::navigation::Navigator;
use crate::navigation::Screen as _;
use crate::screens::{SettingsIntent, SettingsModel, SettingsScreen};
use crate::state::StateStore;
use crate::workbench::streaming::{StreamingMode, StreamingState};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DrawerTab {
    Collections,
    Environments,
    History,
    Cookies,
    Runner,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EditorTab {
    /// Panel streaming (WebSocket/SSE/gRPC) untuk mode streaming.
    Streaming,
    Params,
    Headers,
    Body,
    Auth,
    Docs,
    Vars,
    Script,
    Tests,
    ReqSettings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResponseTab {
    Body,
    Headers,
    Cookies,
    Tests,
    Timeline,
    Examples,
}

/// Semua field teks yang bisa fokus; satu model per varian di `Shell`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum FocusField {
    None,
    Search,
    Url,
    DialogInput,
    DialogInput2,
    Body,
    BodyMeta,
    KvKey,
    KvValue,
    AuthToken,
    AuthUser,
    AuthPass,
    AuthKey,
    AuthValue,
    AuthDomain,
    AuthConsumerKey,
    AuthConsumerSecret,
    AuthTokenSecret,
    AuthTokenUrl,
    AuthAuthUrl,
    AuthClientId,
    AuthClientSecret,
    AuthScope,
    AuthRedirectUri,
    AuthAccessToken,
    AuthRefreshToken,
    AuthAuthorizationCode,
    AuthAccessKey,
    AuthSecretKey,
    AuthRegion,
    AuthService,
    AuthSessionToken,
    AuthClientToken,
    AuthEdgeClientSecret,
    AuthEdgeAccessToken,
    Docs,
    ScriptPre,
    ScriptPost,
    ScriptTests,
    Palette,
    EnvKey,
    EnvValue,
    EnvFile,
    HistoryFilter,
    CookieName,
    CookieValue,
    CookieDomain,
    RunnerDelay,
    RunnerFolder,
    RunnerTags,
    RunnerData,
    SetTimeout,
    SetProxyUrl,
    SetProxyBypass,
    SetProxyPac,
    SetCaPath,
    SetCertHost,
    SetCertPath,
    SetCertPass,
    SetKeybindings,
    SetAutoSaveDelay,
    SetFontSize,
    SetZoom,
    SetScriptTimeout,
    ReqTimeout,
    ReqRedirects,
    ResponseBody,
    WsDraft,
    GrpcProtoPath,
}

impl FocusField {
    pub(crate) fn is_multiline(self) -> bool {
        matches!(
            self,
            Self::Body
                | Self::Docs
                | Self::ScriptPre
                | Self::ScriptPost
                | Self::ScriptTests
                | Self::SetKeybindings
                | Self::EnvFile
                | Self::ResponseBody
        )
    }

    pub(crate) fn is_readonly(self) -> bool {
        matches!(self, Self::ResponseBody)
    }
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
    CommandPalette,
}

/// Jangkar overlay menu: bounds pemicu atau posisi klik.
#[derive(Clone, Copy)]
pub(crate) enum OverlayAnchor {
    Below(Bounds<Pixels>),
    BelowRight(Bounds<Pixels>),
    At(Point<Pixels>),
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
    SaveExample,
}

#[derive(Clone)]
pub(crate) enum ConfirmKind {
    DeleteWorkspace(String),
    DeleteCollection(String),
    DeleteFolder(String, String),
    DeleteRequest(String, Option<String>, String),
    DeleteEnvironment(String),
    ClearHistory,
    ClearCookies,
    CloseDirtyTab(usize),
    CloseOtherDirtyTabs(usize),
}

/// Jenis body yang dipilih di selector; memetakan 1:1 ke `RequestBody`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BodyKind {
    None,
    Json,
    Xml,
    Raw,
    Form,
    Multipart,
    GraphQl,
    Soap,
    Sparql,
    Binary,
}

impl BodyKind {
    pub(crate) fn all() -> [Self; 10] {
        [
            Self::None,
            Self::Json,
            Self::Xml,
            Self::Raw,
            Self::Form,
            Self::Multipart,
            Self::GraphQl,
            Self::Soap,
            Self::Sparql,
            Self::Binary,
        ]
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Json => "JSON",
            Self::Xml => "XML",
            Self::Raw => "Raw",
            Self::Form => "Form",
            Self::Multipart => "Multipart",
            Self::GraphQl => "GraphQL",
            Self::Soap => "SOAP",
            Self::Sparql => "SPARQL",
            Self::Binary => "Binary",
        }
    }

    pub(crate) fn of(body: &RequestBody) -> Self {
        match body {
            RequestBody::None => Self::None,
            RequestBody::Json(_) => Self::Json,
            RequestBody::Xml(_) => Self::Xml,
            RequestBody::Raw { .. } => Self::Raw,
            RequestBody::FormUrlEncoded(_) => Self::Form,
            RequestBody::Multipart(_) => Self::Multipart,
            RequestBody::GraphQl { .. } => Self::GraphQl,
            RequestBody::Soap { .. } => Self::Soap,
            RequestBody::Sparql(_) => Self::Sparql,
            RequestBody::Binary { .. } => Self::Binary,
        }
    }

    /// Label field pendamping (`body_meta`) untuk jenis ini, bila ada.
    pub(crate) fn meta_label(self) -> Option<&'static str> {
        match self {
            Self::Raw | Self::Binary => Some("Content-Type"),
            Self::GraphQl => Some("Variables (JSON)"),
            Self::Soap => Some("SOAPAction"),
            _ => None,
        }
    }
}

/// Semua jenis auth yang bisa disunting penuh di editor Auth —
/// sejajar varian `domain::models::Auth` (termasuk lanjutan:
/// Digest, NTLM, OAuth 1.0/2.0, AWS `SigV4`, `EdgeGrid`, WSSE).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AuthKind {
    None,
    Inherit,
    Bearer,
    Basic,
    ApiKey,
    Digest,
    Ntlm,
    OAuth1,
    OAuth2,
    AwsSigV4,
    EdgeGrid,
    Wsse,
}

impl AuthKind {
    pub(crate) fn all() -> [Self; 12] {
        [
            Self::None,
            Self::Inherit,
            Self::Bearer,
            Self::Basic,
            Self::ApiKey,
            Self::Digest,
            Self::Ntlm,
            Self::OAuth1,
            Self::OAuth2,
            Self::AwsSigV4,
            Self::EdgeGrid,
            Self::Wsse,
        ]
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::None => "Tanpa auth",
            Self::Inherit => "Inherit",
            Self::Bearer => "Bearer",
            Self::Basic => "Basic",
            Self::ApiKey => "API Key",
            Self::Digest => "Digest",
            Self::Ntlm => "NTLM",
            Self::OAuth1 => "OAuth 1.0",
            Self::OAuth2 => "OAuth 2.0",
            Self::AwsSigV4 => "AWS SigV4",
            Self::EdgeGrid => "EdgeGrid",
            Self::Wsse => "WSSE",
        }
    }

    pub(crate) fn of(auth: &Auth) -> Self {
        match auth {
            Auth::None => Self::None,
            Auth::Inherit => Self::Inherit,
            Auth::Bearer { .. } => Self::Bearer,
            Auth::Basic { .. } => Self::Basic,
            Auth::ApiKey { .. } => Self::ApiKey,
            Auth::Digest { .. } => Self::Digest,
            Auth::Ntlm { .. } => Self::Ntlm,
            Auth::OAuth1 { .. } => Self::OAuth1,
            Auth::OAuth2 { .. } => Self::OAuth2,
            Auth::AwsSigV4 { .. } => Self::AwsSigV4,
            Auth::EdgeGrid { .. } => Self::EdgeGrid,
            Auth::Wsse { .. } => Self::Wsse,
        }
    }
}

/// Model form editor Auth: satu `TextFieldModel` per field semua
/// jenis auth. Berpindah jenis lewat chip tidak menghapus nilai
/// jenis lain selama dokumen yang sama terbuka, jadi bolak-balik
/// jenis tidak menghilangkan isian; `load` (buka dokumen lain)
/// membersihkan semuanya agar secret tidak bocor antar-request.
pub(crate) struct AuthForm {
    pub(crate) kind: AuthKind,
    pub(crate) token: TextFieldModel,
    pub(crate) user: TextFieldModel,
    pub(crate) pass: TextFieldModel,
    pub(crate) key: TextFieldModel,
    pub(crate) value: TextFieldModel,
    pub(crate) placement: ApiKeyPlacement,
    pub(crate) domain: TextFieldModel,
    pub(crate) consumer_key: TextFieldModel,
    pub(crate) consumer_secret: TextFieldModel,
    pub(crate) token_secret: TextFieldModel,
    pub(crate) grant: OAuth2Grant,
    pub(crate) token_url: TextFieldModel,
    pub(crate) auth_url: TextFieldModel,
    pub(crate) client_id: TextFieldModel,
    pub(crate) client_secret: TextFieldModel,
    pub(crate) scope: TextFieldModel,
    pub(crate) redirect_uri: TextFieldModel,
    pub(crate) access_token: TextFieldModel,
    pub(crate) refresh_token: TextFieldModel,
    pub(crate) authorization_code: TextFieldModel,
    pub(crate) access_key: TextFieldModel,
    pub(crate) secret_key: TextFieldModel,
    pub(crate) region: TextFieldModel,
    pub(crate) service: TextFieldModel,
    pub(crate) session_token: TextFieldModel,
    pub(crate) client_token: TextFieldModel,
    pub(crate) edge_client_secret: TextFieldModel,
    pub(crate) edge_access_token: TextFieldModel,
}

impl AuthForm {
    pub(crate) fn new() -> Self {
        Self {
            kind: AuthKind::None,
            token: TextFieldModel::new(),
            user: TextFieldModel::new(),
            pass: TextFieldModel::new(),
            key: TextFieldModel::new(),
            value: TextFieldModel::new(),
            placement: ApiKeyPlacement::Header,
            domain: TextFieldModel::new(),
            consumer_key: TextFieldModel::new(),
            consumer_secret: TextFieldModel::new(),
            token_secret: TextFieldModel::new(),
            grant: OAuth2Grant::default(),
            token_url: TextFieldModel::new(),
            auth_url: TextFieldModel::new(),
            client_id: TextFieldModel::new(),
            client_secret: TextFieldModel::new(),
            scope: TextFieldModel::new(),
            redirect_uri: TextFieldModel::new(),
            access_token: TextFieldModel::new(),
            refresh_token: TextFieldModel::new(),
            authorization_code: TextFieldModel::new(),
            access_key: TextFieldModel::new(),
            secret_key: TextFieldModel::new(),
            region: TextFieldModel::new(),
            service: TextFieldModel::new(),
            session_token: TextFieldModel::new(),
            client_token: TextFieldModel::new(),
            edge_client_secret: TextFieldModel::new(),
            edge_access_token: TextFieldModel::new(),
        }
    }

    fn models_mut(&mut self) -> [&mut TextFieldModel; 26] {
        [
            &mut self.token,
            &mut self.user,
            &mut self.pass,
            &mut self.key,
            &mut self.value,
            &mut self.domain,
            &mut self.consumer_key,
            &mut self.consumer_secret,
            &mut self.token_secret,
            &mut self.token_url,
            &mut self.auth_url,
            &mut self.client_id,
            &mut self.client_secret,
            &mut self.scope,
            &mut self.redirect_uri,
            &mut self.access_token,
            &mut self.refresh_token,
            &mut self.authorization_code,
            &mut self.access_key,
            &mut self.secret_key,
            &mut self.region,
            &mut self.service,
            &mut self.session_token,
            &mut self.client_token,
            &mut self.edge_client_secret,
            &mut self.edge_access_token,
        ]
    }

    /// Muat auth dokumen ke form (mengosongkan isian sebelumnya).
    pub(crate) fn load(&mut self, auth: &Auth) {
        for model in self.models_mut() {
            model.set_value(String::new());
        }
        self.placement = ApiKeyPlacement::Header;
        self.grant = OAuth2Grant::default();
        self.kind = AuthKind::of(auth);
        match auth {
            Auth::None | Auth::Inherit => {}
            Auth::Bearer { token } => self.token.set_value(token.clone()),
            Auth::Basic { username, password }
            | Auth::Digest { username, password }
            | Auth::Wsse { username, password } => {
                self.user.set_value(username.clone());
                self.pass.set_value(password.clone());
            }
            Auth::ApiKey {
                key,
                value,
                placement,
            } => {
                self.key.set_value(key.clone());
                self.value.set_value(value.clone());
                self.placement = *placement;
            }
            Auth::Ntlm {
                username,
                password,
                domain,
            } => {
                self.user.set_value(username.clone());
                self.pass.set_value(password.clone());
                self.domain.set_value(domain.clone());
            }
            Auth::OAuth1 {
                consumer_key,
                consumer_secret,
                token,
                token_secret,
            } => {
                self.consumer_key.set_value(consumer_key.clone());
                self.consumer_secret.set_value(consumer_secret.clone());
                self.token.set_value(token.clone());
                self.token_secret.set_value(token_secret.clone());
            }
            Auth::OAuth2 {
                grant,
                token_url,
                auth_url,
                client_id,
                client_secret,
                username,
                password,
                scope,
                redirect_uri,
                access_token,
                refresh_token,
                authorization_code,
            } => {
                self.grant = *grant;
                self.token_url.set_value(token_url.clone());
                self.auth_url.set_value(auth_url.clone());
                self.client_id.set_value(client_id.clone());
                self.client_secret.set_value(client_secret.clone());
                self.user.set_value(username.clone());
                self.pass.set_value(password.clone());
                self.scope.set_value(scope.clone());
                self.redirect_uri.set_value(redirect_uri.clone());
                self.access_token.set_value(access_token.clone());
                self.refresh_token.set_value(refresh_token.clone());
                self.authorization_code
                    .set_value(authorization_code.clone());
            }
            Auth::AwsSigV4 {
                access_key,
                secret_key,
                region,
                service,
                session_token,
            } => {
                self.access_key.set_value(access_key.clone());
                self.secret_key.set_value(secret_key.clone());
                self.region.set_value(region.clone());
                self.service.set_value(service.clone());
                self.session_token.set_value(session_token.clone());
            }
            Auth::EdgeGrid {
                client_token,
                client_secret,
                access_token,
            } => {
                self.client_token.set_value(client_token.clone());
                self.edge_client_secret.set_value(client_secret.clone());
                self.edge_access_token.set_value(access_token.clone());
            }
        }
    }

    /// Rakit `Auth` dari form sesuai jenis terpilih. Field jenis
    /// lain tetap tersimpan di model (tidak ikut terkirim).
    pub(crate) fn build(&self) -> Auth {
        let text = |model: &TextFieldModel| model.value().to_string();
        match self.kind {
            AuthKind::None => Auth::None,
            AuthKind::Inherit => Auth::Inherit,
            AuthKind::Bearer => Auth::Bearer {
                token: text(&self.token),
            },
            AuthKind::Basic => Auth::Basic {
                username: text(&self.user),
                password: text(&self.pass),
            },
            AuthKind::ApiKey => Auth::ApiKey {
                key: text(&self.key),
                value: text(&self.value),
                placement: self.placement,
            },
            AuthKind::Digest => Auth::Digest {
                username: text(&self.user),
                password: text(&self.pass),
            },
            AuthKind::Ntlm => Auth::Ntlm {
                username: text(&self.user),
                password: text(&self.pass),
                domain: text(&self.domain),
            },
            AuthKind::OAuth1 => Auth::OAuth1 {
                consumer_key: text(&self.consumer_key),
                consumer_secret: text(&self.consumer_secret),
                token: text(&self.token),
                token_secret: text(&self.token_secret),
            },
            AuthKind::OAuth2 => Auth::OAuth2 {
                grant: self.grant,
                token_url: text(&self.token_url),
                auth_url: text(&self.auth_url),
                client_id: text(&self.client_id),
                client_secret: text(&self.client_secret),
                username: text(&self.user),
                password: text(&self.pass),
                scope: text(&self.scope),
                redirect_uri: text(&self.redirect_uri),
                access_token: text(&self.access_token),
                refresh_token: text(&self.refresh_token),
                authorization_code: text(&self.authorization_code),
            },
            AuthKind::AwsSigV4 => Auth::AwsSigV4 {
                access_key: text(&self.access_key),
                secret_key: text(&self.secret_key),
                region: text(&self.region),
                service: text(&self.service),
                session_token: text(&self.session_token),
            },
            AuthKind::EdgeGrid => Auth::EdgeGrid {
                client_token: text(&self.client_token),
                client_secret: text(&self.edge_client_secret),
                access_token: text(&self.edge_access_token),
            },
            AuthKind::Wsse => Auth::Wsse {
                username: text(&self.user),
                password: text(&self.pass),
            },
        }
    }
}

/// Normalisasi teks `.env` sebelum ditulis: persis seperti diketik,
/// hanya pastikan diakhiri newline (konvensi file teks/dotenv).
pub(crate) fn normalize_dotenv_text(text: &str) -> String {
    if text.is_empty() || text.ends_with('\n') {
        text.to_string()
    } else {
        format!("{text}\n")
    }
}

/// Masalah validasi isi `.env` (duplikat/nama tidak valid) untuk
/// ditampilkan di editor; tidak menghalangi penyimpanan mentah.
pub(crate) fn dotenv_problems(text: &str) -> Vec<String> {
    domain::DotEnvDocument::parse(text).problems()
}

/// Splitter yang sedang di-drag mouse.
#[derive(Clone, Copy)]
pub(crate) enum Dragging {
    Sidebar { start_x: f32, start_width: f32 },
    Response { start_y: f32, start_height: f32 },
}

#[allow(clippy::struct_excessive_bools)] // keadaan UI memang banyak toggle
pub(crate) struct Shell {
    pub(crate) theme: Theme,
    pub(crate) store: StateStore,
    /// Folder workspace aktif: collections/environments.
    pub(crate) storage: Storage,
    /// Folder data akar: settings/history/cookies/registry.
    pub(crate) root_storage: Storage,
    pub(crate) settings: Settings,
    pub(crate) navigator: Navigator,
    pub(crate) settings_model: SettingsModel,
    pub(crate) drawer: DrawerTab,
    pub(crate) editor_tab: EditorTab,
    pub(crate) response_tab: ResponseTab,
    pub(crate) sidebar_open: bool,
    pub(crate) sidebar_width: f32,
    pub(crate) response_height: f32,
    pub(crate) dragging: Option<Dragging>,
    pub(crate) window_width: f32,
    pub(crate) window_height: f32,
    pub(crate) was_narrow: bool,
    pub(crate) sidebar_was_open_before_narrow: bool,
    pub(crate) overlay: Overlay,
    pub(crate) overlay_anchor: Option<OverlayAnchor>,
    pub(crate) focus: FocusField,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) search: TextFieldModel,
    pub(crate) url: TextFieldModel,
    pub(crate) dialog_input: TextFieldModel,
    pub(crate) dialog_input2: TextFieldModel,
    pub(crate) body: TextFieldModel,
    pub(crate) body_meta: TextFieldModel,
    pub(crate) body_kind: BodyKind,
    pub(crate) kv_key: TextFieldModel,
    pub(crate) kv_value: TextFieldModel,
    pub(crate) kv_index: Option<usize>,
    pub(crate) auth: AuthForm,
    pub(crate) docs: TextFieldModel,
    pub(crate) docs_preview: bool,
    pub(crate) script_pre: TextFieldModel,
    pub(crate) script_post: TextFieldModel,
    pub(crate) script_tests: TextFieldModel,
    pub(crate) palette_query: TextFieldModel,
    pub(crate) palette_index: usize,
    pub(crate) env_key: TextFieldModel,
    pub(crate) env_value: TextFieldModel,
    pub(crate) env_edit_key: Option<String>,
    pub(crate) env_revealed: HashSet<String>,
    /// Editor file `.env` mentah di tab Env: terbuka/tidak, isi,
    /// baseline terakhir dimuat/disimpan (untuk indikator kotor),
    /// dan path yang dibuka (folder workspace aktif).
    pub(crate) env_file_open: bool,
    pub(crate) env_file: TextFieldModel,
    pub(crate) env_file_saved: String,
    pub(crate) env_file_path: Option<PathBuf>,
    pub(crate) history_filter: TextFieldModel,
    pub(crate) cookies: CookieJar,
    pub(crate) cookie_name: TextFieldModel,
    pub(crate) cookie_value: TextFieldModel,
    pub(crate) cookie_domain: TextFieldModel,
    pub(crate) runner_collection: Option<String>,
    pub(crate) runner_delay: TextFieldModel,
    pub(crate) runner_folder: TextFieldModel,
    pub(crate) runner_tags: TextFieldModel,
    pub(crate) runner_data: TextFieldModel,
    pub(crate) runner_bail: bool,
    pub(crate) runner_tests_only: bool,
    pub(crate) runner_running: bool,
    /// Token Stop untuk run yang sedang jalan; `None` bila idle.
    pub(crate) runner_cancel: Option<domain::CancellationToken>,
    pub(crate) runner_results: Vec<String>,
    pub(crate) set_timeout: TextFieldModel,
    pub(crate) set_proxy_url: TextFieldModel,
    pub(crate) set_proxy_bypass: TextFieldModel,
    pub(crate) set_proxy_pac: TextFieldModel,
    pub(crate) set_ca_path: TextFieldModel,
    pub(crate) set_cert_host: TextFieldModel,
    pub(crate) set_cert_path: TextFieldModel,
    pub(crate) set_cert_pass: TextFieldModel,
    pub(crate) set_keybindings: TextFieldModel,
    pub(crate) set_auto_save_delay: TextFieldModel,
    pub(crate) set_font_size: TextFieldModel,
    pub(crate) set_zoom: TextFieldModel,
    pub(crate) set_script_timeout: TextFieldModel,
    pub(crate) req_timeout: TextFieldModel,
    pub(crate) req_redirects: TextFieldModel,
    pub(crate) expanded: HashSet<String>,
    pub(crate) selected_collection: Option<String>,
    pub(crate) response: Option<ApiResponse>,
    pub(crate) response_model: TextFieldModel,
    pub(crate) response_pretty: bool,
    pub(crate) response_tests: Vec<TestResult>,
    pub(crate) response_logs: Vec<String>,
    pub(crate) response_error: Option<String>,
    pub(crate) response_started_at: Option<String>,
    pub(crate) sending: bool,
    /// State sesi WebSocket/SSE/gRPC (lihat `workbench::streaming`).
    pub(crate) streaming: StreamingState,
    pub(crate) status: String,
    pub(crate) history: Vec<HistoryEntry>,
    pub(crate) undo: HashMap<FocusField, Vec<(String, Selection)>>,
    pub(crate) redo: HashMap<FocusField, Vec<(String, Selection)>>,
    pub(crate) last_undo_push: Option<(FocusField, Instant)>,
    pub(crate) autosave_generation: u64,
    /// Bounds pemicu dropdown yang dicatat canvas tiap frame.
    pub(crate) workspace_trigger: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(crate) method_trigger: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(crate) env_trigger: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Shell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let root_storage = Storage::open_default().unwrap_or_else(|_| {
            Storage::open(PathBuf::from(".nyawit-api")).expect("storage cadangan")
        });
        let (registry, ws_storage) = root_storage.active_workspace_storage().unwrap_or_else(|_| {
            (
                domain::WorkspaceRegistry::default(),
                Storage::open(root_storage.root().clone()).expect("storage akar"),
            )
        });
        let collections = ws_storage.load_collections().unwrap_or_default();
        let environments = ws_storage.load_environments().unwrap_or_default();
        // Settings/history/cookies SELALU dari folder data akar,
        // bukan folder workspace aktif.
        let settings = root_storage.load_settings().unwrap_or_default();
        let history = root_storage.load_history().unwrap_or_default();
        let cookies = root_storage.load_cookies().unwrap_or_default();
        let mut store = StateStore::new(registry, collections, environments);
        if let Some(env) = &settings.active_environment {
            let _ = store.collections.select_environment(Some(env));
        }
        let expanded = store
            .collections
            .collection_names()
            .into_iter()
            .collect::<HashSet<_>>();
        let sidebar_width = f32::from(settings.sidebar_width).clamp(200.0, 480.0);
        let response_height = f32::from(settings.response_height).clamp(120.0, 640.0);
        // Tema terskala font/zoom tersimpan, dipasang sebagai tema
        // aktif global agar komponen ui ikut berskala.
        let theme = Theme::hutan_malam().scaled(settings.font_size, settings.zoom_percent);
        Theme::set_current(theme.clone());
        Self {
            theme,
            store,
            storage: ws_storage,
            root_storage,
            settings,
            navigator: Navigator::new("workbench"),
            settings_model: SettingsModel { section: "umum" },
            drawer: DrawerTab::Collections,
            editor_tab: EditorTab::Params,
            response_tab: ResponseTab::Body,
            sidebar_open: true,
            sidebar_width,
            response_height,
            dragging: None,
            window_width: 1360.0,
            window_height: 860.0,
            was_narrow: false,
            sidebar_was_open_before_narrow: true,
            overlay: Overlay::None,
            overlay_anchor: None,
            focus: FocusField::None,
            focus_handle: cx.focus_handle(),
            search: TextFieldModel::new(),
            url: TextFieldModel::with_value("https://httpbin.org/get"),
            dialog_input: TextFieldModel::new(),
            dialog_input2: TextFieldModel::new(),
            body: TextFieldModel::new(),
            body_meta: TextFieldModel::new(),
            body_kind: BodyKind::None,
            kv_key: TextFieldModel::new(),
            kv_value: TextFieldModel::new(),
            kv_index: None,
            auth: AuthForm::new(),
            docs: TextFieldModel::new(),
            docs_preview: false,
            script_pre: TextFieldModel::new(),
            script_post: TextFieldModel::new(),
            script_tests: TextFieldModel::new(),
            palette_query: TextFieldModel::new(),
            palette_index: 0,
            env_key: TextFieldModel::new(),
            env_value: TextFieldModel::new(),
            env_edit_key: None,
            env_revealed: HashSet::new(),
            env_file_open: false,
            env_file: TextFieldModel::new(),
            env_file_saved: String::new(),
            env_file_path: None,
            history_filter: TextFieldModel::new(),
            cookies,
            cookie_name: TextFieldModel::new(),
            cookie_value: TextFieldModel::new(),
            cookie_domain: TextFieldModel::new(),
            runner_collection: None,
            runner_delay: TextFieldModel::with_value("0"),
            runner_folder: TextFieldModel::new(),
            runner_tags: TextFieldModel::new(),
            runner_data: TextFieldModel::new(),
            runner_bail: false,
            runner_tests_only: false,
            runner_running: false,
            runner_cancel: None,
            runner_results: Vec::new(),
            set_timeout: TextFieldModel::new(),
            set_proxy_url: TextFieldModel::new(),
            set_proxy_bypass: TextFieldModel::new(),
            set_proxy_pac: TextFieldModel::new(),
            set_ca_path: TextFieldModel::new(),
            set_cert_host: TextFieldModel::new(),
            set_cert_path: TextFieldModel::new(),
            set_cert_pass: TextFieldModel::new(),
            set_keybindings: TextFieldModel::new(),
            set_auto_save_delay: TextFieldModel::new(),
            set_font_size: TextFieldModel::new(),
            set_zoom: TextFieldModel::new(),
            set_script_timeout: TextFieldModel::new(),
            req_timeout: TextFieldModel::new(),
            req_redirects: TextFieldModel::new(),
            expanded,
            selected_collection: None,
            response: None,
            response_model: TextFieldModel::new(),
            response_pretty: true,
            response_tests: Vec::new(),
            response_logs: Vec::new(),
            response_error: None,
            response_started_at: None,
            sending: false,
            streaming: StreamingState::default(),
            status: "Siap".to_string(),
            history,
            undo: HashMap::new(),
            redo: HashMap::new(),
            last_undo_push: None,
            autosave_generation: 0,
            workspace_trigger: Rc::new(Cell::new(None)),
            method_trigger: Rc::new(Cell::new(None)),
            env_trigger: Rc::new(Cell::new(None)),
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

    /// Muat semua model editor dari dokumen aktif (URL, body+jenisnya,
    /// auth, docs, script, pengaturan per-request).
    pub(crate) fn sync_editor_from_document(&mut self) {
        let Some(request) = self.active_request().cloned() else {
            return;
        };
        self.url.set_value(request.url.clone());
        self.body_kind = BodyKind::of(&request.body);
        let (body_text, meta) = body_editor_parts(&request.body);
        self.body.set_value(body_text);
        self.body_meta.set_value(meta);
        self.docs.set_value(request.docs.clone());
        self.script_pre
            .set_value(request.pre_request_script.clone());
        self.script_post
            .set_value(request.post_response_script.clone());
        self.script_tests.set_value(request.tests_script.clone());
        self.req_timeout.set_value(
            request
                .settings
                .timeout_secs
                .map_or_default(|v| v.to_string()),
        );
        self.req_redirects.set_value(
            request
                .settings
                .max_redirects
                .map_or_default(|v| v.to_string()),
        );
        self.auth.load(&request.auth);
        self.sync_streaming_from_document();
        self.undo.clear();
        self.redo.clear();
    }

    /// Tulis model editor kembali ke dokumen. Varian `RequestBody`
    /// dipertahankan sesuai selector jenis (tidak lagi dipaksa JSON),
    /// dan auth dirakit dari form Auth (semua jenis, termasuk
    /// lanjutan hasil import, bisa disunting).
    pub(crate) fn apply_editor_to_document(&mut self) {
        let Some(index) = self.store.documents.active_index() else {
            return;
        };
        let Some(doc) = self.store.documents.get(index).cloned() else {
            return;
        };
        let mut request = doc.request;
        request.url = self.url.value().to_string();
        request.body = build_body(
            self.body_kind,
            self.body.value(),
            self.body_meta.value(),
            &request.body,
        );
        request.auth = self.auth.build();
        request.docs = self.docs.value().to_string();
        request.pre_request_script = self.script_pre.value().to_string();
        request.post_response_script = self.script_post.value().to_string();
        request.tests_script = self.script_tests.value().to_string();
        request.settings.timeout_secs = self.req_timeout.value().trim().parse().ok();
        request.settings.max_redirects = self.req_redirects.value().trim().parse().ok();
        self.apply_streaming_to_document(&mut request);
        let _ = self.store.documents.update_request(index, request);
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
        if let Err(error) = self
            .root_storage
            .save_registry(self.store.workspace.registry())
        {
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
        self.persist_settings();
    }

    /// Settings selalu ke folder data akar.
    pub(crate) fn persist_settings(&mut self) {
        if let Err(error) = self.root_storage.save_settings(&self.settings) {
            self.status = format!("Gagal simpan pengaturan: {error}");
        }
    }

    /// Skala ulang tema live dari `font_size`/`zoom_percent`
    /// settings dan pasang sebagai tema aktif global komponen ui.
    /// Pemanggil bertanggung jawab atas `cx.notify()`.
    pub(crate) fn refresh_theme(&mut self) {
        self.theme =
            Theme::hutan_malam().scaled(self.settings.font_size, self.settings.zoom_percent);
        Theme::set_current(self.theme.clone());
    }

    pub(crate) fn persist_cookies(&mut self) {
        if let Err(error) = self.root_storage.save_cookies(&self.cookies) {
            self.status = format!("Gagal simpan cookie: {error}");
        }
    }

    pub(crate) fn reload_workspace(&mut self) {
        let active = self.store.workspace.active_name().to_string();
        // Registry dicari dari folder akar; hasil storage adalah
        // folder workspace tujuan. root_storage tidak berubah.
        match self.root_storage.workspace_storage(&active) {
            Ok((_registry, storage)) => {
                let collections = storage.load_collections().unwrap_or_default();
                let environments = storage.load_environments().unwrap_or_default();
                self.storage = storage;
                // Editor .env menunjuk folder workspace lama; tutup
                // agar simpan tidak menulis ke workspace yang salah.
                self.env_file_open = false;
                self.env_file_path = None;
                self.env_file.set_value(String::new());
                self.env_file_saved = String::new();
                self.store.load_workspace_data(collections, environments);
                self.expanded = self
                    .store
                    .collections
                    .collection_names()
                    .into_iter()
                    .collect();
                self.response = None;
                self.response_error = None;
                self.sync_response_model();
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
        self.apply_editor_to_document();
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
        self.apply_editor_to_document();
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

    /// Samakan model teks response (bisa diblok/salin) dengan
    /// response aktif + pilihan prettify.
    pub(crate) fn sync_response_model(&mut self) {
        let text = self.response.as_ref().map_or_default(|response| {
            if self.response_pretty {
                response.pretty_body()
            } else {
                response.body.clone()
            }
        });
        let selection = self.response_model.selection();
        self.response_model.set_value(text);
        self.response_model.set_selection(selection);
    }

    pub(crate) fn send(&mut self, cx: &mut Context<Self>) {
        // Mode streaming: aksi utama adalah hubung/putus (WS),
        // mulai/berhenti (SSE), atau invoke (gRPC), bukan kirim HTTP.
        if self
            .streaming_mode()
            .is_some_and(StreamingMode::is_streaming)
        {
            self.editor_tab = EditorTab::Streaming;
            self.streaming_primary_action(cx);
            return;
        }
        self.apply_editor_to_document();
        let Some(request) = self.active_request().cloned() else {
            self.status = "Buka request dulu".to_string();
            cx.notify();
            return;
        };
        let collection = self
            .store
            .documents
            .active()
            .and_then(|doc| doc.origin.as_ref())
            .and_then(|origin| self.store.collections.collection(&origin.collection))
            .cloned();
        let env = self
            .store
            .collections
            .active_environment()
            .cloned()
            .unwrap_or_else(|| Environment::new(""));
        let settings = self.settings.clone();
        let prompt_values: Vec<(String, String)> = settings
            .prompt_variables
            .iter()
            .map(|var| (var.name.clone(), var.value.clone()))
            .collect();
        self.sending = true;
        // Response lama tidak boleh menutupi hasil kiriman ini:
        // kosongkan sejak mulai (panel menampilkan "Mengirim…"),
        // bukan hanya saat response baru tiba.
        self.response = None;
        self.response_error = None;
        self.sync_response_model();
        self.response_started_at = Some(nyawit_core::now_timestamp());
        self.status = "Mengirim…".to_string();
        cx.notify();
        let rx = spawn_scripted_request(
            request,
            collection,
            env,
            settings,
            Some(self.root_storage.clone()),
            prompt_values,
        );
        cx.spawn(async move |this, cx| {
            let outcome = rx.await.unwrap_or_else(|_| SendOutcome {
                prepared: None,
                response: None,
                tests: Vec::new(),
                logs: Vec::new(),
                error: Some("Pengiriman request dibatalkan".to_string()),
            });
            let _ = this.update(cx, |shell, cx| {
                shell.sending = false;
                shell.response_tests = outcome.tests;
                shell.response_logs = outcome.logs;
                // Cookie jar mungkin berubah oleh Set-Cookie/script.
                shell.cookies = shell.root_storage.load_cookies().unwrap_or_default();
                match resolve_send_outcome(outcome.response, outcome.error) {
                    SendResolution::Success(response) => {
                        if let Some(prepared) = outcome.prepared {
                            let entry = HistoryEntry::new(
                                nyawit_core::now_timestamp(),
                                prepared,
                                &response,
                            );
                            let _ = shell.root_storage.append_history(entry.clone());
                            shell.history.push(entry);
                            // Samakan dengan prune storage (200 terbaru).
                            if shell.history.len() > nyawit_core::MAX_HISTORY_ENTRIES {
                                let excess = shell.history.len() - nyawit_core::MAX_HISTORY_ENTRIES;
                                shell.history.drain(..excess);
                            }
                        }
                        shell.status = format!(
                            "{} · {} ms · {} B",
                            response.status, response.duration_ms, response.size_bytes
                        );
                        shell.response = Some(response);
                        shell.response_error = None;
                    }
                    SendResolution::Failure(error) => {
                        // Pertahanan berlapis: error selalu menang atas
                        // response lama, walau suatu saat pengosongan
                        // di awal kirim terlewat.
                        shell.response = None;
                        shell.response_error = Some(error.clone());
                        shell.status = format!("Gagal: {error}");
                    }
                    SendResolution::Skipped => {
                        shell.response = None;
                        shell.response_error =
                            Some("Request dilewati script (skipRequest)".to_string());
                        shell.status = "Request dilewati script".to_string();
                    }
                }
                shell.sync_response_model();
                cx.notify();
            });
        })
        .detach();
    }
}

/// Hasil akhir satu pengiriman yang siap diterapkan ke panel
/// response. Cabang gagal/dilewati sengaja tidak membawa response
/// apa pun, sehingga response sukses sebelumnya tidak bisa
/// tertinggal menutupi error kiriman terakhir.
pub(crate) enum SendResolution {
    Success(ApiResponse),
    Failure(String),
    Skipped,
}

/// Petakan `(response, error)` dari runner ke [`SendResolution`]:
/// response yang tiba menang (error script sesudahnya tidak
/// menghapusnya), tanpa response berarti gagal atau dilewati.
pub(crate) fn resolve_send_outcome(
    response: Option<ApiResponse>,
    error: Option<String>,
) -> SendResolution {
    match (response, error) {
        (Some(response), _) => SendResolution::Success(response),
        (None, Some(error)) => SendResolution::Failure(error),
        (None, None) => SendResolution::Skipped,
    }
}

/// Hasil satu pengiriman lewat `ScriptedRunner` (script + assertion
/// + cookie ikut jalan, sama seperti CLI/runner).
pub(crate) struct SendOutcome {
    pub(crate) prepared: Option<ApiRequest>,
    pub(crate) response: Option<ApiResponse>,
    pub(crate) tests: Vec<TestResult>,
    pub(crate) logs: Vec<String>,
    pub(crate) error: Option<String>,
}

fn spawn_scripted_request(
    request: ApiRequest,
    collection: Option<domain::models::Collection>,
    env: Environment,
    settings: Settings,
    storage: Option<Storage>,
    prompt_values: Vec<(String, String)>,
) -> tokio::sync::oneshot::Receiver<SendOutcome> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let runner = nyawit_core::ScriptedRunner::new(storage);
        let mut state = runner.initial_state(&settings, &env, collection.as_ref(), "");
        let prompt: domain::scripting::PromptFn = Rc::new(move |name: &str| {
            prompt_values
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        });
        let result = runner.run_single(
            &request,
            collection.as_ref(),
            &settings,
            &mut state,
            &prompt,
        );
        let _ = tx.send(SendOutcome {
            prepared: Some(result.request),
            response: result.response,
            tests: result.tests,
            logs: result.logs,
            error: result.error,
        });
    });
    rx
}

/// Pisah body menjadi teks editor + field pendamping (meta).
pub(crate) fn body_editor_parts(body: &RequestBody) -> (String, String) {
    match body {
        RequestBody::None => (String::new(), String::new()),
        RequestBody::Json(text) | RequestBody::Xml(text) | RequestBody::Sparql(text) => {
            (text.clone(), String::new())
        }
        RequestBody::Raw { content_type, text } => (text.clone(), content_type.clone()),
        RequestBody::GraphQl { query, variables } => (query.clone(), variables.clone()),
        RequestBody::Soap { action, envelope } => (envelope.clone(), action.clone()),
        RequestBody::Binary { path, content_type } => (path.clone(), content_type.clone()),
        RequestBody::FormUrlEncoded(_) | RequestBody::Multipart(_) => {
            (body.editor_text(), String::new())
        }
    }
}

/// Bangun `RequestBody` dari selector + teks editor. Jenis yang sama
/// dengan body lama mempertahankan detail terstruktur sebisa mungkin
/// (enabled form/multipart dipertahankan per nama field).
pub(crate) fn build_body(
    kind: BodyKind,
    text: &str,
    meta: &str,
    previous: &RequestBody,
) -> RequestBody {
    match kind {
        BodyKind::None => RequestBody::None,
        BodyKind::Json => {
            if text.trim().is_empty() && matches!(previous, RequestBody::None) {
                RequestBody::None
            } else {
                RequestBody::Json(text.to_string())
            }
        }
        BodyKind::Xml => RequestBody::Xml(text.to_string()),
        BodyKind::Sparql => RequestBody::Sparql(text.to_string()),
        BodyKind::Raw => RequestBody::Raw {
            content_type: if meta.trim().is_empty() {
                "text/plain".to_string()
            } else {
                meta.trim().to_string()
            },
            text: text.to_string(),
        },
        BodyKind::GraphQl => RequestBody::GraphQl {
            query: text.to_string(),
            variables: meta.to_string(),
        },
        BodyKind::Soap => RequestBody::Soap {
            action: meta.trim().to_string(),
            envelope: text.to_string(),
        },
        BodyKind::Binary => RequestBody::Binary {
            path: text.trim().to_string(),
            content_type: if meta.trim().is_empty() {
                "application/octet-stream".to_string()
            } else {
                meta.trim().to_string()
            },
        },
        BodyKind::Form => RequestBody::FormUrlEncoded(
            parse_kv_lines(text)
                .into_iter()
                .map(|(key, value)| {
                    let enabled = match previous {
                        RequestBody::FormUrlEncoded(rows) => rows
                            .iter()
                            .find(|row| row.key == key)
                            .is_none_or(|row| row.enabled),
                        _ => true,
                    };
                    KeyValue {
                        key,
                        value,
                        enabled,
                    }
                })
                .collect(),
        ),
        BodyKind::Multipart => RequestBody::Multipart(
            parse_kv_lines(text)
                .into_iter()
                .map(|(key, value)| {
                    let enabled = match previous {
                        RequestBody::Multipart(fields) => fields
                            .iter()
                            .find(|field| field.name == key)
                            .is_none_or(|field| field.enabled),
                        _ => true,
                    };
                    let value = match value.strip_prefix('@') {
                        Some(path) => FormValue::File {
                            path: path.to_string(),
                        },
                        None => FormValue::Text { value },
                    };
                    FormField {
                        name: key,
                        value,
                        enabled,
                    }
                })
                .collect(),
        ),
    }
}

/// Baris `kunci=nilai` untuk body Form/Multipart.
pub(crate) fn parse_kv_lines(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            let key = key.trim().to_string();
            if key.is_empty() {
                None
            } else {
                Some((key, value.trim().to_string()))
            }
        })
        .collect()
}

/// Prettify JSON bila valid; selain itu kembalikan teks apa adanya
/// beserta penanda gagal.
pub(crate) fn prettify_json(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    serde_json::to_string_pretty(&value).ok()
}

/// Urutan natural: potongan angka dibandingkan sebagai angka
/// (`05-Apps` sebelum `17-Search`, `folder2` sebelum `folder10`).
pub(crate) fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) => {
                if x.is_ascii_digit() && y.is_ascii_digit() {
                    let mut na = String::new();
                    while ai.peek().is_some_and(char::is_ascii_digit) {
                        na.push(ai.next().expect("peek digit"));
                    }
                    let mut nb = String::new();
                    while bi.peek().is_some_and(char::is_ascii_digit) {
                        nb.push(bi.next().expect("peek digit"));
                    }
                    let ord = na
                        .trim_start_matches('0')
                        .len()
                        .cmp(&nb.trim_start_matches('0').len())
                        .then_with(|| na.trim_start_matches('0').cmp(nb.trim_start_matches('0')))
                        .then_with(|| na.len().cmp(&nb.len()));
                    if ord != std::cmp::Ordering::Equal {
                        return ord;
                    }
                } else {
                    let ord = x.cmp(y);
                    if ord != std::cmp::Ordering::Equal {
                        return ord;
                    }
                    ai.next();
                    bi.next();
                }
            }
        }
    }
}

/// Nada warna status HTTP untuk riwayat/response.
pub(crate) fn status_tone(status: u16) -> Tone {
    match status {
        200..=299 => Tone::Success,
        300..=399 => Tone::Info,
        400..=499 => Tone::Warning,
        _ => Tone::Danger,
    }
}

/// Mask nilai sensitif untuk tampilan (secret env / cookie).
pub(crate) fn mask_value(value: &str) -> String {
    if value.is_empty() {
        "(kosong)".to_string()
    } else {
        "••••••••".to_string()
    }
}

/// Jangkar menu konteks entitas: menu dibuka di kiri-bawah tombol
/// ⋯ agar tidak menutupi tombolnya / keluar sidebar.
pub(crate) fn entity_menu_anchor(position: Point<Pixels>) -> OverlayAnchor {
    OverlayAnchor::At(gpui::point(position.x - px(216.0), position.y + px(10.0)))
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
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let entity = entity.clone();
    move |_event, _window, cx| {
        entity.update(cx, |shell, cx| action(shell, cx));
    }
}

/// Klik yang menerima posisi klik (jangkar menu konteks).
pub(crate) fn click_at(
    entity: &Entity<Shell>,
    action: impl Fn(&mut Shell, Point<Pixels>, &mut Context<Shell>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let entity = entity.clone();
    move |event, _window, cx| {
        let position = event.position();
        entity.update(cx, |shell, cx| action(shell, position, cx));
    }
}

/// Klik pemicu dropdown: jangkar menu diambil dari bounds pemicu yang
/// dicatat canvas; bila belum tercatat, jatuh ke posisi klik.
pub(crate) fn click_trigger(
    entity: &Entity<Shell>,
    trigger: Rc<Cell<Option<Bounds<Pixels>>>>,
    right_aligned: bool,
    action: impl Fn(&mut Shell, &mut Context<Shell>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let entity = entity.clone();
    move |event, _window, cx| {
        let anchor = match trigger.get() {
            Some(bounds) if right_aligned => OverlayAnchor::BelowRight(bounds),
            Some(bounds) => OverlayAnchor::Below(bounds),
            None => OverlayAnchor::At(event.position()),
        };
        entity.update(cx, |shell, cx| {
            shell.overlay_anchor = Some(anchor);
            action(shell, cx);
        });
    }
}

/// Canvas tak terlihat yang mencatat bounds pembungkus pemicu.
pub(crate) fn bounds_recorder(cell: Rc<Cell<Option<Bounds<Pixels>>>>) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .child(canvas(
            move |bounds, _window, _cx| cell.set(Some(bounds)),
            |_bounds, _state, _window, _cx| {},
        ))
        .into_any_element()
}

/// Bungkus pemicu dropdown agar bounds-nya tercatat untuk jangkar menu.
pub(crate) fn trigger_wrap(
    cell: Rc<Cell<Option<Bounds<Pixels>>>>,
    child: impl IntoElement,
) -> AnyElement {
    div()
        .relative()
        .flex_none()
        .child(bounds_recorder(cell))
        .child(child)
        .into_any_element()
}

/// Field teks standar shell: fokus + klik-posisi kursor + drag-select
/// lewat `on_selection_change` komponen `ui`.
pub(crate) fn text_field(
    shell: &Shell,
    entity: &Entity<Shell>,
    id: impl Into<gpui::SharedString>,
    model: TextFieldModel,
    field: FocusField,
    placeholder: &'static str,
    mono: bool,
) -> TextField {
    let entity_click = entity.clone();
    let entity_select = entity.clone();
    TextField::new(id, model)
        .placeholder(placeholder)
        .mono(mono)
        .known_variables(shell.known_variables())
        .focused(shell.focus == field)
        .on_click(move |_event, _window, cx| {
            entity_click.update(cx, |shell, cx| {
                shell.focus = field;
                cx.notify();
            });
        })
        .on_selection_change(move |selection, _window, cx| {
            entity_select.update(cx, |shell, cx| {
                shell.focus = field;
                if let Some(model) = shell.model_for(field) {
                    model.set_selection(selection);
                }
                cx.notify();
            });
        })
}

/// Varian multi-baris dengan nomor baris untuk editor.
pub(crate) fn multiline_field(
    shell: &Shell,
    entity: &Entity<Shell>,
    id: impl Into<gpui::SharedString>,
    model: TextFieldModel,
    field: FocusField,
    placeholder: &'static str,
) -> TextField {
    // Tanpa min_height paksa: saat panel response tinggi, ruang
    // editor bisa di bawah 120px dan tinggi minimum akan membuat
    // baris terbawah meluber terpotong di luar wadahnya. Field
    // mengisi ruang fleksibel wadah (flex_1 + min_h_0) dan
    // menggulir di dalamnya; wadah bertinggi tetap (settings,
    // gRPC) memakai flex_col agar field mengisi penuh.
    text_field(shell, entity, id, model, field, placeholder, true)
        .multiline(true)
        .line_numbers(true)
}

impl Shell {
    pub(crate) fn model_for(&mut self, field: FocusField) -> Option<&mut TextFieldModel> {
        Some(match field {
            FocusField::None => return None,
            FocusField::Search => &mut self.search,
            FocusField::Url => &mut self.url,
            FocusField::DialogInput => &mut self.dialog_input,
            FocusField::DialogInput2 => &mut self.dialog_input2,
            FocusField::Body => &mut self.body,
            FocusField::BodyMeta => &mut self.body_meta,
            FocusField::KvKey => &mut self.kv_key,
            FocusField::KvValue => &mut self.kv_value,
            FocusField::AuthToken => &mut self.auth.token,
            FocusField::AuthUser => &mut self.auth.user,
            FocusField::AuthPass => &mut self.auth.pass,
            FocusField::AuthKey => &mut self.auth.key,
            FocusField::AuthValue => &mut self.auth.value,
            FocusField::AuthDomain => &mut self.auth.domain,
            FocusField::AuthConsumerKey => &mut self.auth.consumer_key,
            FocusField::AuthConsumerSecret => &mut self.auth.consumer_secret,
            FocusField::AuthTokenSecret => &mut self.auth.token_secret,
            FocusField::AuthTokenUrl => &mut self.auth.token_url,
            FocusField::AuthAuthUrl => &mut self.auth.auth_url,
            FocusField::AuthClientId => &mut self.auth.client_id,
            FocusField::AuthClientSecret => &mut self.auth.client_secret,
            FocusField::AuthScope => &mut self.auth.scope,
            FocusField::AuthRedirectUri => &mut self.auth.redirect_uri,
            FocusField::AuthAccessToken => &mut self.auth.access_token,
            FocusField::AuthRefreshToken => &mut self.auth.refresh_token,
            FocusField::AuthAuthorizationCode => &mut self.auth.authorization_code,
            FocusField::AuthAccessKey => &mut self.auth.access_key,
            FocusField::AuthSecretKey => &mut self.auth.secret_key,
            FocusField::AuthRegion => &mut self.auth.region,
            FocusField::AuthService => &mut self.auth.service,
            FocusField::AuthSessionToken => &mut self.auth.session_token,
            FocusField::AuthClientToken => &mut self.auth.client_token,
            FocusField::AuthEdgeClientSecret => &mut self.auth.edge_client_secret,
            FocusField::AuthEdgeAccessToken => &mut self.auth.edge_access_token,
            FocusField::Docs => &mut self.docs,
            FocusField::ScriptPre => &mut self.script_pre,
            FocusField::ScriptPost => &mut self.script_post,
            FocusField::ScriptTests => &mut self.script_tests,
            FocusField::Palette => &mut self.palette_query,
            FocusField::EnvKey => &mut self.env_key,
            FocusField::EnvValue => &mut self.env_value,
            FocusField::EnvFile => &mut self.env_file,
            FocusField::HistoryFilter => &mut self.history_filter,
            FocusField::CookieName => &mut self.cookie_name,
            FocusField::CookieValue => &mut self.cookie_value,
            FocusField::CookieDomain => &mut self.cookie_domain,
            FocusField::RunnerDelay => &mut self.runner_delay,
            FocusField::RunnerFolder => &mut self.runner_folder,
            FocusField::RunnerTags => &mut self.runner_tags,
            FocusField::RunnerData => &mut self.runner_data,
            FocusField::SetTimeout => &mut self.set_timeout,
            FocusField::SetProxyUrl => &mut self.set_proxy_url,
            FocusField::SetProxyBypass => &mut self.set_proxy_bypass,
            FocusField::SetProxyPac => &mut self.set_proxy_pac,
            FocusField::SetCaPath => &mut self.set_ca_path,
            FocusField::SetCertHost => &mut self.set_cert_host,
            FocusField::SetCertPath => &mut self.set_cert_path,
            FocusField::SetCertPass => &mut self.set_cert_pass,
            FocusField::SetKeybindings => &mut self.set_keybindings,
            FocusField::SetAutoSaveDelay => &mut self.set_auto_save_delay,
            FocusField::SetFontSize => &mut self.set_font_size,
            FocusField::SetZoom => &mut self.set_zoom,
            FocusField::SetScriptTimeout => &mut self.set_script_timeout,
            FocusField::ReqTimeout => &mut self.req_timeout,
            FocusField::ReqRedirects => &mut self.req_redirects,
            FocusField::ResponseBody => &mut self.response_model,
            FocusField::WsDraft => &mut self.streaming.ws.draft,
            FocusField::GrpcProtoPath => &mut self.streaming.grpc.proto_path,
        })
    }

    /// Snapshot undo sebelum suntingan; ketikan beruntun dalam
    /// 700ms digabung jadi satu langkah undo.
    pub(crate) fn push_undo(&mut self, field: FocusField, coalesce: bool) {
        let now = Instant::now();
        if coalesce {
            if let Some((last_field, at)) = self.last_undo_push {
                if last_field == field && now.duration_since(at).as_millis() < 700 {
                    self.last_undo_push = Some((field, now));
                    return;
                }
            }
        }
        let Some(model) = self.model_for(field) else {
            return;
        };
        let snapshot = (model.value().to_string(), model.selection());
        let stack = self.undo.entry(field).or_default();
        if stack.last() != Some(&snapshot) {
            stack.push(snapshot);
            if stack.len() > 100 {
                stack.remove(0);
            }
        }
        self.redo.entry(field).or_default().clear();
        self.last_undo_push = Some((field, now));
    }

    pub(crate) fn undo_field(&mut self, field: FocusField) {
        let Some((value, selection)) = self.undo.entry(field).or_default().pop() else {
            return;
        };
        let current = self
            .model_for(field)
            .map(|model| (model.value().to_string(), model.selection()));
        if let Some(current) = current {
            self.redo.entry(field).or_default().push(current);
        }
        if let Some(model) = self.model_for(field) {
            model.set_value(value);
            model.set_selection(selection);
        }
        self.last_undo_push = None;
    }

    pub(crate) fn redo_field(&mut self, field: FocusField) {
        let Some((value, selection)) = self.redo.entry(field).or_default().pop() else {
            return;
        };
        let current = self
            .model_for(field)
            .map(|model| (model.value().to_string(), model.selection()));
        if let Some(current) = current {
            self.undo.entry(field).or_default().push(current);
        }
        if let Some(model) = self.model_for(field) {
            model.set_value(value);
            model.set_selection(selection);
        }
        self.last_undo_push = None;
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
    fn kirim_request_berjalan_di_thread_latar_tanpa_panic() {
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
        let rx = spawn_scripted_request(
            request,
            None,
            Environment::new(""),
            Settings::default(),
            None,
            Vec::new(),
        );
        let outcome = block_on_non_tokio(rx).expect("channel selesai");
        let response = outcome.response.expect("response berhasil");
        assert_eq!(response.status, 200);
        assert_eq!(response.body, "ok");
        let _ = server.join();
    }

    #[test]
    fn body_varian_dipertahankan_saat_simpan() {
        let xml = RequestBody::Xml("<a/>".to_string());
        assert_eq!(
            build_body(BodyKind::Xml, "<b/>", "", &xml),
            RequestBody::Xml("<b/>".to_string())
        );
        let raw = RequestBody::Raw {
            content_type: "text/csv".to_string(),
            text: "a,b".to_string(),
        };
        assert_eq!(
            build_body(BodyKind::Raw, "c,d", "text/csv", &raw),
            RequestBody::Raw {
                content_type: "text/csv".to_string(),
                text: "c,d".to_string()
            }
        );
        let form = RequestBody::FormUrlEncoded(vec![KeyValue {
            key: "a".to_string(),
            value: "1".to_string(),
            enabled: false,
        }]);
        match build_body(BodyKind::Form, "a=2\nb=3", "", &form) {
            RequestBody::FormUrlEncoded(rows) => {
                assert_eq!(rows.len(), 2);
                assert!(!rows[0].enabled, "enabled lama dipertahankan");
                assert!(rows[1].enabled);
            }
            other => panic!("bukan form: {other:?}"),
        }
        assert_eq!(
            build_body(BodyKind::None, "abaikan", "", &xml),
            RequestBody::None
        );
    }

    #[test]
    fn error_kiriman_tidak_menyisakan_response_lama() {
        // Regresi screenshot 12: kiriman gagal sesudah response 200
        // harus berakhir sebagai Failure murni (tanpa response yang
        // bisa menutupi error_card), begitu pula skipRequest.
        match resolve_send_outcome(None, Some("connection refused".to_string())) {
            SendResolution::Failure(error) => assert_eq!(error, "connection refused"),
            _ => panic!("tanpa response + error harus Failure"),
        }
        assert!(matches!(
            resolve_send_outcome(None, None),
            SendResolution::Skipped
        ));
        let response = ApiResponse {
            status: 200,
            headers: Vec::new(),
            body: "ok".to_string(),
            duration_ms: 1,
            size_bytes: 2,
            timing: None,
        };
        match resolve_send_outcome(Some(response), Some("script error".to_string())) {
            SendResolution::Success(response) => assert_eq!(response.status, 200),
            _ => panic!("response yang tiba harus Success"),
        }
    }

    #[test]
    fn form_auth_roundtrip_semua_jenis() {
        // Setiap varian Auth (termasuk lanjutan hasil import) harus
        // utuh melewati load -> build form editor.
        let cases = vec![
            Auth::None,
            Auth::Inherit,
            Auth::Bearer {
                token: "tok".to_string(),
            },
            Auth::Basic {
                username: "u".to_string(),
                password: "p".to_string(),
            },
            Auth::ApiKey {
                key: "X-Key".to_string(),
                value: "v".to_string(),
                placement: ApiKeyPlacement::Query,
            },
            Auth::Digest {
                username: "du".to_string(),
                password: "dp".to_string(),
            },
            Auth::Ntlm {
                username: "nu".to_string(),
                password: "np".to_string(),
                domain: "DOM".to_string(),
            },
            Auth::OAuth1 {
                consumer_key: "ck".to_string(),
                consumer_secret: "cs".to_string(),
                token: "ot".to_string(),
                token_secret: "ots".to_string(),
            },
            Auth::OAuth2 {
                grant: OAuth2Grant::AuthorizationCode,
                token_url: "https://idp/token".to_string(),
                auth_url: "https://idp/authorize".to_string(),
                client_id: "cid".to_string(),
                client_secret: "csecret".to_string(),
                username: "ou".to_string(),
                password: "op".to_string(),
                scope: "read write".to_string(),
                redirect_uri: "https://localhost/cb".to_string(),
                access_token: "at".to_string(),
                refresh_token: "rt".to_string(),
                authorization_code: "code".to_string(),
            },
            Auth::AwsSigV4 {
                access_key: "AKIA".to_string(),
                secret_key: "secret".to_string(),
                region: "ap-southeast-3".to_string(),
                service: "execute-api".to_string(),
                session_token: "session".to_string(),
            },
            Auth::EdgeGrid {
                client_token: "ct".to_string(),
                client_secret: "ecs".to_string(),
                access_token: "eat".to_string(),
            },
            Auth::Wsse {
                username: "wu".to_string(),
                password: "wp".to_string(),
            },
        ];
        assert_eq!(cases.len(), AuthKind::all().len());
        for auth in cases {
            let mut form = AuthForm::new();
            form.load(&auth);
            assert_eq!(form.kind, AuthKind::of(&auth));
            assert_eq!(form.build(), auth, "roundtrip {auth:?}");
        }
    }

    #[test]
    fn ganti_jenis_auth_tidak_menghapus_isian() {
        let digest = Auth::Digest {
            username: "du".to_string(),
            password: "dp".to_string(),
        };
        let mut form = AuthForm::new();
        form.load(&digest);
        form.kind = AuthKind::AwsSigV4;
        form.access_key.set_value("AKIA".to_string());
        assert!(matches!(form.build(), Auth::AwsSigV4 { .. }));
        // Kembali ke Digest: isian lama pulih persis.
        form.kind = AuthKind::Digest;
        assert_eq!(form.build(), digest);
        // Muat dokumen lain membersihkan secret sebelumnya.
        form.load(&Auth::None);
        form.kind = AuthKind::Digest;
        assert_eq!(
            form.build(),
            Auth::Digest {
                username: String::new(),
                password: String::new(),
            }
        );
    }

    #[test]
    fn dotenv_normalisasi_dan_validasi() {
        assert_eq!(normalize_dotenv_text("A=1"), "A=1\n");
        assert_eq!(normalize_dotenv_text("A=1\n"), "A=1\n");
        assert_eq!(normalize_dotenv_text(""), "");
        assert_eq!(dotenv_problems("# ok\nA=1\nB=2\n"), Vec::<String>::new());
        assert_eq!(dotenv_problems("A=1\nA=2\n").len(), 1);
    }

    #[test]
    fn urutan_natural_folder() {
        let mut names = vec!["17-Search", "05-Apps", "01-Auth", "folder10", "folder2"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            names,
            vec!["01-Auth", "05-Apps", "17-Search", "folder2", "folder10"]
        );
    }
}
