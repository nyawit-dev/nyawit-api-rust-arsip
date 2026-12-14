//! Workbench: tab dokumen (overflow scroll), selector jenis
//! request, URL bar, editor sub-tab (Streaming/Params/Headers/
//! Body/Auth/Docs/Vars/Script/Tests/Settings), panel response
//! (splitter + sub-tab). Panel WebSocket/SSE/gRPC di `streaming`.

pub(crate) mod streaming;
use gpui::{div, prelude::*, px, AnyElement, Context, Entity, MouseButton};
use ui::{Badge, Button, ButtonVariant, Chip, EmptyState, IconButton, KvRow, Switch, Tab, Tone};

use crate::shell::{
    click, click_trigger, mask_value, method_color, multiline_field, status_tone, text_field,
    trigger_wrap, AuthKind, BodyKind, Dragging, EditorTab, FocusField, Overlay, PromptKind,
    ResponseTab, Shell,
};

#[allow(clippy::too_many_lines)]
pub(crate) fn workbench(
    shell: &Shell,
    entity: &Entity<Shell>,
    _cx: &mut Context<Shell>,
) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    let mut tabs = div()
        .id("tab-scroll")
        .flex()
        .flex_row()
        .items_end()
        .gap(px(theme.spacing.xs))
        .h(px(theme.metrics.tab_height))
        .px(px(theme.spacing.md))
        .bg(c.app_bg)
        .overflow_x_scroll();
    if !shell.sidebar_open {
        tabs = tabs.child(
            IconButton::new("sidebar-open", "☰")
                .tooltip("Buka sidebar (Ctrl+B)")
                .on_click(click(entity, |shell, cx| {
                    shell.sidebar_open = true;
                    shell.sidebar_was_open_before_narrow = true;
                    cx.notify();
                })),
        );
    }
    for (index, doc) in shell.store.documents.documents().iter().enumerate() {
        let active = shell.store.documents.active_index() == Some(index);
        tabs = tabs.child(
            Tab::new(format!("tab-{index}"), doc.title().to_string())
                .glyph(doc.request.method.to_string())
                .glyph_color(method_color(&theme, doc.request.method))
                .dirty(doc.dirty)
                .selected(active)
                .tooltip(if doc.dirty {
                    "Belum tersimpan — klik kanan tab lain via palette untuk tutup lainnya"
                } else {
                    "Tab request"
                })
                .on_click(click(entity, move |shell, cx| {
                    shell.apply_editor_to_document();
                    let _ = shell.store.documents.activate(index);
                    shell.sync_editor_from_document();
                    cx.notify();
                }))
                .on_close(click(entity, move |shell, cx| {
                    shell.request_close_tab(index, cx);
                })),
        );
    }
    tabs = tabs.child(
        IconButton::new("tab-new", "+")
            .tooltip("Tab baru (Ctrl+T)")
            .on_click(click(entity, super::shell::Shell::new_tab)),
    );

    let Some(request) = shell.active_request().cloned() else {
        return div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(c.panel_bg)
            .child(tabs)
            .child(div().flex_1().flex().items_center().justify_center().child(
                EmptyState::message(
                    "wb-empty",
                    "Tidak ada request terbuka",
                    "Pilih request dari koleksi, atau buat tab baru dengan Ctrl+T.",
                ),
            ))
            .into_any_element();
    };

    let env_label = shell
        .store
        .collections
        .active_environment_name()
        .unwrap_or("Tanpa env")
        .to_string();
    let mode = streaming::StreamingMode::of(&request);
    let (primary_label, primary_loading) = streaming::primary_action_label(shell, mode);
    // Slot metode hanya untuk HTTP/GraphQL; SSE tetap GET, mode
    // streaming lain menampilkan lencana jenisnya.
    let method_slot: AnyElement = match mode {
        streaming::StreamingMode::Http | streaming::StreamingMode::GraphQl => trigger_wrap(
            shell.method_trigger.clone(),
            Button::new("method", format!("{} ▾", request.method))
                .variant(ButtonVariant::Secondary)
                .tooltip("Pilih metode HTTP")
                .on_click(click_trigger(
                    entity,
                    shell.method_trigger.clone(),
                    false,
                    |shell, cx| {
                        shell.overlay = Overlay::MethodMenu;
                        cx.notify();
                    },
                )),
        ),
        streaming::StreamingMode::Sse => div()
            .flex_none()
            .child(Badge::new("method-sse", "GET").tone(Tone::Info))
            .into_any_element(),
        streaming::StreamingMode::WebSocket | streaming::StreamingMode::Grpc => div()
            .flex_none()
            .child(Badge::new("method-kind", mode.label()).tone(Tone::Accent))
            .into_any_element(),
    };
    let url_bar = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(theme.spacing.md))
        .px(px(theme.spacing.xl))
        .py(px(theme.spacing.md))
        .child(method_slot)
        .child(div().flex_1().min_w_0().child(text_field(
            shell,
            entity,
            "url",
            shell.url.clone(),
            FocusField::Url,
            streaming::url_placeholder(mode),
            true,
        )))
        .child(trigger_wrap(
            shell.env_trigger.clone(),
            Chip::new("env-chip", format!("⬢ {env_label}"))
                .tooltip("Pilih environment")
                .on_click(click_trigger(
                    entity,
                    shell.env_trigger.clone(),
                    true,
                    |shell, cx| {
                        shell.overlay = Overlay::EnvMenu;
                        cx.notify();
                    },
                )),
        ))
        .child(
            Button::new("save", "Simpan")
                .variant(ButtonVariant::Ghost)
                .tooltip("Simpan request (Ctrl+S)")
                .on_click(click(entity, super::shell::Shell::save_active)),
        )
        .child(
            Button::new("send", primary_label)
                .variant(ButtonVariant::Primary)
                .glyph(match mode {
                    streaming::StreamingMode::WebSocket => "⇄",
                    streaming::StreamingMode::Grpc => "⬡",
                    streaming::StreamingMode::Sse => "≋",
                    _ => "➤",
                })
                .loading(primary_loading)
                .tooltip("Aksi utama mode ini (Ctrl+Enter)")
                .on_click(click(entity, super::shell::Shell::send)),
        );

    let mut sub_tabs = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(theme.spacing.sm))
        .px(px(theme.spacing.xl))
        .pb(px(theme.spacing.md));
    if mode.is_streaming() {
        sub_tabs = sub_tabs.child(
            Chip::new(
                "sub-streaming",
                format!("Streaming{}", shell.streaming.activity_marker()),
            )
            .selected(shell.editor_tab == EditorTab::Streaming)
            .tooltip("Panel WebSocket/SSE/gRPC")
            .on_click(click(entity, |shell, cx| {
                shell.apply_editor_to_document();
                shell.editor_tab = EditorTab::Streaming;
                cx.notify();
            })),
        );
    }
    for (tab, label) in [
        (EditorTab::Params, "Params"),
        (EditorTab::Headers, "Headers"),
        (EditorTab::Body, "Body"),
        (EditorTab::Auth, "Auth"),
        (EditorTab::Docs, "Docs"),
        (EditorTab::Vars, "Vars"),
        (EditorTab::Script, "Script"),
        (EditorTab::Tests, "Tests"),
        (EditorTab::ReqSettings, "Settings"),
    ] {
        sub_tabs = sub_tabs.child(
            Chip::new(format!("sub-{label}"), label)
                .selected(shell.editor_tab == tab)
                .on_click(click(entity, move |shell, cx| {
                    shell.apply_editor_to_document();
                    shell.editor_tab = tab;
                    cx.notify();
                })),
        );
    }

    // Editor multi-baris mengisi ruang fleksibel; sub-tab lain
    // di-scroll. Response di bawah splitter drag, tinggi fleksibel
    // mengikuti splitter (bukan terkunci 260px).
    let streaming_tab = shell.editor_tab == EditorTab::Streaming && mode.is_streaming();
    let editor_area: AnyElement = if streaming_tab {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(theme.spacing.xl))
            .pb(px(theme.spacing.md))
            .child(streaming::streaming_panel(shell, entity, &request))
            .into_any_element()
    } else if matches!(
        shell.editor_tab,
        EditorTab::Body | EditorTab::Docs | EditorTab::Script | EditorTab::Tests
    ) && !(shell.editor_tab == EditorTab::Docs && shell.docs_preview)
    {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(theme.spacing.xl))
            .pb(px(theme.spacing.lg))
            .child(editor_body(shell, entity, &request))
            .into_any_element()
    } else {
        div()
            .id("editor-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(theme.spacing.xl))
            .pb(px(theme.spacing.md))
            .child(editor_body(shell, entity, &request))
            .into_any_element()
    };

    let mut column = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .bg(c.panel_bg)
        .child(tabs)
        .child(streaming::kind_selector(shell, entity, &request))
        .child(url_bar)
        .child(sub_tabs)
        .child(editor_area);
    if !streaming_tab {
        column = column
            .child(response_splitter(shell, entity))
            .child(response_panel(shell, entity, &request));
    }
    column.into_any_element()
}

/// Pegangan drag untuk mengubah tinggi panel response.
fn response_splitter(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let entity_down = entity.clone();
    div()
        .id("response-splitter")
        .flex_none()
        .h(px(6.0))
        .w_full()
        .bg(theme.colors.border_subtle)
        .hover(|style| style.bg(theme.colors.accent))
        .cursor(gpui::CursorStyle::ResizeUpDown)
        .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
            let start_y = event.position.y.as_f32();
            entity_down.update(cx, |shell, cx| {
                shell.dragging = Some(Dragging::Response {
                    start_y,
                    start_height: shell.response_height,
                });
                cx.notify();
            });
        })
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn editor_body(
    shell: &Shell,
    entity: &Entity<Shell>,
    request: &domain::models::ApiRequest,
) -> AnyElement {
    let theme = shell.theme.clone();
    match shell.editor_tab {
        EditorTab::Streaming => streaming::streaming_panel(shell, entity, request),
        EditorTab::Params => kv_editor(
            shell,
            entity,
            request
                .query_params
                .iter()
                .map(|kv| (kv.key.clone(), kv.value.clone(), kv.enabled))
                .collect::<Vec<_>>()
                .as_slice(),
            "param",
        ),
        EditorTab::Headers => kv_editor(
            shell,
            entity,
            request
                .headers
                .iter()
                .map(|h| (h.name.clone(), h.value.clone(), true))
                .collect::<Vec<_>>()
                .as_slice(),
            "header",
        ),
        EditorTab::Body => body_editor(shell, entity),
        EditorTab::Auth => auth_editor(shell, entity, request),
        EditorTab::Docs => docs_editor(shell, entity),
        EditorTab::Vars => vars_panel(shell, request),
        EditorTab::Script => div()
            .flex()
            .flex_col()
            .gap(px(theme.spacing.md))
            .flex_1()
            .min_h_0()
            .child(note_text(
                shell,
                "Script bru.* sebelum request (pre-request):",
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(multiline_field(
                        shell,
                        entity,
                        "script-pre",
                        shell.script_pre.clone(),
                        FocusField::ScriptPre,
                        "bru.setVar('token', '…')",
                    )),
            )
            .child(note_text(shell, "Script sesudah response (post-response):"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(multiline_field(
                        shell,
                        entity,
                        "script-post",
                        shell.script_post.clone(),
                        FocusField::ScriptPost,
                        "bru.setEnvVar('access_token', res.body.token)",
                    )),
            )
            .into_any_element(),
        EditorTab::Tests => div()
            .flex()
            .flex_col()
            .gap(px(theme.spacing.md))
            .flex_1()
            .min_h_0()
            .child(note_text(
                shell,
                "Script test(...) / expect(...) — hasil tampil di Response > Tests:",
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(multiline_field(
                        shell,
                        entity,
                        "script-tests",
                        shell.script_tests.clone(),
                        FocusField::ScriptTests,
                        "test('status 200', () => expect(res.status).to.equal(200))",
                    )),
            )
            .child(note_text(
                shell,
                format!(
                    "Assertion no-code tersimpan: {} (dijalankan bersama tests script)",
                    request.assertions.len()
                ),
            ))
            .into_any_element(),
        EditorTab::ReqSettings => req_settings_editor(shell, entity, request),
    }
}

fn note_text(shell: &Shell, text: impl Into<String>) -> AnyElement {
    let theme = shell.theme.clone();
    div()
        .flex_none()
        .text_size(px(theme.type_scale.small))
        .text_color(theme.colors.text_muted)
        .child(text.into())
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn body_editor(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut kinds = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(theme.spacing.sm))
        .flex_none();
    for kind in BodyKind::all() {
        kinds = kinds.child(
            Chip::new(format!("body-kind-{}", kind.label()), kind.label())
                .selected(shell.body_kind == kind)
                .on_click(click(entity, move |shell, cx| {
                    shell.apply_editor_to_document();
                    shell.body_kind = kind;
                    shell.apply_editor_to_document();
                    shell.status = format!("Jenis body: {}", kind.label());
                    cx.notify();
                })),
        );
    }
    kinds = kinds.child(div().flex_1()).child(
        Button::new("body-prettify", "Prettify JSON")
            .variant(ButtonVariant::Ghost)
            .tooltip("Format JSON body (Alt+Shift+F)")
            .on_click(click(entity, |shell, cx| {
                shell.prettify_body(cx);
            })),
    );
    let hint = match shell.body_kind {
        BodyKind::None => "Tanpa body. Pilih jenis di atas untuk mulai mengisi.",
        BodyKind::Form => "Satu baris per field: kunci=nilai",
        BodyKind::Multipart => "Satu baris per field: kunci=nilai atau kunci=@/path/file",
        BodyKind::Binary => "Isi editor adalah path file biner di disk.",
        BodyKind::GraphQl => "Query GraphQL di editor; variables JSON di field bawah.",
        _ => "Variabel {{nama}} disorot. Enter baris baru, Ctrl+C/V/X/Z clipboard/undo.",
    };
    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(theme.spacing.md))
        .flex_1()
        .min_h_0()
        .child(kinds)
        .child(note_text(shell, hint));
    if shell.body_kind == BodyKind::None {
        column = column.child(div().flex_1().flex().items_center().justify_center().child(
            EmptyState::message(
                "body-none",
                "Tanpa body",
                "Request ini tidak mengirim body. Pilih JSON/XML/Form/dll di atas.",
            ),
        ));
    } else {
        column = column.child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(multiline_field(
                    shell,
                    entity,
                    "body",
                    shell.body.clone(),
                    FocusField::Body,
                    "{\"nama\": \"{{nama}}\"}",
                )),
        );
    }
    if let Some(label) = shell.body_kind.meta_label() {
        column = column.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.lg))
                .flex_none()
                .child(
                    div()
                        .flex_none()
                        .w(px(150.0))
                        .text_size(px(theme.type_scale.small))
                        .text_color(theme.colors.text_secondary)
                        .child(label),
                )
                .child(div().flex_1().min_w_0().child(text_field(
                    shell,
                    entity,
                    "body-meta",
                    shell.body_meta.clone(),
                    FocusField::BodyMeta,
                    label,
                    true,
                ))),
        );
    }
    column.into_any_element()
}

#[allow(clippy::too_many_lines)]
fn auth_editor(
    shell: &Shell,
    entity: &Entity<Shell>,
    request: &domain::models::ApiRequest,
) -> AnyElement {
    let theme = shell.theme.clone();
    let auth = &shell.auth;
    let mut kinds = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(theme.spacing.sm));
    for kind in AuthKind::all() {
        kinds = kinds.child(
            Chip::new(format!("auth-kind-{}", kind.label()), kind.label())
                .selected(auth.kind == kind)
                .on_click(click(entity, move |shell, cx| {
                    // Nilai jenis lain tetap di model form, jadi
                    // kembali ke jenis sebelumnya memulihkan isian.
                    shell.auth.kind = kind;
                    shell.apply_editor_to_document();
                    shell.status = format!("Jenis auth: {}", kind.label());
                    cx.notify();
                })),
        );
    }
    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(theme.spacing.md))
        .pb(px(theme.spacing.lg))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.md))
                .child(
                    div()
                        .flex_none()
                        .child(Badge::new("auth-badge", request.auth.label()).tone(Tone::Accent)),
                )
                .child(note_text(
                    shell,
                    "Nilai boleh memakai {{variabel}} environment.",
                )),
        )
        .child(kinds);
    let field = |label: &'static str,
                 focus: FocusField,
                 model: ui::TextFieldModel,
                 placeholder: &'static str| {
        labeled_field(shell, entity, label, focus, model, placeholder)
    };
    let user_pass = |column: gpui::Div| {
        column
            .child(field(
                "Username",
                FocusField::AuthUser,
                auth.user.clone(),
                "username",
            ))
            .child(field(
                "Password",
                FocusField::AuthPass,
                auth.pass.clone(),
                "{{password}}",
            ))
    };
    match auth.kind {
        AuthKind::None => {
            column = column.child(note_text(shell, "Request dikirim tanpa header auth."));
        }
        AuthKind::Inherit => {
            column = column.child(note_text(
                shell,
                "Memakai auth folder induk / koleksi saat kirim.",
            ));
        }
        AuthKind::Bearer => {
            column = column.child(field(
                "Token",
                FocusField::AuthToken,
                auth.token.clone(),
                "{{access_token}}",
            ));
        }
        AuthKind::Basic => {
            column = user_pass(column);
        }
        AuthKind::ApiKey => {
            let placement = auth.placement;
            column = column
                .child(field(
                    "Nama key",
                    FocusField::AuthKey,
                    auth.key.clone(),
                    "X-API-Key",
                ))
                .child(field(
                    "Nilai key",
                    FocusField::AuthValue,
                    auth.value.clone(),
                    "{{api_key}}",
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(theme.spacing.sm))
                        .child(note_text(shell, "Letakkan di:"))
                        .child(
                            Chip::new("auth-place-header", "Header")
                                .selected(placement == domain::models::ApiKeyPlacement::Header)
                                .on_click(click(entity, |shell, cx| {
                                    shell.auth.placement = domain::models::ApiKeyPlacement::Header;
                                    shell.apply_editor_to_document();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Chip::new("auth-place-query", "Query")
                                .selected(placement == domain::models::ApiKeyPlacement::Query)
                                .on_click(click(entity, |shell, cx| {
                                    shell.auth.placement = domain::models::ApiKeyPlacement::Query;
                                    shell.apply_editor_to_document();
                                    cx.notify();
                                })),
                        ),
                );
        }
        AuthKind::Digest => {
            column = user_pass(column).child(note_text(
                shell,
                "Challenge-response Digest (RFC 7616) dijalankan otomatis saat server membalas 401.",
            ));
        }
        AuthKind::Ntlm => {
            column = user_pass(column)
                .child(field(
                    "Domain",
                    FocusField::AuthDomain,
                    auth.domain.clone(),
                    "DOMAIN (boleh kosong)",
                ))
                .child(note_text(
                    shell,
                    "Negosiasi NTLM dijalankan otomatis saat server membalas 401.",
                ));
        }
        AuthKind::Wsse => {
            column = user_pass(column).child(note_text(
                shell,
                "Header X-WSSE UsernameToken (PasswordDigest) dibuat saat kirim.",
            ));
        }
        AuthKind::OAuth1 => {
            column = column
                .child(field(
                    "Consumer key",
                    FocusField::AuthConsumerKey,
                    auth.consumer_key.clone(),
                    "{{consumer_key}}",
                ))
                .child(field(
                    "Consumer secret",
                    FocusField::AuthConsumerSecret,
                    auth.consumer_secret.clone(),
                    "{{consumer_secret}}",
                ))
                .child(field(
                    "Token",
                    FocusField::AuthToken,
                    auth.token.clone(),
                    "{{oauth_token}} (boleh kosong)",
                ))
                .child(field(
                    "Token secret",
                    FocusField::AuthTokenSecret,
                    auth.token_secret.clone(),
                    "{{oauth_token_secret}}",
                ))
                .child(note_text(
                    shell,
                    "Request ditandatangani HMAC-SHA1 (OAuth 1.0a) saat kirim.",
                ));
        }
        AuthKind::OAuth2 => {
            let mut grants = div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(theme.spacing.sm))
                .child(note_text(shell, "Grant:"));
            for grant in [
                domain::models::OAuth2Grant::ClientCredentials,
                domain::models::OAuth2Grant::Password,
                domain::models::OAuth2Grant::AuthorizationCode,
                domain::models::OAuth2Grant::Implicit,
            ] {
                grants = grants.child(
                    Chip::new(format!("auth-grant-{}", grant.label()), grant.label())
                        .selected(auth.grant == grant)
                        .on_click(click(entity, move |shell, cx| {
                            shell.auth.grant = grant;
                            shell.apply_editor_to_document();
                            cx.notify();
                        })),
                );
            }
            column = column.child(grants).child(field(
                "Token URL",
                FocusField::AuthTokenUrl,
                auth.token_url.clone(),
                "https://auth.example.com/oauth/token",
            ));
            if matches!(
                auth.grant,
                domain::models::OAuth2Grant::AuthorizationCode
                    | domain::models::OAuth2Grant::Implicit
            ) {
                column = column
                    .child(field(
                        "Auth URL",
                        FocusField::AuthAuthUrl,
                        auth.auth_url.clone(),
                        "https://auth.example.com/oauth/authorize",
                    ))
                    .child(field(
                        "Redirect URI",
                        FocusField::AuthRedirectUri,
                        auth.redirect_uri.clone(),
                        "https://localhost/callback",
                    ));
            }
            column = column
                .child(field(
                    "Client ID",
                    FocusField::AuthClientId,
                    auth.client_id.clone(),
                    "{{client_id}}",
                ))
                .child(field(
                    "Client secret",
                    FocusField::AuthClientSecret,
                    auth.client_secret.clone(),
                    "{{client_secret}}",
                ));
            if auth.grant == domain::models::OAuth2Grant::Password {
                column = user_pass(column);
            }
            column = column.child(field(
                "Scope",
                FocusField::AuthScope,
                auth.scope.clone(),
                "read write (boleh kosong)",
            ));
            if auth.grant == domain::models::OAuth2Grant::AuthorizationCode {
                column = column.child(field(
                    "Authorization code",
                    FocusField::AuthAuthorizationCode,
                    auth.authorization_code.clone(),
                    "kode hasil login browser",
                ));
            }
            column = column
                .child(field(
                    "Access token",
                    FocusField::AuthAccessToken,
                    auth.access_token.clone(),
                    "diisi otomatis / tempel manual",
                ))
                .child(field(
                    "Refresh token",
                    FocusField::AuthRefreshToken,
                    auth.refresh_token.clone(),
                    "boleh kosong",
                ))
                .child(note_text(
                    shell,
                    "Token diambil dari Token URL saat kirim bila access token kosong/kedaluwarsa;                      field grant lain yang tersembunyi tetap tersimpan.",
                ));
        }
        AuthKind::AwsSigV4 => {
            column = column
                .child(field(
                    "Access key",
                    FocusField::AuthAccessKey,
                    auth.access_key.clone(),
                    "{{aws_access_key_id}}",
                ))
                .child(field(
                    "Secret key",
                    FocusField::AuthSecretKey,
                    auth.secret_key.clone(),
                    "{{aws_secret_access_key}}",
                ))
                .child(field(
                    "Region",
                    FocusField::AuthRegion,
                    auth.region.clone(),
                    "us-east-1",
                ))
                .child(field(
                    "Service",
                    FocusField::AuthService,
                    auth.service.clone(),
                    "execute-api",
                ))
                .child(field(
                    "Session token",
                    FocusField::AuthSessionToken,
                    auth.session_token.clone(),
                    "boleh kosong (kredensial sementara)",
                ))
                .child(note_text(
                    shell,
                    "Request ditandatangani AWS Signature Version 4 saat kirim.",
                ));
        }
        AuthKind::EdgeGrid => {
            column = column
                .child(field(
                    "Client token",
                    FocusField::AuthClientToken,
                    auth.client_token.clone(),
                    "akab-…",
                ))
                .child(field(
                    "Client secret",
                    FocusField::AuthEdgeClientSecret,
                    auth.edge_client_secret.clone(),
                    "{{edgegrid_client_secret}}",
                ))
                .child(field(
                    "Access token",
                    FocusField::AuthEdgeAccessToken,
                    auth.edge_access_token.clone(),
                    "akab-…",
                ))
                .child(note_text(
                    shell,
                    "Header Authorization EG1-HMAC-SHA256 (Akamai EdgeGrid) dibuat saat kirim.",
                ));
        }
    }
    column.into_any_element()
}

fn labeled_field(
    shell: &Shell,
    entity: &Entity<Shell>,
    label: &'static str,
    field: FocusField,
    model: ui::TextFieldModel,
    placeholder: &'static str,
) -> AnyElement {
    let theme = shell.theme.clone();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(theme.spacing.lg))
        .child(
            div()
                .flex_none()
                .w(px(150.0))
                .text_size(px(theme.type_scale.small))
                .text_color(theme.colors.text_secondary)
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(text_field(
            shell,
            entity,
            format!("field-{field:?}"),
            model,
            field,
            placeholder,
            true,
        )))
        .into_any_element()
}

fn docs_editor(shell: &Shell, entity: &Entity<Shell>) -> AnyElement {
    let theme = shell.theme.clone();
    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(theme.spacing.md))
        .flex_1()
        .min_h_0()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.sm))
                .flex_none()
                .child(
                    Chip::new("docs-edit", "Sunting")
                        .selected(!shell.docs_preview)
                        .on_click(click(entity, |shell, cx| {
                            shell.docs_preview = false;
                            cx.notify();
                        })),
                )
                .child(
                    Chip::new("docs-preview", "Pratinjau")
                        .selected(shell.docs_preview)
                        .on_click(click(entity, |shell, cx| {
                            shell.apply_editor_to_document();
                            shell.docs_preview = true;
                            cx.notify();
                        })),
                )
                .child(note_text(shell, "Dokumentasi Markdown request ini.")),
        );
    if shell.docs_preview {
        column = column.child(markdown_preview(shell, shell.docs.value()));
    } else {
        column = column.child(
            div().flex().flex_col().flex_1().min_h_0().child(
                multiline_field(
                    shell,
                    entity,
                    "docs",
                    shell.docs.clone(),
                    FocusField::Docs,
                    "# Judul\n\nJelaskan endpoint ini…",
                )
                .highlight_variables(false),
            ),
        );
    }
    let _ = theme;
    column.into_any_element()
}

/// Render Markdown sederhana: heading, daftar, kode, paragraf.
fn markdown_preview(shell: &Shell, text: &str) -> AnyElement {
    let theme = shell.theme.clone();
    let mut column = div()
        .id("docs-preview-scroll")
        .flex()
        .flex_col()
        .gap(px(theme.spacing.sm))
        .flex_1()
        .min_h_0()
        .overflow_y_scroll();
    if text.trim().is_empty() {
        return column
            .child(EmptyState::message(
                "docs-empty",
                "Belum ada dokumentasi",
                "Tulis Markdown di mode Sunting, lalu lihat pratinjaunya di sini.",
            ))
            .into_any_element();
    }
    let mut in_code = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            column = column.child(
                div()
                    .font_family(theme.mono_font.clone())
                    .text_size(px(theme.type_scale.small))
                    .text_color(theme.colors.text_secondary)
                    .bg(theme.colors.surface)
                    .px(px(theme.spacing.md))
                    .child(if line.is_empty() { " " } else { line }.to_string()),
            );
        } else if let Some(heading) = trimmed.strip_prefix("# ") {
            column = column.child(
                div()
                    .text_size(px(theme.type_scale.title))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text)
                    .child(heading.to_string()),
            );
        } else if let Some(heading) = trimmed
            .strip_prefix("## ")
            .or_else(|| trimmed.strip_prefix("### "))
        {
            column = column.child(
                div()
                    .text_size(px(theme.type_scale.heading))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text)
                    .child(heading.to_string()),
            );
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            column = column.child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(theme.spacing.md))
                    .child(div().text_color(theme.colors.accent).child("•"))
                    .child(
                        div()
                            .text_size(px(theme.type_scale.body))
                            .text_color(theme.colors.text_secondary)
                            .child(strip_inline_markdown(item)),
                    ),
            );
        } else if !trimmed.is_empty() {
            column = column.child(
                div()
                    .text_size(px(theme.type_scale.body))
                    .text_color(theme.colors.text_secondary)
                    .child(strip_inline_markdown(trimmed)),
            );
        }
    }
    column.into_any_element()
}

fn strip_inline_markdown(text: &str) -> String {
    text.replace("**", "").replace('`', "")
}

fn vars_panel(shell: &Shell, request: &domain::models::ApiRequest) -> AnyElement {
    let theme = shell.theme.clone();
    let mut column = div().flex().flex_col().gap(px(theme.spacing.xs));
    column = column.child(note_text(
        shell,
        "Variabel yang tersedia untuk {{…}} (environment aktif + global). \
         Sunting environment di sidebar > Env.",
    ));
    match shell.store.collections.active_environment() {
        Some(env) => {
            column = column.child(note_text(shell, format!("Environment: {}", env.name)));
            if env.variables.is_empty() {
                column = column.child(EmptyState::message(
                    "vars-empty",
                    "Environment kosong",
                    "Tambah variabel di sidebar > Env.",
                ));
            }
            for (key, value) in &env.variables {
                let secret = env.secrets.iter().any(|candidate| candidate == key);
                column = column.child(
                    KvRow::new(
                        format!("var-{key}"),
                        key.clone(),
                        if secret {
                            mask_value(value)
                        } else {
                            value.clone()
                        },
                    )
                    .value_tone(Tone::Variable),
                );
            }
        }
        None => {
            column = column.child(EmptyState::message(
                "vars-no-env",
                "Tidak ada environment aktif",
                "Pilih environment di URL bar atau sidebar > Env.",
            ));
        }
    }
    if !shell.settings.global_variables.is_empty() {
        column = column.child(note_text(shell, "Variabel global:"));
        for var in &shell.settings.global_variables {
            column = column.child(
                KvRow::new(
                    format!("gvar-{}", var.name),
                    var.name.clone(),
                    if var.secret {
                        mask_value(&var.value)
                    } else {
                        var.value.clone()
                    },
                )
                .value_tone(Tone::Variable),
            );
        }
    }
    let _ = (theme, request);
    column.into_any_element()
}

fn req_settings_editor(
    shell: &Shell,
    entity: &Entity<Shell>,
    request: &domain::models::ApiRequest,
) -> AnyElement {
    let theme = shell.theme.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(theme.spacing.md))
        .child(note_text(
            shell,
            "Pengaturan khusus request ini; kosong = ikut Pengaturan global.",
        ))
        .child(labeled_field(
            shell,
            entity,
            "Timeout (detik)",
            FocusField::ReqTimeout,
            shell.req_timeout.clone(),
            "ikut global",
        ))
        .child(labeled_field(
            shell,
            entity,
            "Maks redirect",
            FocusField::ReqRedirects,
            shell.req_redirects.clone(),
            "10",
        ))
        .child(
            Switch::new("req-follow-auth")
                .label("Teruskan auth saat redirect lintas host")
                .checked(request.settings.follow_auth_redirect)
                .on_click(click(entity, |shell, cx| {
                    shell.apply_editor_to_document();
                    if let Some(index) = shell.store.documents.active_index() {
                        if let Some(doc) = shell.store.documents.get(index).cloned() {
                            let mut request = doc.request;
                            request.settings.follow_auth_redirect =
                                !request.settings.follow_auth_redirect;
                            let _ = shell.store.documents.update_request(index, request);
                        }
                    }
                    cx.notify();
                })),
        )
        .child(
            Switch::new("req-url-encoding")
                .label("Percent-encode URL")
                .checked(request.settings.url_encoding)
                .on_click(click(entity, |shell, cx| {
                    shell.apply_editor_to_document();
                    if let Some(index) = shell.store.documents.active_index() {
                        if let Some(doc) = shell.store.documents.get(index).cloned() {
                            let mut request = doc.request;
                            request.settings.url_encoding = !request.settings.url_encoding;
                            let _ = shell.store.documents.update_request(index, request);
                        }
                    }
                    cx.notify();
                })),
        )
        .child(note_text(
            shell,
            format!(
                "Jenis request: {} (ganti di selector di atas URL) · Tag: {}",
                streaming::StreamingMode::of(request).label(),
                if request.tags.is_empty() {
                    "—".to_string()
                } else {
                    request.tags.join(", ")
                }
            ),
        ))
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn kv_editor(
    shell: &Shell,
    entity: &Entity<Shell>,
    rows: &[(String, String, bool)],
    kind: &'static str,
) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    let mut column = div().flex().flex_col().gap(px(theme.spacing.xs));
    if rows.is_empty() {
        column = column.child(
            div()
                .py(px(theme.spacing.lg))
                .text_size(px(theme.type_scale.small))
                .text_color(c.text_muted)
                .child(format!("Belum ada {kind}. Tambah baris di bawah.")),
        );
    }
    for (index, (key, value, enabled)) in rows.iter().enumerate() {
        let selected = shell.kv_index == Some(index);
        column = column.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.md))
                .h(px(32.0))
                .px(px(theme.spacing.md))
                .rounded(px(theme.radius.md))
                .bg(if selected { c.selected_bg } else { c.surface })
                .border_1()
                .border_color(c.border_subtle)
                .child(
                    div()
                        .w(px(220.0))
                        .truncate()
                        .text_size(px(theme.type_scale.small))
                        .text_color(if *enabled { c.text } else { c.text_muted })
                        .child(key.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_size(px(theme.type_scale.small))
                        .text_color(c.text_secondary)
                        .child(value.clone()),
                )
                .child(
                    IconButton::new(format!("kv-edit-{kind}-{index}"), "✎")
                        .tooltip("Sunting baris")
                        .on_click(click(entity, move |shell, cx| {
                            shell.kv_index = Some(index);
                            if let Some(request) = shell.active_request().cloned() {
                                let (k, v) = if kind == "param" {
                                    request
                                        .query_params
                                        .get(index)
                                        .map_or_default(|kv| (kv.key.clone(), kv.value.clone()))
                                } else {
                                    request
                                        .headers
                                        .get(index)
                                        .map_or_default(|h| (h.name.clone(), h.value.clone()))
                                };
                                shell.kv_key.set_value(k);
                                shell.kv_value.set_value(v);
                            }
                            shell.focus = FocusField::KvKey;
                            cx.notify();
                        })),
                )
                .child(
                    IconButton::new(format!("kv-del-{kind}-{index}"), "×")
                        .tooltip("Hapus baris")
                        .danger(true)
                        .on_click(click(entity, move |shell, cx| {
                            shell.delete_kv(kind, index);
                            cx.notify();
                        })),
                ),
        );
    }
    column
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(theme.spacing.md))
                .pt(px(theme.spacing.md))
                .child(div().w(px(220.0)).child(text_field(
                    shell,
                    entity,
                    format!("kv-key-{kind}"),
                    shell.kv_key.clone(),
                    FocusField::KvKey,
                    "Kunci",
                    true,
                )))
                .child(div().flex_1().child(text_field(
                    shell,
                    entity,
                    format!("kv-value-{kind}"),
                    shell.kv_value.clone(),
                    FocusField::KvValue,
                    "Nilai — boleh {{variabel}}",
                    true,
                )))
                .child(
                    Button::new(format!("kv-add-{kind}"), "Tambah / Simpan baris").on_click(click(
                        entity,
                        move |shell, cx| {
                            shell.upsert_kv(kind);
                            cx.notify();
                        },
                    )),
                ),
        )
        .into_any_element()
}

impl Shell {
    pub(crate) fn upsert_kv(&mut self, kind: &str) {
        let key = self.kv_key.value().trim().to_string();
        let value = self.kv_value.value().to_string();
        if key.is_empty() {
            self.status = "Kunci tidak boleh kosong".to_string();
            return;
        }
        self.apply_editor_to_document();
        let Some(index) = self.store.documents.active_index() else {
            return;
        };
        let Some(doc) = self.store.documents.get(index).cloned() else {
            return;
        };
        let mut request = doc.request;
        if kind == "param" {
            if let Some(i) = self.kv_index {
                if let Some(kv) = request.query_params.get_mut(i) {
                    kv.key = key;
                    kv.value = value;
                }
            } else {
                request
                    .query_params
                    .push(domain::models::KeyValue::new(key, value));
            }
        } else if let Some(i) = self.kv_index {
            if let Some(header) = request.headers.get_mut(i) {
                header.name = key;
                header.value = value;
            }
        } else {
            request
                .headers
                .push(domain::models::Header::new(key, value));
        }
        let _ = self.store.documents.update_request(index, request);
        self.kv_key.set_value(String::new());
        self.kv_value.set_value(String::new());
        self.kv_index = None;
        self.status = "Baris disimpan ke dokumen (Ctrl+S untuk ke koleksi)".to_string();
    }

    pub(crate) fn delete_kv(&mut self, kind: &str, row: usize) {
        self.apply_editor_to_document();
        let Some(index) = self.store.documents.active_index() else {
            return;
        };
        let Some(doc) = self.store.documents.get(index).cloned() else {
            return;
        };
        let mut request = doc.request;
        if kind == "param" {
            if row < request.query_params.len() {
                request.query_params.remove(row);
            }
        } else if row < request.headers.len() {
            request.headers.remove(row);
        }
        let _ = self.store.documents.update_request(index, request);
        self.kv_index = None;
    }
}

#[allow(clippy::too_many_lines)]
fn response_panel(
    shell: &Shell,
    entity: &Entity<Shell>,
    request: &domain::models::ApiRequest,
) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    let height = shell
        .response_height
        .clamp(120.0, (shell.window_height - 240.0).max(160.0));
    let mut header = div()
        .flex()
        .flex_row()
        .items_center()
        .flex_wrap()
        .gap(px(theme.spacing.md))
        .px(px(theme.spacing.xl))
        .py(px(theme.spacing.sm))
        .flex_none();
    if shell.sending {
        header = header.child(
            div()
                .flex_none()
                .child(Badge::new("resp-sending", "Mengirim…").tone(Tone::Info)),
        );
    } else if shell.response_error.is_some() {
        // Error kiriman terakhir menang atas response lama apa pun
        // yang masih tersimpan: badge status lama tidak digambar.
        header = header.child(
            div()
                .flex_none()
                .child(Badge::new("resp-error", "Gagal").tone(Tone::Danger)),
        );
    } else if let Some(response) = &shell.response {
        header = header
            .child(
                div().flex_none().child(
                    Badge::new("resp-status", response.status.to_string())
                        .tone(status_tone(response.status)),
                ),
            )
            .child(
                div()
                    .text_size(px(theme.type_scale.small))
                    .text_color(c.text_muted)
                    .child(format!(
                        "{} ms · {} B · {} header",
                        response.duration_ms,
                        response.size_bytes,
                        response.headers.len()
                    )),
            );
    } else if shell.response_error.is_none() {
        header = header.child(
            div()
                .text_size(px(theme.type_scale.small))
                .text_color(c.text_muted)
                .child("Response — kirim request untuk melihat hasil."),
        );
    }
    for (tab, label) in [
        (ResponseTab::Body, "Body"),
        (ResponseTab::Headers, "Headers"),
        (ResponseTab::Cookies, "Cookies"),
        (ResponseTab::Tests, "Tests"),
        (ResponseTab::Timeline, "Timeline"),
        (ResponseTab::Examples, "Examples"),
    ] {
        header = header.child(
            Chip::new(format!("resp-tab-{label}"), label)
                .selected(shell.response_tab == tab)
                .on_click(click(entity, move |shell, cx| {
                    shell.response_tab = tab;
                    cx.notify();
                })),
        );
    }
    header = header
        .child(div().flex_1())
        .child(
            Chip::new("resp-pretty", "Prettify")
                .selected(shell.response_pretty)
                .tooltip("Format JSON response")
                .on_click(click(entity, |shell, cx| {
                    shell.response_pretty = !shell.response_pretty;
                    shell.sync_response_model();
                    cx.notify();
                })),
        )
        .child(
            IconButton::new("resp-copy", "⧉")
                .tooltip("Salin body response")
                .on_click(click(entity, |shell, cx| {
                    let text = shell.response_model.value().to_string();
                    shell.copy_text(text, "Body response", cx);
                })),
        )
        .child(
            IconButton::new("resp-download", "⇩")
                .tooltip("Unduh body response")
                .on_click(click(entity, |shell, cx| {
                    shell.download_response(cx);
                })),
        );

    // response_error diprioritaskan tanpa syarat: selama kiriman
    // terakhir gagal, error_card yang tampil — bukan body/status
    // response sukses sebelumnya.
    let content: AnyElement = if let Some(error) = &shell.response_error {
        error_card(shell, entity, error)
    } else {
        response_tab_content(shell, entity, request)
    };

    div()
        .flex()
        .flex_col()
        .h(px(height))
        .flex_none()
        .bg(c.app_bg)
        .child(header)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .px(px(theme.spacing.xl))
                .pb(px(theme.spacing.md))
                .child(content),
        )
        .into_any_element()
}

fn error_card(shell: &Shell, entity: &Entity<Shell>, error: &str) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    div()
        .id("resp-error-scroll")
        .flex()
        .flex_col()
        .gap(px(theme.spacing.md))
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(theme.spacing.xl))
        .rounded(px(theme.radius.lg))
        .bg(c.danger_bg)
        .border_1()
        .border_color(c.danger)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(theme.spacing.md))
                .child(
                    div()
                        .flex_none()
                        .child(Badge::new("resp-error-badge", "Gagal").tone(Tone::Danger)),
                )
                .child(
                    div()
                        .text_size(px(theme.type_scale.body))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c.text)
                        .child("Request gagal dikirim"),
                ),
        )
        .child(
            div()
                .font_family(theme.mono_font.clone())
                .text_size(px(theme.type_scale.small))
                .text_color(c.text_secondary)
                .child(error.to_string()),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(theme.spacing.md))
                .child(
                    Button::new("resp-retry", "↻ Coba lagi")
                        .variant(ButtonVariant::Primary)
                        .on_click(click(entity, |shell, cx| {
                            shell.send(cx);
                        })),
                )
                .child(
                    Button::new("resp-copy-error", "Salin error")
                        .variant(ButtonVariant::Ghost)
                        .on_click(click(entity, |shell, cx| {
                            let text = shell.response_error.clone().unwrap_or_default();
                            shell.copy_text(text, "Pesan error", cx);
                        })),
                ),
        )
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn response_tab_content(
    shell: &Shell,
    entity: &Entity<Shell>,
    request: &domain::models::ApiRequest,
) -> AnyElement {
    let theme = shell.theme.clone();
    let c = theme.colors;
    match shell.response_tab {
        ResponseTab::Body => {
            if shell.response.is_none() {
                return EmptyState::message(
                    "resp-empty",
                    "Belum ada response",
                    "Tekan Kirim (Ctrl+Enter) untuk mengirim request.",
                )
                .into_any_element();
            }
            // Editor multi-baris read-only: bisa diblok, disalin,
            // di-scroll; ketikan diabaikan oleh handler keyboard.
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(
                    multiline_field(
                        shell,
                        entity,
                        "response-body",
                        shell.response_model.clone(),
                        FocusField::ResponseBody,
                        "(body kosong)",
                    )
                    .highlight_variables(false),
                )
                .into_any_element()
        }
        ResponseTab::Headers => {
            let Some(response) = &shell.response else {
                return EmptyState::message(
                    "resp-headers-empty",
                    "Belum ada header response",
                    "Kirim request dulu.",
                )
                .into_any_element();
            };
            if response.headers.is_empty() {
                return EmptyState::message(
                    "resp-headers-none",
                    "Response tanpa header",
                    "Server tidak mengirim header (atau response dari riwayat).",
                )
                .into_any_element();
            }
            let mut column = div()
                .id("resp-headers-scroll")
                .flex()
                .flex_col()
                .gap(px(theme.spacing.xs))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll();
            for header in &response.headers {
                column = column.child(KvRow::new(
                    format!("resp-header-{}", header.name),
                    header.name.clone(),
                    header.value.clone(),
                ));
            }
            column.into_any_element()
        }
        ResponseTab::Cookies => {
            let set_cookies: Vec<String> = shell.response.as_ref().map_or_default(|response| {
                response
                    .headers
                    .iter()
                    .filter(|header| header.name.eq_ignore_ascii_case("set-cookie"))
                    .map(|header| header.value.clone())
                    .collect()
            });
            let mut column = div()
                .id("resp-cookies-scroll")
                .flex()
                .flex_col()
                .gap(px(theme.spacing.xs))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(note_text(
                    shell,
                    format!(
                        "Set-Cookie response ini: {} · Cookie jar: {} cookie (kelola di sidebar > Cookie)",
                        set_cookies.len(),
                        shell.cookies.cookies.len()
                    ),
                ));
            if set_cookies.is_empty() && shell.cookies.cookies.is_empty() {
                column = column.child(EmptyState::message(
                    "resp-cookies-empty",
                    "Tidak ada cookie",
                    "Response tidak mengirim Set-Cookie dan jar kosong.",
                ));
            }
            for value in &set_cookies {
                column = column.child(
                    div()
                        .font_family(theme.mono_font.clone())
                        .text_size(px(theme.type_scale.small))
                        .text_color(c.text_secondary)
                        .child(value.clone()),
                );
            }
            for cookie in &shell.cookies.cookies {
                column = column.child(KvRow::new(
                    format!("resp-cookie-{}-{}", cookie.domain, cookie.name),
                    format!("{} ({})", cookie.name, cookie.domain),
                    mask_value(&cookie.value),
                ));
            }
            column.into_any_element()
        }
        ResponseTab::Tests => {
            let mut column = div()
                .id("resp-tests-scroll")
                .flex()
                .flex_col()
                .gap(px(theme.spacing.xs))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll();
            if shell.response_tests.is_empty() && shell.response_logs.is_empty() {
                column = column.child(EmptyState::message(
                    "resp-tests-empty",
                    "Belum ada hasil test",
                    "Tulis tests script / assertion, lalu kirim request.",
                ));
            }
            for test in &shell.response_tests {
                column = column.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(theme.spacing.md))
                        .child(
                            div().flex_none().child(
                                Badge::new(
                                    format!("test-{}", test.name),
                                    if test.passed { "LULUS" } else { "GAGAL" },
                                )
                                .tone(if test.passed {
                                    Tone::Success
                                } else {
                                    Tone::Danger
                                }),
                            ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(theme.type_scale.small))
                                .text_color(c.text_secondary)
                                .child(if test.detail.is_empty() {
                                    test.name.clone()
                                } else {
                                    format!("{} — {}", test.name, test.detail)
                                }),
                        ),
                );
            }
            for log in &shell.response_logs {
                column = column.child(
                    div()
                        .font_family(theme.mono_font.clone())
                        .text_size(px(theme.type_scale.small))
                        .text_color(c.text_muted)
                        .child(log.clone()),
                );
            }
            column.into_any_element()
        }
        ResponseTab::Timeline => {
            let mut column = div()
                .flex()
                .flex_col()
                .gap(px(theme.spacing.xs))
                .flex_1()
                .min_h_0();
            match (&shell.response, &shell.response_started_at) {
                (Some(response), started) => {
                    column = column
                        .child(KvRow::new(
                            "tl-started",
                            "Mulai",
                            started.clone().unwrap_or_else(|| "—".to_string()),
                        ))
                        .child(KvRow::new(
                            "tl-status",
                            "Status",
                            response.status.to_string(),
                        ))
                        .child(KvRow::new(
                            "tl-size",
                            "Ukuran body",
                            format!("{} B", response.size_bytes),
                        ))
                        .child(KvRow::new(
                            "tl-headers",
                            "Header response",
                            response.headers.len().to_string(),
                        ));
                    column = match &response.timing {
                        Some(timing) => {
                            let fase = |nilai: Option<u128>| {
                                nilai.map_or_else(|| "—".to_string(), |ms| format!("{ms} ms"))
                            };
                            let mut column = column
                                .child(KvRow::new("tl-dns", "DNS", fase(timing.dns_ms)))
                                .child(KvRow::new(
                                    "tl-connect",
                                    "Koneksi (TCP+TLS)",
                                    fase(timing.connect_ms),
                                ))
                                .child(KvRow::new(
                                    "tl-ttfb",
                                    "TTFB (menunggu respons)",
                                    format!("{} ms", timing.ttfb_ms),
                                ))
                                .child(KvRow::new(
                                    "tl-download",
                                    "Unduh body",
                                    format!("{} ms", timing.download_ms),
                                ))
                                .child(KvRow::new(
                                    "tl-duration",
                                    "Durasi total",
                                    format!("{} ms", timing.total_ms),
                                ));
                            if timing.attempts > 1 {
                                column = column.child(KvRow::new(
                                    "tl-attempts",
                                    "Percobaan (redirect/retry)",
                                    timing.attempts.to_string(),
                                ));
                            }
                            column.child(note_text(
                                shell,
                                "Fase diukur pada koneksi aktual percobaan terakhir; \
                                 TCP dan TLS digabung karena mesin HTTP tidak mengekspos \
                                 pemisah handshake. Fase \"—\" berarti tidak terjadi \
                                 (koneksi dipakai ulang, host IP langsung, atau DNS \
                                 diselesaikan proxy).",
                            ))
                        }
                        None => column
                            .child(KvRow::new(
                                "tl-duration",
                                "Durasi total",
                                format!("{} ms", response.duration_ms),
                            ))
                            .child(note_text(
                                shell,
                                "Response ini tidak punya rincian fase (riwayat lama / \
                                 contoh tersimpan); kirim ulang untuk mengukur \
                                 DNS, koneksi, dan TTFB.",
                            )),
                    };
                }
                _ if shell.sending => {
                    column = column.child(note_text(
                        shell,
                        format!(
                            "Mengirim sejak {}…",
                            shell.response_started_at.clone().unwrap_or_default()
                        ),
                    ));
                }
                _ => {
                    column = column.child(EmptyState::message(
                        "resp-timeline-empty",
                        "Belum ada timeline",
                        "Kirim request untuk mencatat waktu dan durasi.",
                    ));
                }
            }
            column.into_any_element()
        }
        ResponseTab::Examples => {
            let mut column = div()
                .id("resp-examples-scroll")
                .flex()
                .flex_col()
                .gap(px(theme.spacing.xs))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(
                    div().flex().flex_row().child(
                        Button::new("example-save", "+ Simpan response sebagai contoh")
                            .variant(ButtonVariant::Secondary)
                            .disabled(shell.response.is_none())
                            .on_click(click(entity, |shell, cx| {
                                shell.prompt(PromptKind::SaveExample, "", cx);
                            })),
                    ),
                );
            if request.examples.is_empty() {
                column = column.child(EmptyState::message(
                    "resp-examples-empty",
                    "Belum ada contoh response",
                    "Simpan response saat ini sebagai contoh untuk request ini.",
                ));
            }
            for (index, example) in request.examples.iter().enumerate() {
                let example_clone = example.clone();
                column = column.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(theme.spacing.md))
                        .child(
                            div().flex_none().child(
                                Badge::new(
                                    format!("example-status-{index}"),
                                    example.status.to_string(),
                                )
                                .tone(status_tone(example.status)),
                            ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(theme.type_scale.small))
                                .text_color(c.text_secondary)
                                .child(format!("{} · {}", example.name, example.saved_at)),
                        )
                        .child(
                            Button::new(format!("example-load-{index}"), "Muat")
                                .variant(ButtonVariant::Ghost)
                                .on_click(click(entity, move |shell, cx| {
                                    shell.response = Some(example_clone.to_response());
                                    shell.response_error = None;
                                    shell.response_tab = ResponseTab::Body;
                                    shell.sync_response_model();
                                    shell.status = format!("Contoh {} dimuat", example_clone.name);
                                    cx.notify();
                                })),
                        )
                        .child(
                            IconButton::new(format!("example-del-{index}"), "×")
                                .tooltip("Hapus contoh")
                                .danger(true)
                                .on_click(click(entity, move |shell, cx| {
                                    shell.apply_editor_to_document();
                                    if let Some(doc_index) = shell.store.documents.active_index() {
                                        if let Some(doc) =
                                            shell.store.documents.get(doc_index).cloned()
                                        {
                                            let mut request = doc.request;
                                            if index < request.examples.len() {
                                                request.examples.remove(index);
                                            }
                                            let _ = shell
                                                .store
                                                .documents
                                                .update_request(doc_index, request);
                                        }
                                    }
                                    cx.notify();
                                })),
                        ),
                );
            }
            column.into_any_element()
        }
    }
}
