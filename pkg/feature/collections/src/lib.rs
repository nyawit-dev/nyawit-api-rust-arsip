//! feature-collections: sidebar pohon collection bersarang.
//!
//! Pohon collection -> folder (bersarang, expand/collapse) ->
//! request, CRUD + clone + copy/paste + geser naik/turun +
//! pindah folder (pengganti drag-drop GPUI), pencarian sidebar,
//! filter tag, dan panel settings collection/folder
//! (auth/headers/vars/script/tests/assertions/docs Markdown).
//! Mutasi memakai operasi murni `domain::tree`; shell menyimpan
//! hasil lewat event `Changed`.

pub(crate) use std::collections::BTreeSet;

pub(crate) use ::ui::components::{self, ButtonVariant, TextField};
pub(crate) use ::ui::Icon;
pub(crate) use ::ui::{apply_text_key, TextCursor, TextKeyOutcome, Theme};
pub(crate) use domain::auth::{auth_from_lines, auth_to_lines};
pub(crate) use domain::models::{
    folder_leaf, ApiRequest, Auth, ClientCert, Collection, CollectionProxy, Header, Method,
    ProtobufSettings, ProxyMode, RequestPreset,
};
pub(crate) use domain::response_tools::{
    headers_from_bulk, headers_to_bulk, html_to_text, markdown_blocks, MdBlock,
};
pub(crate) use domain::scripting::Variable;
pub(crate) use domain::tree::{self, request_matches, TreeClipboard};
pub(crate) use gpui::{
    div, point, prelude::*, px, Anchor, Context, EventEmitter, FocusHandle, KeyDownEvent,
    MouseButton, SharedString, Window,
};

mod ui;

pub enum CollectionsEvent {
    /// Request terpilih + collection-nya (inheritance untuk runner).
    Selected(Box<ApiRequest>, Box<Collection>),
    ImportCollection(String),
    /// Minta shell membuka pemilih file native untuk import.
    PickImportFile,
    /// Minta shell membuka pemilih folder native (Bruno/OpenCollection).
    PickImportFolder,
    ExportCollection(String),
    /// Collection berubah (CRUD/settings); `previous_name` terisi
    /// bila nama berubah agar shell menghapus file lama.
    Changed {
        collection: Box<Collection>,
        previous_name: Option<String>,
    },
    DeletedCollection(String),
    /// Buka Collection App HTML di browser sistem (judul, HTML).
    OpenCollectionApp(String, String),
    /// Periksa pembaruan spec `OpenAPI` collection ini (diff saja).
    OpenApiCheck(String),
    /// Sinkronkan collection ini dari sumber `OpenAPI`-nya.
    OpenApiSync(String),
}

#[derive(Clone, PartialEq)]
pub(crate) enum Node {
    Collection(usize),
    Folder(usize, String),
    Request(usize, usize),
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum ActiveField {
    None,
    Search,
    Import,
    Rename,
    SettingsAuth,
    SettingsHeaders,
    SettingsVars,
    SettingsPre,
    SettingsPost,
    SettingsTests,
    SettingsAssertions,
    SettingsDocs,
    SettingsPresets,
    SettingsAdvanced,
    SettingsApp,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum SettingsTab {
    Auth,
    Headers,
    Vars,
    Script,
    Tests,
    Docs,
    Advanced,
}

pub(crate) struct SettingsState {
    pub(crate) collection: usize,
    pub(crate) folder: Option<String>,
    pub(crate) tab: SettingsTab,
    pub(crate) auth_text: String,
    pub(crate) headers_text: String,
    pub(crate) vars_text: String,
    pub(crate) pre_text: String,
    pub(crate) post_text: String,
    pub(crate) tests_text: String,
    pub(crate) assertions_text: String,
    pub(crate) docs_text: String,
    pub(crate) presets_text: String,
    pub(crate) advanced_text: String,
    pub(crate) app_text: String,
}

pub struct CollectionsView {
    pub(crate) theme: Theme,
    pub(crate) collections: Vec<Collection>,
    pub(crate) expanded: BTreeSet<String>,
    pub(crate) selected: Option<Node>,
    pub(crate) search: String,
    pub(crate) tag_filter: Option<String>,
    pub(crate) clipboard: Option<TreeClipboard>,
    pub(crate) import_path: String,
    /// Panel import terlipat secara default (drawer ringkas).
    pub(crate) import_open: bool,
    pub(crate) rename_text: String,
    pub(crate) renaming: bool,
    /// Node yang menu aksinya (…/klik kanan) sedang terbuka.
    pub(crate) menu_for: Option<Node>,
    /// Baris chip tag diperluas melewati batas tampil.
    pub(crate) tags_expanded: bool,
    pub(crate) settings: Option<SettingsState>,
    pub(crate) active: ActiveField,
    pub(crate) cursor: TextCursor,
    pub(crate) status: String,
    pub(crate) focus: FocusHandle,
}

mod actions_render;
mod codec;
mod keyboard;
mod render_root;
mod settings_render;
mod settings_svc;
mod tree_render;
mod view;

pub(crate) use codec::{
    advanced_to_text, apply_advanced_text, presets_from_text, presets_to_text, vars_from_text,
    vars_to_text,
};
pub use settings_render::render_md_block;
