//! domain: jantung murni Nyawit API, diorganisasi dengan pola yang
//! sama seperti repo Kotlin pengguna:
//!
//! - `model/`    — data class / sealed class (Request, Response,
//!   Collection, Environment, Auth, Body, Settings, Cookie, model
//!   WebSocket/SSE, skema GraphQL, parser .proto).
//! - `contract/` — interface (trait): `HttpTransport`,
//!   `WebSocketTransport`, `GrpcTransport`, `SseTransport`, dan
//!   repository (`CollectionRepository`, `HistoryRepository`,
//!   `EnvironmentRepository`, `CookieRepository`,
//!   `SettingsRepository`, `OAuthTokenRepository`).
//! - `service/`  — domain service (`AuthService` signing,
//!   `VariableService`, `AssertionService`) + aturan murni
//!   (encoding, tokenizer JSON, NTLM).
//! - `usecase/`  — struct use case dengan `execute()`
//!   (`SendRequestUseCase`, `RunCollectionUseCase`,
//!   `ManageCookiesUseCase`, dst), dependensi contract diinjeksi
//!   lewat `new()` (constructor injection).
//!
//! Crate ini TIDAK bergantung reqwest/tokio/GPUI — aturan bisnis
//! bisa dites tanpa jaringan. Crypto (sha1/sha2/md-5/hmac) boleh
//! di sini karena signing adalah aturan murni.
//!
//! Konverter format (Postman/Bruno/OpenAPI/Insomnia/WSDL/cURL/
//! YAML + codegen) ada di crate `pkg/migration`, yang hanya
//! bergantung model domain ini.
//!
//! Alias modul lama (`domain::models`, `domain::auth`,
//! `domain::ports`, `domain::usecases`, ...) dipertahankan sebagai
//! re-export agar feature tidak perlu berubah; struktur internal
//! yang sebenarnya adalah layout di atas.

pub mod contract;
pub mod model;
pub mod service;
pub mod usecase;

// Alias kompatibilitas jalur lama -> lokasi baru.
pub use contract as ports;
pub use model::{
    actions, ai, cookies, deeplink, dotenv, git, graphql, grpc, mock, models, pac, scripting,
    session, spec, sse, websocket, workspace,
};
pub use service::{assertions, auth, encoding, highlight, ntlm, response_tools, runner, tree};
pub use usecase as usecases;

pub use actions::{
    action_for_chord, chord_from_parts, default_keybindings, effective_keybindings, fuzzy_score,
    keybinding_conflicts, keybindings_to_text, normalize_chord, parse_keybindings_text,
    search_palette, version_is_newer, AppAction, KeyBinding, PaletteAction, PaletteItem,
};
pub use ai::{
    build_chat_request, chat_messages, explain_script_messages, extract_code_block,
    fix_script_messages, generate_script_messages, mask_secret, model_suggestions,
    parse_chat_response, redact_secret, AiChatRequest, AiMessage, AiProvider, AiRole,
};
pub use assertions::{
    assertions_from_lines, assertions_to_lines, check_assertions, Assertion, AssertionResult,
};
pub use auth::{apply_auth, apply_auth_with_context, AppliedAuth, AuthContext};
pub use contract::{
    CollectionRepository, CookieRepository, EnvironmentRepository, GrpcTransport,
    HistoryRepository, HttpTransport, OAuth2TokenRepository, OAuthTokenRepository, RepositoryError,
    ScriptEngine, SettingsRepository, SseTransport, TransportError, WebSocketTransport,
};
pub use cookies::{Cookie, CookieJar};
pub use deeplink::{parse_deep_link, DeepLink};
pub use dotenv::{valid_key as dotenv_valid_key, DotEnvDocument, DotEnvLine};
pub use git::{
    parse_git_branches, parse_git_log, parse_git_status, GitBranch, GitCommit, GitFileStatus,
    GitStatus, GIT_LOG_FORMAT,
};
pub use graphql::{parse_introspection, GqlOperation, GqlSchema, INTROSPECTION_QUERY};
pub use grpc::{parse_proto, ProtoFile};
pub use highlight::{highlight_json, validate_json, Token, TokenKind};
pub use mock::{
    matcher_matches, mock_from_collection, path_from_url, path_matches, IncomingMockRequest,
    MockLogEntry, MockMatcher, MockResponseSpec, MockRoute, MockServerConfig,
};
pub use models::{
    folder_leaf, folder_parent, prompt_variables_in, soap_action_header, soap_envelope,
    substitute_with, ApiKeyPlacement, ApiRequest, ApiResponse, Auth, ClientCert, Collection,
    CollectionProxy, EnvScope, Environment, Folder, FormField, FormValue, GrpcConfig, Header,
    HistoryEntry, KeyValue, Method, OAuth2Grant, ProtobufSettings, ProxyMode, RequestBody,
    RequestKind, RequestPreset, RequestSettings, ResponseExample, ResponseTiming, Settings,
    ThemeStyle, HISTORY_BODY_TRUNCATION_MARKER, HISTORY_RESPONSE_BODY_MAX_BYTES,
};
pub use pac::{evaluate_pac, parse_pac_result, proxy_bypassed, ProxyDecision};
pub use runner::{
    parse_data_file, plan_runs, CancellationToken, PlannedRun, RunRecord, RunReport, RunnerConfig,
};
pub use scripting::{
    PromptFn, RunRequestFn, RunRequestOutcome, ScriptHost, ScriptMode, ScriptOutcome, ScriptPhase,
    ScriptState, SendRequestFn, TestResult, Variable, VariableScopes,
};
pub use service::variable_service::dynamic_variable;
pub use service::{AssertionService, AuthService, VariableService};
pub use session::SessionState;
pub use spec::{diff_endpoints, OpenApiSync, SpecDiff, SpecEndpoint};
pub use sse::{parse_sse, SseEvent, SseParser};
pub use tree::TreeClipboard;
pub use usecase::{
    CookieCommand, CookieOutcome, ExecuteScriptUseCase, ManageCollectionsUseCase,
    ManageCookiesUseCase, ManageEnvironmentsUseCase, ManageHistoryUseCase, ManageSettingsUseCase,
    RunCollectionUseCase, SendRequestUseCase,
};
pub use websocket::{WsConfig, WsDirection, WsLog, WsLogEntry, WsMessageKind, WsState};
pub use workspace::{workspace_slug, Workspace, WorkspaceRegistry, DEFAULT_WORKSPACE};
