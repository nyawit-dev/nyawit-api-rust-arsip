//! feature-editor: editor request lengkap.
//!
//! Pemilih jenis request (HTTP/GraphQL/WebSocket/gRPC), tab
//! Params / Headers / Auth / Body / Vars (variabel pre-request
//! ala Bruno) / Script (pre/post `bru.*`) /
//! Tests / Assertions no-code / GraphQL (docs explorer +
//! visual builder dari introspection), pilihan jenis body
//! (JSON, raw, form, multipart, GraphQL, XML, SOAP), indikator
//! validasi JSON, dan shortcut Ctrl+Enter/T/W/S. State tinggal
//! di sini; shell menerima event.

pub(crate) use ::ui::components::{self, ButtonVariant, TextField};
pub(crate) use ::ui::Icon;
pub(crate) use ::ui::{apply_text_key, TextCursor, TextKeyOutcome, Theme};
pub(crate) use domain::auth::{
    auth_from_lines, auth_kind_hint, auth_to_lines, oauth2_authorize_url,
};
pub(crate) use std::cell::Cell;
pub(crate) use std::collections::BTreeSet;
pub(crate) use std::rc::Rc;

pub(crate) use domain::encoding::{join_query, parse_key_value_lines, split_query};
pub(crate) use domain::graphql::{GqlOperation, GqlSchema};
pub(crate) use domain::models::{
    ApiRequest, Auth, FormField, GrpcConfig, Header, Method, RequestBody, RequestKind,
    RequestSettings, ResponseExample,
};
pub(crate) use domain::response_tools::{
    infer_data_type, markdown_blocks, prettify_xml, DATA_TYPES,
};
pub(crate) use domain::tree::normalize_tags;
pub(crate) use gpui::{
    canvas, div, prelude::*, px, AnyElement, Bounds, ClipboardItem, Context, EventEmitter,
    FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Stateful,
    Window,
};

mod ui;

pub enum EditorEvent {
    Send(Box<ApiRequest>),
    Save(Box<ApiRequest>),
    NewTab,
    CloseTab,
    Changed,
    KindChanged(RequestKind),
    /// Minta shell mengambil introspection GraphQL.
    Introspect(Box<ApiRequest>),
    /// Minta shell membuka pemilih file native (upload binary /
    /// multipart); hasil path dimasukkan ke body oleh shell lewat
    /// `set_body_file_path`.
    PickBodyFile,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Field {
    Url,
    Params,
    Headers,
    Vars,
    Auth,
    Body,
    PreScript,
    PostScript,
    TestsScript,
    Assertions,
    GraphQlSearch,
    Docs,
    Tags,
    SettingsText,
    RowEdit,
    RawContentType,
    /// Satu field berlabel tab Auth; indeks ke daftar kunci
    /// jenis auth aktif (`auth_keys`). Nilai diedit lewat
    /// buffer `auth_edit` lalu ditulis balik ke baris
    /// `kunci=nilai` di `auth_text` (model data tidak berubah).
    AuthKey(usize),
}

impl Field {
    /// Indeks stabil untuk array bounds area teks per field.
    pub(crate) fn index(self) -> usize {
        match self {
            Field::Url => 0,
            Field::Params => 1,
            Field::Headers => 2,
            Field::Vars => 3,
            Field::Auth => 4,
            Field::Body => 5,
            Field::PreScript => 6,
            Field::PostScript => 7,
            Field::TestsScript => 8,
            Field::Assertions => 9,
            Field::GraphQlSearch => 10,
            Field::Docs => 11,
            Field::Tags => 12,
            Field::SettingsText => 13,
            Field::RowEdit => 14,
            Field::RawContentType => 15,
            // Maks 12 kunci (OAuth2): slot 16..=27.
            Field::AuthKey(index) => 16 + index.min(11),
        }
    }
}

/// Seret mouse seleksi yang sedang berjalan di satu field;
/// `word` terisi bila dimulai dari klik ganda (seleksi per kata).
#[derive(Clone)]
pub(crate) struct DragState {
    pub(crate) field: Field,
    pub(crate) word: Option<std::ops::Range<usize>>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum RequestTab {
    Params,
    Headers,
    Auth,
    Body,
    Vars,
    Script,
    Tests,
    Assertions,
    GraphQl,
    Docs,
    Settings,
}

/// Sel grid key/value yang sedang diedit di tempat.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum KvCell {
    Key,
    Value,
}

/// Jenis tab key/value (tabel + edit teks massal yang sama).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum KvKind {
    Params,
    Headers,
    Vars,
}

impl KvKind {
    pub(crate) fn id_suffix(self) -> &'static str {
        match self {
            KvKind::Params => "params",
            KvKind::Headers => "headers",
            KvKind::Vars => "vars",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum AuthKind {
    None,
    Inherit,
    Bearer,
    Basic,
    ApiKey,
    Digest,
    OAuth1,
    OAuth2,
    AwsSigV4,
    Wsse,
    EdgeGrid,
    Ntlm,
}

impl AuthKind {
    pub(crate) fn all() -> [AuthKind; 12] {
        [
            AuthKind::None,
            AuthKind::Inherit,
            AuthKind::Bearer,
            AuthKind::Basic,
            AuthKind::ApiKey,
            AuthKind::Digest,
            AuthKind::OAuth1,
            AuthKind::OAuth2,
            AuthKind::AwsSigV4,
            AuthKind::Wsse,
            AuthKind::EdgeGrid,
            AuthKind::Ntlm,
        ]
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            AuthKind::None => "Tanpa auth",
            AuthKind::Inherit => "Ikuti collection",
            AuthKind::Bearer => "Bearer",
            AuthKind::Basic => "Basic",
            AuthKind::ApiKey => "API Key",
            AuthKind::Digest => "Digest",
            AuthKind::OAuth1 => "OAuth 1.0",
            AuthKind::OAuth2 => "OAuth 2.0",
            AuthKind::AwsSigV4 => "AWS SigV4",
            AuthKind::Wsse => "WSSE",
            AuthKind::EdgeGrid => "Akamai EdgeGrid",
            AuthKind::Ntlm => "NTLM",
        }
    }

    pub(crate) fn kind_name(self) -> &'static str {
        match self {
            AuthKind::None => "none",
            AuthKind::Inherit => "inherit",
            AuthKind::Bearer => "bearer",
            AuthKind::Basic => "basic",
            AuthKind::ApiKey => "api_key",
            AuthKind::Digest => "digest",
            AuthKind::OAuth1 => "oauth1",
            AuthKind::OAuth2 => "oauth2",
            AuthKind::AwsSigV4 => "aws_sig_v4",
            AuthKind::Wsse => "wsse",
            AuthKind::EdgeGrid => "edgegrid",
            AuthKind::Ntlm => "ntlm",
        }
    }

    pub(crate) fn from_auth(auth: &Auth) -> AuthKind {
        match auth {
            Auth::None => AuthKind::None,
            Auth::Inherit => AuthKind::Inherit,
            Auth::Bearer { .. } => AuthKind::Bearer,
            Auth::Basic { .. } => AuthKind::Basic,
            Auth::ApiKey { .. } => AuthKind::ApiKey,
            Auth::Digest { .. } => AuthKind::Digest,
            Auth::OAuth1 { .. } => AuthKind::OAuth1,
            Auth::OAuth2 { .. } => AuthKind::OAuth2,
            Auth::AwsSigV4 { .. } => AuthKind::AwsSigV4,
            Auth::Wsse { .. } => AuthKind::Wsse,
            Auth::EdgeGrid { .. } => AuthKind::EdgeGrid,
            Auth::Ntlm { .. } => AuthKind::Ntlm,
        }
    }

    pub(crate) fn hint(self) -> &'static str {
        auth_kind_hint(self.kind_name())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum BodyKind {
    None,
    Json,
    Raw,
    Form,
    Multipart,
    GraphQl,
    Xml,
    Soap,
    Sparql,
    Binary,
}

impl BodyKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            BodyKind::None => "Tanpa body",
            BodyKind::Json => "JSON",
            BodyKind::Raw => "Raw teks",
            BodyKind::Form => "Form URL-encoded",
            BodyKind::Multipart => "Multipart (kunci=@file untuk upload)",
            BodyKind::GraphQl => "GraphQL (pisahkan variables dengan ---variables---)",
            BodyKind::Xml => "XML",
            BodyKind::Soap => "SOAP (baris SOAPAction: ... lalu ---envelope---)",
            BodyKind::Sparql => "SPARQL",
            BodyKind::Binary => "Binary (path file)",
        }
    }

    pub(crate) fn short_label(self) -> &'static str {
        match self {
            BodyKind::None => "Tanpa body",
            BodyKind::Json => "JSON",
            BodyKind::Raw => "Raw",
            BodyKind::Form => "Form",
            BodyKind::Multipart => "Multipart",
            BodyKind::GraphQl => "GraphQL",
            BodyKind::Xml => "XML",
            BodyKind::Soap => "SOAP",
            BodyKind::Sparql => "SPARQL",
            BodyKind::Binary => "Binary",
        }
    }

    pub(crate) fn all() -> [BodyKind; 10] {
        [
            BodyKind::None,
            BodyKind::Json,
            BodyKind::Raw,
            BodyKind::Form,
            BodyKind::Multipart,
            BodyKind::GraphQl,
            BodyKind::Xml,
            BodyKind::Soap,
            BodyKind::Sparql,
            BodyKind::Binary,
        ]
    }
}

/// Menu dropdown overlay editor; hanya satu yang terbuka.
/// Semua menu dirender deferred+anchored di atas layout
/// (tidak menggeser konten), tutup saat memilih, Escape,
/// atau klik di luar menu/trigger.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EditorMenu {
    Method,
    Kind,
    Auth,
    Body,
    DataType,
    GqlOperation,
}

impl EditorMenu {
    pub(crate) fn index(self) -> usize {
        match self {
            EditorMenu::Method => 0,
            EditorMenu::Kind => 1,
            EditorMenu::Auth => 2,
            EditorMenu::Body => 3,
            EditorMenu::DataType => 4,
            EditorMenu::GqlOperation => 5,
        }
    }
}

pub struct EditorView {
    pub(crate) theme: Theme,
    pub(crate) name: String,
    pub(crate) kind: RequestKind,
    pub(crate) grpc: Option<GrpcConfig>,
    pub(crate) method: Method,
    pub(crate) open_menu: Option<EditorMenu>,
    /// Bounds trigger tiap menu (diisi canvas tiap frame)
    /// untuk menempelkan overlay anchored tepat di bawahnya.
    pub(crate) menu_anchors: [Rc<Cell<Option<Bounds<Pixels>>>>; 6],
    pub(crate) tab: RequestTab,
    pub(crate) url: String,
    pub(crate) params_text: String,
    pub(crate) headers_text: String,
    /// Variabel pre-request request ini (tab Vars, `nama=nilai`
    /// per baris, `#` nonaktif); dipersist sebagai blok
    /// `bru.setVar` ter-marker di pre-request script snapshot.
    pub(crate) vars_text: String,
    pub(crate) auth_kind: AuthKind,
    pub(crate) auth_text: String,
    pub(crate) body_kind: BodyKind,
    pub(crate) body_text: String,
    pub(crate) pre_script_text: String,
    pub(crate) post_script_text: String,
    pub(crate) tests_script_text: String,
    pub(crate) assertions_text: String,
    pub(crate) docs_text: String,
    /// Tab Docs: false = editor Markdown, true = pratinjau
    /// (toggle, bukan bertumpuk).
    pub(crate) docs_preview: bool,
    pub(crate) tags_text: String,
    pub(crate) settings_text: String,
    pub(crate) examples: Vec<ResponseExample>,
    pub(crate) raw_content_type: String,
    pub(crate) table_mode: bool,
    /// Buffer sel grid KV yang sedang diedit; tiap perubahan
    /// langsung ditulis balik ke barisnya (edit di tempat,
    /// tanpa tombol simpan terpisah).
    pub(crate) row_edit_text: String,
    pub(crate) row_edit_target: Option<(KvKind, usize)>,
    pub(crate) row_edit_cell: KvCell,
    /// Baris asli sebelum edit sel dimulai (Escape memulihkan).
    pub(crate) row_edit_original: String,
    /// Buffer field Auth berlabel yang sedang aktif + kunci
    /// `auth_text` yang diwakilinya.
    pub(crate) auth_edit: String,
    pub(crate) auth_edit_key: Option<&'static str>,
    /// Offset scroll horizontal field URL (px) yang mengikuti
    /// kursor; dicatat renderer tiap frame (interior mutability
    /// karena render `&self`), dipakai juga pemetaan mouse.
    pub(crate) url_scroll: Cell<f32>,
    /// Offset scroll horizontal sel grid KV yang sedang diedit.
    pub(crate) row_scroll: Cell<f32>,
    pub(crate) folder: Option<String>,
    pub(crate) gql_schema: Option<GqlSchema>,
    pub(crate) gql_status: String,
    pub(crate) gql_search: String,
    pub(crate) gql_operation: GqlOperation,
    pub(crate) gql_selected: BTreeSet<String>,
    pub(crate) gql_selected_type: Option<String>,
    pub(crate) available_vars: Vec<(String, String)>,
    pub(crate) active: Field,
    pub(crate) cursor: TextCursor,
    /// Bounds area teks tiap field (diisi renderer pkg/ui tiap
    /// frame) untuk hit-testing klik/seret seleksi.
    pub(crate) field_bounds: [Rc<Cell<Option<Bounds<Pixels>>>>; 28],
    pub(crate) drag: Option<DragState>,
    pub(crate) dirty: bool,
    pub(crate) focus: FocusHandle,
}

mod codec;
mod graphql_render;
mod keyboard;
mod kv;
mod menus;
mod mouse;
mod render_root;
mod tabs_render;
mod view;
pub(crate) use codec::{auth_keys, settings_to_text, split_pre_request_script};
pub(crate) use graphql_render::feature_collections_docs_block;
